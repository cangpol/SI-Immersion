//! Layar Biro IT "Pengguna dan Peran" (M0). Aturan `beri_peran` dan `cabut_peran` ada di `workflow::peran`; di sini
//! hanya HTTP dan kueri baca. Yang ditampilkan hanya identitas dan peran, tanpa data akademik atau isi berkas.

pub mod impor;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::inbox::pola_cari,
    workflow::{
        pembimbing::status_bimbingan_teks,
        peran::{self, dikelola_di, HasilBeri, JenisCakupan, PeranBaru, PERAN_MANUAL},
    },
};

const UKURAN_BAWAAN: i64 = 20;
const UKURAN_MAKS: i64 = 50;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/pengguna", get(daftar))
        .route("/api/pengguna/pilihan", get(pilihan))
        .route("/api/pengguna/impor", post(impor::impor))
        .route("/api/pengguna/{id}", get(lihat))
        .route("/api/pengguna/{id}/peran", post(beri_peran))
        .route("/api/pengguna/peran/{id}/cabut", post(cabut_peran))
}

/// Pratinjau tidak menyimpan apa pun; terapkan menjalankan pemeriksaan yang sama lalu menyimpan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModeImpor {
    Pratinjau,
    Terapkan,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPengguna {
    /// Mulai dari 1.
    pub halaman: Option<i64>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<i64>,
    /// Cari nama atau email.
    pub cari: Option<String>,
    /// Hanya pengguna yang sekarang memegang peran ini.
    pub peran: Option<Peran>,
}

