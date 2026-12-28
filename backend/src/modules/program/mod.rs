//! M2: Periode, Program per skema, kuota, dan Aturan Skema. Pemilik: Biro Immersion (RACI "Desain Program dan
//! Aturan Skema": A = Biro Immersion). Perbedaan antarskema hanya hidup di isi Aturan Skema, tidak di kode.
//!
//! Penguncian: Aturan Skema dikunci per periode saat Gate Program Readiness lolos. Keputusan itu milik Rektor
//! lewat modul Gate, jadi TIDAK ada endpoint untuk mengunci; modul Gate memanggil `kunci_aturan_periode`.
//! Aturan yang sudah terkunci tidak berubah; perubahan berlaku untuk periode berikutnya lewat pembuatan Program
//! baru dengan `salin_dari_aturan_id` (versi naik satu), sehingga satu angkatan tidak pernah punya dua versi.

pub mod aturan;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{
    types::{chrono::NaiveDate, Uuid},
    PgPool,
};
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};
use aturan::{IsiAturan, Kolom};

/// Peran yang mengelola (mengubah) Periode, Program, dan Aturan Skema.
const PERAN_KELOLA: [Peran; 2] = [Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
/// Peran yang boleh melihatnya (menu "program" di /api/saya).
const PERAN_LIHAT: [Peran; 4] = [
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Kaprodi,
    Peran::WrAkademik,
];

/// Daftar periode hanya berisi nama, tanggal, dan ambang CPL; pemilih periode di laporan Outcome memerlukannya, jadi
/// peran pembaca laporan ikut boleh membacanya (tanpa akses ke Program atau Aturan Skema).
const PERAN_LIHAT_PERIODE: [Peran; 10] = [
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Kaprodi,
    Peran::WrAkademik,
    Peran::Lpm,
    Peran::Dekan,
    Peran::Rektor,
    // Pemilih periode di dashboard Mitra dan Keuangan.
    Peran::PicMitra,
    Peran::BiroKerjaSama,
    Peran::BiroKeuangan,
];

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/skema", get(daftar_skema))
        .route("/api/periode", get(daftar_periode).post(buat_periode))
        .route("/api/periode/{id}", put(ubah_periode))
        .route("/api/program", get(daftar_program).post(buat_program))
        .route("/api/program/{id}", put(ubah_program))
        .route("/api/aturan-skema/{id}", get(lihat_aturan).put(ubah_aturan))
}

// ---------------------------------------------------------------- skema

#[derive(Serialize, ToSchema)]
pub struct SkemaDto {
    pub id: Uuid,
    pub jenis: String,
    pub nama: String,
}

/// Empat skema (data tetap).
#[utoipa::path(get, path = "/api/skema", responses(
    (status = 200, body = Vec<SkemaDto>),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn daftar_skema(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<SkemaDto>>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_LIHAT)?;
    let baris =
        sqlx::query!(r#"SELECT id, jenis::text AS "jenis!", nama FROM skema ORDER BY nama"#)
            .fetch_all(&status.db)
            .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| SkemaDto {
                id: r.id,
                jenis: r.jenis,
                nama: r.nama,
            })
            .collect(),
    ))
}

// ---------------------------------------------------------------- periode

#[derive(Serialize, ToSchema)]
pub struct PeriodeDto {
    pub id: Uuid,
    pub nama: String,
    /// YYYY-MM-DD
    pub tanggal_buka: String,
    pub tanggal_tutup: String,
    pub status: String,
    /// Nilai akhir minimal agar CPL dianggap tercapai (1 sampai 100); dipakai laporan ketercapaian CPL.
    pub ambang_cpl: f64,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPeriode {
    pub nama: String,
    /// YYYY-MM-DD
    pub tanggal_buka: String,
    pub tanggal_tutup: String,
    /// Opsional (1 sampai 100). Kosong = tidak berubah (periode baru memakai 55).
    #[serde(default)]
    pub ambang_cpl: Option<f64>,
}

fn tanggal(teks: &str, nama: &str) -> Result<NaiveDate, GalatApi> {
    NaiveDate::parse_from_str(teks, "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid(format!(
            "Tanggal {nama} \"{teks}\" tidak dikenal. Tulis dengan format tahun-bulan-tanggal, mis. 2026-11-17."
        ))
    })
}