#[derive(Serialize, ToSchema)]
pub struct RingkasanPengguna {
    pub id: Uuid,
    pub nama: String,
    pub email: String,
    pub tipe: String,
    pub aktif: bool,
    /// Peran yang berlaku sekarang.
    pub peran: Vec<Peran>,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanPengguna {
    pub pengguna: Vec<RingkasanPengguna>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

/// Cari pengguna (hanya Biro IT).
#[utoipa::path(get, path = "/api/pengguna", operation_id = "pengguna_daftar", params(ParameterPengguna), responses(
    (status = 200, body = HalamanPengguna),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Biro IT"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPengguna>,
) -> Result<Json<HalamanPengguna>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroIt])?;
    let halaman = q.halaman.unwrap_or(1).clamp(1, 1_000_000);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let pola = pola_cari(q.cari.as_deref());
    let saring = q.peran.map(Peran::sebagai_str);

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!" FROM pengguna p
           WHERE ($1::text IS NULL OR p.nama ILIKE $1 OR p.email ILIKE $1)
             AND ($2::text IS NULL OR EXISTS (
                   SELECT 1 FROM peran_pengguna pp WHERE pp.pengguna_id = p.id AND pp.peran::text = $2
                     AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())))"#,
        pola,
        saring
    )
    .fetch_one(&status.db)
    .await?;
    let baris = sqlx::query!(
        r#"SELECT p.id, p.nama, p.email, p.tipe::text AS "tipe!", p.aktif,
                  ARRAY(SELECT DISTINCT pp.peran FROM peran_pengguna pp WHERE pp.pengguna_id = p.id
                          AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
                        ORDER BY pp.peran) AS "peran!: Vec<Peran>"
           FROM pengguna p
           WHERE ($1::text IS NULL OR p.nama ILIKE $1 OR p.email ILIKE $1)
             AND ($2::text IS NULL OR EXISTS (
                   SELECT 1 FROM peran_pengguna pp WHERE pp.pengguna_id = p.id AND pp.peran::text = $2
                     AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())))
           ORDER BY lower(p.nama), p.id
           LIMIT $3 OFFSET $4"#,
        pola,
        saring,
        ukuran,
        (halaman - 1) * ukuran
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(HalamanPengguna {
        pengguna: baris
            .into_iter()
            .map(|r| RingkasanPengguna {
                id: r.id,
                nama: r.nama,
                email: r.email,
                tipe: r.tipe,
                aktif: r.aktif,
                peran: r.peran,
            })
            .collect(),
        total,
        halaman,
        ukuran,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct PilihanPeran {
    pub peran: Peran,
    pub label: &'static str,
    pub cakupan: JenisCakupan,
}

#[derive(Serialize, ToSchema)]
pub struct PilihanProdi {
    pub id: Uuid,
    pub kode: String,
    pub nama: String,
}

#[derive(Serialize, ToSchema)]
pub struct PilihanPengguna {
    /// Peran yang dapat diberikan di layar ini.
    pub peran: Vec<PilihanPeran>,
    pub prodi: Vec<PilihanProdi>,
    pub fakultas: Vec<String>,
}

/// Pilihan peran dan cakupan untuk formulir beri peran (hanya Biro IT).
#[utoipa::path(get, path = "/api/pengguna/pilihan", operation_id = "pengguna_pilihan", responses(
    (status = 200, body = PilihanPengguna),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Biro IT"),
))]
pub async fn pilihan(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<PilihanPengguna>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroIt])?;
    let prodi = sqlx::query_as!(
        PilihanProdi,
        "SELECT id, kode, nama FROM prodi WHERE aktif ORDER BY nama"
    )
    .fetch_all(&status.db)
    .await?;
    let fakultas =
        sqlx::query_scalar!("SELECT DISTINCT fakultas FROM prodi WHERE aktif ORDER BY fakultas")
            .fetch_all(&status.db)
            .await?;
    Ok(Json(PilihanPengguna {
        peran: PERAN_MANUAL
            .iter()
            .map(|(peran, cakupan)| PilihanPeran {
                peran: *peran,
                label: peran.label(),
                cakupan: *cakupan,
            })
            .collect(),
        prodi,
        fakultas,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusPeran {
    Berlaku,
    AkanBerlaku,
    Berakhir,
}

#[derive(Serialize, ToSchema)]
pub struct PeranTercatat {
    pub id: Uuid,
    pub peran: Peran,
    pub label: &'static str,
    /// Nama prodi, fakultas, atau mitra; kosong untuk peran tingkat universitas.
    pub cakupan: Option<String>,
    /// Tanggal WIB.
    pub berlaku_mulai: String,
    /// Hari terakhir berlaku (WIB); kosong = tanpa batas.
    pub berlaku_sampai: Option<String>,
    pub status: StatusPeran,
    pub boleh_dicabut: bool,
    /// Diisi bila peran dikelola di tempat lain.
    pub dikelola_di: Option<&'static str>,
    /// Untuk Dosen Pembimbing: mahasiswa prodi ini yang masih dibimbing. Mencabut perannya membuat mereka tanpa
    /// pembimbing aktif sampai Staf Biro menggantinya.
    pub bimbingan_terdampak: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct DetailPengguna {
    pub id: Uuid,
    pub nama: String,
    pub email: String,
    pub tipe: String,
    pub aktif: bool,
    /// Sudah pernah masuk lewat SSO.
    pub tertaut_sso: bool,
    /// Akun Anda sendiri: perannya tidak dapat Anda ubah.
    pub diri_sendiri: bool,
    pub nidn: Option<String>,
    /// Boleh diberi peran di layar ini (akun kampus aktif, bukan diri sendiri).
    pub boleh_diberi_peran: bool,
    pub peran: Vec<PeranTercatat>,
}

/// Rincian satu pengguna beserta semua perannya, termasuk yang sudah berakhir (hanya Biro IT).
#[utoipa::path(get, path = "/api/pengguna/{id}", operation_id = "pengguna_lihat",
    params(("id" = Uuid, Path, description = "ID pengguna")), responses(
    (status = 200, body = DetailPengguna),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Biro IT"),
    (status = 404, body = crate::error::BodyGalat, description = "Pengguna tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailPengguna>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroIt])?;
    let u = sqlx::query!(
        r#"SELECT p.nama, p.email, p.tipe::text AS "tipe!", p.aktif, p.sso_subjek IS NOT NULL AS "tertaut!",
                  d.nidn AS "nidn?"
           FROM pengguna p LEFT JOIN dosen d ON d.pengguna_id = p.id WHERE p.id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Pengguna tidak ditemukan.".into()))?;
    let diri_sendiri = id == pengguna.id;
    let peran = sqlx::query!(
        r#"SELECT pp.id, pp.peran AS "peran: Peran",
                  COALESCE(pr.nama, pp.fakultas, m.nama) AS cakupan,
                  to_char(pp.berlaku_mulai AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD') AS "mulai!",
                  to_char((pp.berlaku_sampai - interval '1 microsecond') AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD') AS sampai,
                  pp.berlaku_mulai > now() AS "belum_mulai!",
                  (pp.berlaku_sampai IS NOT NULL AND pp.berlaku_sampai <= now()) AS "berakhir!",
                  CASE WHEN pp.peran = 'dosen_pembimbing' THEN
                      (SELECT count(*) FROM berkas_immersion b
                         JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
                         JOIN dosen d ON d.id = b.dosen_pembimbing_id
                       WHERE d.pengguna_id = pp.pengguna_id AND ms.prodi_id = pp.prodi_id AND b.status::text = ANY($2))
                  END AS terdampak
           FROM peran_pengguna pp
           LEFT JOIN prodi pr ON pr.id = pp.prodi_id
           LEFT JOIN mitra m ON m.id = pp.mitra_id
           WHERE pp.pengguna_id = $1
           ORDER BY (pp.berlaku_sampai IS NOT NULL AND pp.berlaku_sampai <= now()), pp.peran, pp.berlaku_mulai"#,
        id,
        &status_bimbingan_teks()
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| {
        let keadaan = if r.berakhir {
            StatusPeran::Berakhir
        } else if r.belum_mulai {
            StatusPeran::AkanBerlaku
        } else {
            StatusPeran::Berlaku
        };
        let tempat = dikelola_di(r.peran);
        PeranTercatat {
            id: r.id,
            peran: r.peran,
            label: r.peran.label(),
            cakupan: r.cakupan,
            berlaku_mulai: r.mulai,
            berlaku_sampai: r.sampai,
            status: keadaan,
            boleh_dicabut: !diri_sendiri && tempat.is_none() && keadaan != StatusPeran::Berakhir,
            dikelola_di: tempat,
            bimbingan_terdampak: r.terdampak.filter(|_| keadaan != StatusPeran::Berakhir),
        }
    })
    .collect();
    Ok(Json(DetailPengguna {
        id,
        boleh_diberi_peran: !diri_sendiri && u.tipe == "kampus" && u.aktif,
        nama: u.nama,
        email: u.email,
        tipe: u.tipe,
        aktif: u.aktif,
        tertaut_sso: u.tertaut,
        diri_sendiri,
        nidn: u.nidn,
        peran,
    }))
}

/// Isi permintaan beri peran. Sengaja tanpa field status.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyBeriPeran {
    pub peran: Peran,
    pub prodi_id: Option<Uuid>,
    pub fakultas: Option<String>,
    /// `YYYY-MM-DD` (WIB); kosong = mulai sekarang.
    pub berlaku_mulai: Option<String>,
    /// `YYYY-MM-DD` (WIB), hari terakhir berlaku; kosong = tanpa batas.
    pub berlaku_sampai: Option<String>,
}

pub(crate) fn tanggal(
    teks: Option<&str>,
    kolom: &str,
) -> Result<Option<chrono::NaiveDate>, GalatApi> {
    match teks.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| {
                GalatApi::DataTidakValid(format!(
                    "{kolom} \"{t}\" tidak sah. Tulis tanggal sebagai YYYY-MM-DD."
                ))
            }),
    }
}

/// `beri_peran`: memberi satu peran dengan cakupan dan masa berlaku (hanya Biro IT, bukan untuk diri sendiri).
#[utoipa::path(post, path = "/api/pengguna/{id}/peran", operation_id = "pengguna_beri_peran",
    params(("id" = Uuid, Path, description = "ID pengguna")), request_body = BodyBeriPeran, responses(
    (status = 204, description = "Peran diberikan"),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Biro IT, atau peran milik sendiri"),
    (status = 404, body = crate::error::BodyGalat, description = "Pengguna tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Sudah memegang peran itu"),
    (status = 422, body = crate::error::BodyGalat, description = "Peran, cakupan, atau tanggal tidak sah"),
))]
pub async fn beri_peran(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyBeriPeran>,
) -> Result<StatusCode, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroIt])?;
    let baru = PeranBaru {
        peran: b.peran,
        prodi_id: b.prodi_id,
        fakultas: b.fakultas,
        berlaku_mulai: tanggal(b.berlaku_mulai.as_deref(), "Tanggal mulai")?,
        berlaku_sampai: tanggal(b.berlaku_sampai.as_deref(), "Tanggal akhir")?,
    };
    let mut tx = status.db.begin().await?;
    if let HasilBeri::Tetap(_) = peran::beri(&mut tx, &konteks, &pengguna, id, &baru).await? {
        return Err(GalatApi::UrutanTidakSah(
            "Pengguna sudah memegang peran ini dengan masa berlaku yang sama.".into(),
        ));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyCabutPeran {
    pub alasan: String,
}

/// `cabut_peran`: mengakhiri satu peran dengan alasan (hanya Biro IT, bukan milik sendiri).
#[utoipa::path(post, path = "/api/pengguna/peran/{id}/cabut", operation_id = "pengguna_cabut_peran",
    params(("id" = Uuid, Path, description = "ID baris peran")), request_body = BodyCabutPeran, responses(
    (status = 204, description = "Peran dicabut"),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Biro IT, atau peran milik sendiri"),
    (status = 404, body = crate::error::BodyGalat, description = "Peran tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Sudah berakhir atau dikelola di tempat lain"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong"),
))]
pub async fn cabut_peran(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyCabutPeran>,
) -> Result<StatusCode, GalatApi> {
    peran::cabut(&status.db, &konteks, &pengguna, id, &b.alasan).await?;
    Ok(StatusCode::NO_CONTENT)
}