fn periksa_periode(b: &BodyPeriode) -> Result<(NaiveDate, NaiveDate), GalatApi> {
    let nama = b.nama.trim();
    if nama.is_empty() || nama.chars().count() > 100 {
        return Err(GalatApi::DataTidakValid(
            "Nama periode wajib diisi (maksimal 100 karakter), mis. \"Angkatan 2026/2027\".".into(),
        ));
    }
    let buka = tanggal(&b.tanggal_buka, "buka")?;
    let tutup = tanggal(&b.tanggal_tutup, "tutup")?;
    if tutup <= buka {
        return Err(GalatApi::DataTidakValid(
            "Tanggal tutup harus setelah tanggal buka. Periksa kedua tanggalnya.".into(),
        ));
    }
    if let Some(a) = b.ambang_cpl {
        if !(1.0..=100.0).contains(&a) {
            return Err(GalatApi::DataTidakValid(
                "Ambang CPL harus antara 1 dan 100. Contoh: 55 untuk nilai huruf C.".into(),
            ));
        }
    }
    Ok((buka, tutup))
}

async fn muat_periode(db: &PgPool, id: Uuid) -> Result<PeriodeDto, GalatApi> {
    let r = sqlx::query!(
        r#"SELECT id, nama, to_char(tanggal_buka, 'YYYY-MM-DD') AS "buka!",
                  to_char(tanggal_tutup, 'YYYY-MM-DD') AS "tutup!", status::text AS "status!",
                  ambang_cpl::float8 AS "ambang!"
           FROM periode WHERE id = $1"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Periode tidak ditemukan.".into()))?;
    Ok(PeriodeDto {
        id: r.id,
        nama: r.nama,
        tanggal_buka: r.buka,
        tanggal_tutup: r.tutup,
        status: r.status,
        ambang_cpl: r.ambang,
    })
}

/// Daftar periode, terbaru di atas.
#[utoipa::path(get, path = "/api/periode", responses(
    (status = 200, body = Vec<PeriodeDto>),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn daftar_periode(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<PeriodeDto>>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_LIHAT_PERIODE)?;
    let baris = sqlx::query!(
        r#"SELECT id, nama, to_char(tanggal_buka, 'YYYY-MM-DD') AS "buka!",
                  to_char(tanggal_tutup, 'YYYY-MM-DD') AS "tutup!", status::text AS "status!",
                  ambang_cpl::float8 AS "ambang!"
           FROM periode ORDER BY tanggal_buka DESC, nama"#
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| PeriodeDto {
                id: r.id,
                nama: r.nama,
                tanggal_buka: r.buka,
                tanggal_tutup: r.tutup,
                status: r.status,
                ambang_cpl: r.ambang,
            })
            .collect(),
    ))
}

/// Membuat periode (angkatan) baru.
#[utoipa::path(post, path = "/api/periode", request_body = BodyPeriode, responses(
    (status = 201, body = PeriodeDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Nama periode sudah dipakai"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn buat_periode(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyPeriode>,
) -> Result<(StatusCode, Json<PeriodeDto>), GalatApi> {
    wajib_peran(&pengguna, &PERAN_KELOLA)?;
    let (buka, tutup) = periksa_periode(&b)?;
    let mut tx = status.db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ($1, $2, $3) RETURNING id",
        b.nama.trim(),
        buka,
        tutup
    )
    .fetch_one(&mut *tx)
    .await?;
    if let Some(a) = b.ambang_cpl {
        sqlx::query!(
            "UPDATE periode SET ambang_cpl = $2::float8::numeric WHERE id = $1",
            id,
            a
        )
        .execute(&mut *tx)
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "buat_periode",
            entitas: "periode",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_KELOLA),
            nilai_lama: None,
            nilai_baru: Some(json!({ "nama": b.nama.trim(), "tanggal_buka": b.tanggal_buka, "tanggal_tutup": b.tanggal_tutup })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(muat_periode(&status.db, id).await?),
    ))
}

/// Mengubah nama dan tanggal periode. Status periode tidak diubah dari sini.
#[utoipa::path(put, path = "/api/periode/{id}", params(("id" = Uuid, Path)), request_body = BodyPeriode, responses(
    (status = 200, body = PeriodeDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn ubah_periode(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyPeriode>,
) -> Result<Json<PeriodeDto>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_KELOLA)?;
    let (buka, tutup) = periksa_periode(&b)?;
    let lama = muat_periode(&status.db, id).await?;
    let mut tx = status.db.begin().await?;
    sqlx::query!(
        "UPDATE periode SET nama = $2, tanggal_buka = $3, tanggal_tutup = $4,
                ambang_cpl = COALESCE($5::float8::numeric, ambang_cpl) WHERE id = $1",
        id,
        b.nama.trim(),
        buka,
        tutup,
        b.ambang_cpl
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_periode",
            entitas: "periode",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_KELOLA),
            nilai_lama: Some(json!({ "nama": lama.nama, "tanggal_buka": lama.tanggal_buka, "tanggal_tutup": lama.tanggal_tutup, "ambang_cpl": lama.ambang_cpl })),
            nilai_baru: Some(json!({ "nama": b.nama.trim(), "tanggal_buka": b.tanggal_buka, "tanggal_tutup": b.tanggal_tutup, "ambang_cpl": b.ambang_cpl })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_periode(&status.db, id).await?))
}

// ---------------------------------------------------------------- program

#[derive(Serialize, ToSchema)]
pub struct ProgramDto {
    pub id: Uuid,
    pub periode_id: Uuid,
    pub skema_id: Uuid,
    pub skema: String,
    pub skema_jenis: String,
    pub kuota: i32,
    pub status: String,
    pub aturan_skema_id: Uuid,
    pub aturan_versi: i32,
    /// Terkunci setelah Gate Program Readiness lolos; tidak dapat diubah lagi.
    pub aturan_terkunci: bool,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterProgram {
    pub periode_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyProgramBaru {
    pub periode_id: Uuid,
    pub skema_id: Uuid,
    pub kuota: i32,
    /// Salin isi aturan dari versi sebelumnya (periode lain, skema yang sama). Versi baru = versi tertinggi + 1.
    /// Kosong: aturan kosong versi 1 (atau versi berikutnya bila skema ini sudah pernah punya aturan).
    pub salin_dari_aturan_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyKuota {
    pub kuota: i32,
}

fn periksa_kuota(k: i32) -> Result<(), GalatApi> {
    if (1..=100_000).contains(&k) {
        Ok(())
    } else {
        Err(GalatApi::DataTidakValid(
            "Kuota harus berupa bilangan bulat positif (minimal 1).".into(),
        ))
    }
}

async fn muat_program(db: &PgPool, id: Uuid) -> Result<ProgramDto, GalatApi> {
    daftar_program_db(db, None)
        .await?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| GalatApi::TidakDitemukan("Program tidak ditemukan.".into()))
}

async fn daftar_program_db(
    db: &PgPool,
    periode_id: Option<Uuid>,
) -> Result<Vec<ProgramDto>, GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT p.id, p.periode_id, p.skema_id, s.nama AS skema, s.jenis::text AS "skema_jenis!",
                  p.kuota, p.status::text AS "status!", p.aturan_skema_id, a.versi AS aturan_versi,
                  a.dikunci_pada IS NOT NULL AS "terkunci!"
           FROM program p
           JOIN skema s ON s.id = p.skema_id
           JOIN aturan_skema a ON a.id = p.aturan_skema_id
           WHERE ($1::uuid IS NULL OR p.periode_id = $1)
           ORDER BY s.nama"#,
        periode_id
    )
    .fetch_all(db)
    .await?;
    Ok(baris
        .into_iter()
        .map(|r| ProgramDto {
            id: r.id,
            periode_id: r.periode_id,
            skema_id: r.skema_id,
            skema: r.skema,
            skema_jenis: r.skema_jenis,
            kuota: r.kuota,
            status: r.status,
            aturan_skema_id: r.aturan_skema_id,
            aturan_versi: r.aturan_versi,
            aturan_terkunci: r.terkunci,
        })
        .collect())
}

/// Program per skema, opsional disaring per periode.
#[utoipa::path(get, path = "/api/program", params(ParameterProgram), responses(
    (status = 200, body = Vec<ProgramDto>),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn daftar_program(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterProgram>,
) -> Result<Json<Vec<ProgramDto>>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_LIHAT)?;
    Ok(Json(daftar_program_db(&status.db, q.periode_id).await?))
}

/// Membuka satu Program (satu skema pada satu periode) beserta Aturan Skema awalnya, dalam satu transaksi.
#[utoipa::path(post, path = "/api/program", request_body = BodyProgramBaru, responses(
    (status = 201, body = ProgramDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Skema ini sudah punya Program di periode tersebut"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn buat_program(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyProgramBaru>,
) -> Result<(StatusCode, Json<ProgramDto>), GalatApi> {
    wajib_peran(&pengguna, &PERAN_KELOLA)?;
    periksa_kuota(b.kuota)?;
    let mut tx = status.db.begin().await?;

    let periode_ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM periode WHERE id = $1) AS "ada!""#,
        b.periode_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let skema_ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM skema WHERE id = $1) AS "ada!""#,
        b.skema_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !periode_ada || !skema_ada {
        return Err(GalatApi::TidakDitemukan(
            "Periode atau skema tidak ditemukan. Muat ulang daftar lalu pilih lagi.".into(),
        ));
    }
    let sudah = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM program WHERE periode_id = $1 AND skema_id = $2) AS "ada!""#,
        b.periode_id,
        b.skema_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if sudah {
        return Err(GalatApi::Konflik(
            "Skema ini sudah punya Program di periode tersebut. Buka Program yang ada untuk mengubah kuota atau aturannya.".into(),
        ));
    }

    // Isi awal aturan: salinan dari versi sebelumnya, atau kosong.
    let mut isi: IsiAturan = match b.salin_dari_aturan_id {
        None => IsiAturan::default(),
        Some(sumber) => {
            let r = sqlx::query!(
                "SELECT skema_id, periode_id, syarat_eligibilitas, dokumen_wajib, templat_la, jenis_laporan, rubrik
                 FROM aturan_skema WHERE id = $1",
                sumber
            )
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| GalatApi::TidakDitemukan("Aturan Skema sumber tidak ditemukan.".into()))?;
            if r.skema_id != b.skema_id {
                return Err(GalatApi::DataTidakValid(
                    "Aturan sumber berasal dari skema lain. Salin hanya dari aturan skema yang sama.".into(),
                ));
            }
            if r.periode_id == b.periode_id {
                return Err(GalatApi::DataTidakValid(
                    "Aturan sumber berasal dari periode yang sama. Pilih aturan dari periode sebelumnya.".into(),
                ));
            }
            IsiAturan::dari_kolom(&Kolom {
                syarat_eligibilitas: r.syarat_eligibilitas,
                dokumen_wajib: r.dokumen_wajib,
                templat_la: r.templat_la,
                jenis_laporan: r.jenis_laporan,
                rubrik: r.rubrik,
            })?
        }
    };
    // Aturan lama yang disalin bisa membawa batas SKS di bawah batas periode baru. Aturan lama mungkin sudah terkunci,
    // jadi angkanya dikosongkan (berlaku batas universitas), bukan ditolak.
    let min_sks = sqlx::query_scalar!(
        "SELECT min_sks_lulus FROM periode WHERE id = $1",
        b.periode_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if isi
        .syarat_eligibilitas
        .sks_lulus_minimum
        .is_some_and(|v| v < min_sks)
    {
        isi.syarat_eligibilitas.sks_lulus_minimum = None;
    }
    let kolom = isi.ke_kolom();
    let aturan_id = sqlx::query_scalar!(
        r#"INSERT INTO aturan_skema (skema_id, periode_id, versi, syarat_eligibilitas, dokumen_wajib, templat_la, jenis_laporan, rubrik)
           VALUES ($1, $2,
                   COALESCE((SELECT max(versi) FROM aturan_skema WHERE skema_id = $1), 0) + 1,
                   $3, $4, $5, $6, $7)
           RETURNING id"#,
        b.skema_id,
        b.periode_id,
        kolom.syarat_eligibilitas,
        kolom.dokumen_wajib,
        kolom.templat_la,
        kolom.jenis_laporan,
        kolom.rubrik
    )
    .fetch_one(&mut *tx)
    .await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, $4) RETURNING id",
        b.periode_id,
        b.skema_id,
        aturan_id,
        b.kuota
    )
    .fetch_one(&mut *tx)
    .await?;

    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "buat_program",
            entitas: "program",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_KELOLA),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "periode_id": b.periode_id, "skema_id": b.skema_id, "kuota": b.kuota,
                "aturan_skema_id": aturan_id, "salin_dari_aturan_id": b.salin_dari_aturan_id
            })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(muat_program(&status.db, id).await?),
    ))
}

/// Mengubah kuota. Hanya selama Program belum dibuka.
#[utoipa::path(put, path = "/api/program/{id}", params(("id" = Uuid, Path)), request_body = BodyKuota, responses(
    (status = 200, body = ProgramDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Program sudah dibuka"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn ubah_program(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyKuota>,
) -> Result<Json<ProgramDto>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_KELOLA)?;
    periksa_kuota(b.kuota)?;
    let mut tx = status.db.begin().await?;
    let lama = sqlx::query!(
        r#"SELECT kuota, status::text AS "status!" FROM program WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Program tidak ditemukan.".into()))?;
    if !matches!(
        lama.status.as_str(),
        "draf" | "ditinjau_prodi" | "siap_gate"
    ) {
        return Err(GalatApi::Konflik(format!(
            "Program berstatus \"{}\", kuotanya tidak dapat diubah lagi. Perubahan berlaku untuk periode berikutnya.",
            lama.status.replace('_', " ")
        )));
    }
    sqlx::query!("UPDATE program SET kuota = $2 WHERE id = $1", id, b.kuota)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_kuota_program",
            entitas: "program",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_KELOLA),
            nilai_lama: Some(json!({ "kuota": lama.kuota })),
            nilai_baru: Some(json!({ "kuota": b.kuota })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_program(&status.db, id).await?))
}

// ---------------------------------------------------------------- aturan skema

#[derive(Serialize, ToSchema)]
pub struct AturanDto {
    pub id: Uuid,
    pub skema_id: Uuid,
    pub periode_id: Uuid,
    pub versi: i32,
    pub isi: IsiAturan,
    /// Waktu penguncian (UTC, ISO 8601); kosong bila masih dapat diubah.
    pub dikunci_pada: Option<String>,
}

async fn muat_aturan(db: &PgPool, id: Uuid) -> Result<AturanDto, GalatApi> {
    let r = sqlx::query!(
        r#"SELECT id, skema_id, periode_id, versi, syarat_eligibilitas, dokumen_wajib, templat_la, jenis_laporan, rubrik,
                  to_char(dikunci_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS dikunci_pada
           FROM aturan_skema WHERE id = $1"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Aturan Skema tidak ditemukan.".into()))?;
    Ok(AturanDto {
        id: r.id,
        skema_id: r.skema_id,
        periode_id: r.periode_id,
        versi: r.versi,
        isi: IsiAturan::dari_kolom(&Kolom {
            syarat_eligibilitas: r.syarat_eligibilitas,
            dokumen_wajib: r.dokumen_wajib,
            templat_la: r.templat_la,
            jenis_laporan: r.jenis_laporan,
            rubrik: r.rubrik,
        })?,
        dikunci_pada: r.dikunci_pada,
    })
}

/// Satu Aturan Skema beserta isinya.
#[utoipa::path(get, path = "/api/aturan-skema/{id}", params(("id" = Uuid, Path)), responses(
    (status = 200, body = AturanDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
))]
pub async fn lihat_aturan(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<AturanDto>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_LIHAT)?;
    Ok(Json(muat_aturan(&status.db, id).await?))
}

/// Mengganti isi Aturan Skema yang belum terkunci. Yang sudah terkunci ditolak (409).
#[utoipa::path(put, path = "/api/aturan-skema/{id}", params(("id" = Uuid, Path)), request_body = IsiAturan, responses(
    (status = 200, body = AturanDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Aturan sudah terkunci"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn ubah_aturan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(isi): JsonAman<IsiAturan>,
) -> Result<Json<AturanDto>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_KELOLA)?;
    isi.periksa()?;
    let lama = muat_aturan(&status.db, id).await?;

    let mut tx = status.db.begin().await?;
    // Kunci baris, lalu periksa penguncian pada data yang sama yang akan diubah.
    let terkunci = sqlx::query_scalar!(
        "SELECT dikunci_pada IS NOT NULL FROM aturan_skema WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_one(&mut *tx)
    .await?
    .unwrap_or(false);
    if terkunci {
        return Err(GalatApi::Konflik(format!(
            "Aturan Skema versi {} sudah dikunci karena Gate Program Readiness telah lolos, sehingga tidak dapat diubah. \
             Untuk mengubah aturannya, buka Program periode berikutnya dengan menyalin aturan ini (versi baru).",
            lama.versi
        )));
    }
    let min_sks = sqlx::query_scalar!(
        "SELECT pe.min_sks_lulus FROM aturan_skema a JOIN periode pe ON pe.id = a.periode_id WHERE a.id = $1",
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if isi
        .syarat_eligibilitas
        .sks_lulus_minimum
        .is_some_and(|v| v < min_sks)
    {
        return Err(GalatApi::DataTidakValid(format!(
            "Aturan Skema belum sah: SKS lulus minimum tidak boleh di bawah {min_sks}, batas universitas untuk periode ini. Tulis {min_sks} atau lebih, atau kosongkan untuk memakai batas universitas."
        )));
    }
    let k = isi.ke_kolom();
    sqlx::query!(
        "UPDATE aturan_skema
         SET syarat_eligibilitas = $2, dokumen_wajib = $3, templat_la = $4, jenis_laporan = $5, rubrik = $6
         WHERE id = $1",
        id,
        k.syarat_eligibilitas,
        k.dokumen_wajib,
        k.templat_la,
        k.jenis_laporan,
        k.rubrik
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_aturan_skema",
            entitas: "aturan_skema",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_KELOLA),
            nilai_lama: Some(serde_json::to_value(&lama.isi).unwrap_or_default()),
            nilai_baru: Some(serde_json::to_value(&isi).unwrap_or_default()),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_aturan(&status.db, id).await?))
}

/// Mengunci seluruh Aturan Skema sebuah periode. HANYA dipanggil modul Gate saat Gate Program Readiness
/// ditetapkan Rektor; pemanggil bertanggung jawab atas otorisasi itu. Sengaja tanpa endpoint publik: satu
/// pintu masuk per aksi. Mengembalikan jumlah aturan yang baru terkunci.
pub async fn kunci_aturan_periode(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    periode_id: Uuid,
) -> Result<u64, GalatApi> {
    let mut tx = db.begin().await?;
    let hasil = sqlx::query!(
        "UPDATE aturan_skema SET dikunci_pada = now() WHERE periode_id = $1 AND dikunci_pada IS NULL",
        periode_id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        konteks,
        Entri {
            aksi: "kunci_aturan_skema",
            entitas: "periode",
            entitas_id: Some(periode_id),
            peran: Some(Peran::Rektor),
            nilai_lama: None,
            nilai_baru: Some(json!({ "jumlah_aturan_terkunci": hasil.rows_affected() })),
            alasan: Some("Gate Program Readiness lolos"),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(hasil.rows_affected())
}
