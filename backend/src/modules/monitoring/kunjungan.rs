//! Kunjungan dan berita acara (M7). Staf Biro menjadwalkan kunjungan ke satu berkas atau satu mitra dan menunjuk petugas
//! (Staf Biro, atau Dosen Pembimbing berkas itu untuk kunjungan berkas). HANYA petugas yang menyelesaikan dengan
//! berita acara. Ubah jadwal = batalkan lalu buat baru. Isi berita acara hanya untuk pengelola dan unsur prodi; Mentor,
//! PIC Mitra, dan mahasiswa yang dikunjungi hanya melihat jadwalnya.

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgConnection};
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use super::kasus::{
    catat_riwayat, notifikasi_orang, notifikasi_peran, teks_wajib, CatatRiwayat, Orang,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, peran::Cakupan, peran_pemakai, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::berkas::dokumen::{
        jenis_dari_isi, nama_tampil, nama_unduh, TautanUnduh, DETIK_TAUTAN, MAKS_BYTE,
    },
};

pub const MAKS_TUJUAN: usize = 500;
pub const MAKS_TEKS: usize = 3000;
const UNGGAH_PER_MENIT: u32 = 20;
/// Status berkas yang boleh dikunjungi (Tahap 5 dan 6).
const STATUS_BERKAS_KUNJUNGAN: &[&str] = &["berjalan", "intervensi", "selesai"];

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route(
            "/api/monitoring/kunjungan/{id}/lampiran",
            post(unggah_lampiran),
        )
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/monitoring/kunjungan", post(jadwalkan).get(daftar))
        .route(
            "/api/monitoring/kunjungan/calon-petugas",
            get(calon_petugas),
        )
        .route("/api/monitoring/kunjungan/{id}", get(detail))
        .route("/api/monitoring/kunjungan/{id}/aksi", post(aksi))
        .route(
            "/api/monitoring/kunjungan/{id}/lampiran",
            get(unduh_lampiran),
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiKunjungan {
    /// Petugas menyelesaikan dengan berita acara.
    Selesaikan,
    /// Staf Biro membatalkan (alasan wajib).
    Batalkan,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KunjunganDto {
    pub id: Uuid,
    /// Tepat satu dari `berkas_id` dan `mitra_id` terisi.
    pub berkas_id: Option<Uuid>,
    pub mitra_id: Option<Uuid>,
    /// Nama mitra yang dikunjungi (atau mitra tempat mahasiswa ditempatkan).
    pub mitra: Option<String>,
    pub mahasiswa: Option<String>,
    pub nim: Option<String>,
    /// TTTT-BB-HH.
    pub tanggal: String,
    pub petugas: Orang,
    pub tujuan: String,
    /// `dijadwalkan`, `selesai`, atau `dibatalkan`.
    pub status: String,
    /// Anda boleh membaca berita acara (ringkasan, temuan, lampiran).
    pub boleh_lihat_berita_acara: bool,
    pub ringkasan: Option<String>,
    pub temuan: Option<String>,
    pub nama_lampiran: Option<String>,
    pub selesai_pada: Option<String>,
    pub alasan_batal: Option<String>,
    /// Anda petugasnya dan kunjungan masih dijadwalkan: lampiran boleh diunggah atau diganti.
    pub boleh_unggah_lampiran: bool,
    pub aksi_tersedia: Vec<AksiKunjungan>,
}

struct Baris {
    id: Uuid,
    berkas_id: Option<Uuid>,
    mitra_id: Option<Uuid>,
    mitra_efektif: Option<Uuid>,
    mitra_nama: Option<String>,
    mahasiswa: Option<String>,
    nim: Option<String>,
    mahasiswa_pengguna_id: Option<Uuid>,
    dosen_pengguna_id: Option<Uuid>,
    mentor_id: Option<Uuid>,
    prodi_id: Option<Uuid>,
    tanggal: NaiveDate,
    sudah_tiba: bool,
    petugas_id: Uuid,
    petugas_nama: String,
    tujuan: String,
    status: String,
    ringkasan: Option<String>,
    temuan: Option<String>,
    nama_lampiran: Option<String>,
    selesai_pada: Option<String>,
    alasan_batal: Option<String>,
}

struct Akses {
    isi: bool,
    jadwal: bool,
}

impl Baris {
    fn akses(&self, p: &Pengguna) -> Akses {
        let pengelola =
            p.punya_peran(Peran::StafBiroImmersion) || p.punya_peran(Peran::KepalaBiroImmersion);
        let kaprodi = self.prodi_id.is_some()
            && p.peran.iter().any(|r| {
                r.peran == Peran::Kaprodi
                    && matches!(&r.cakupan, Cakupan::Prodi(id) if Some(*id) == self.prodi_id)
            });
        let isi =
            pengelola || self.petugas_id == p.id || self.dosen_pengguna_id == Some(p.id) || kaprodi;
        let di_mitra = |peran: Peran| {
            p.peran.iter().any(|r| {
                r.peran == peran
                    && matches!(&r.cakupan, Cakupan::Mitra(m) if Some(*m) == self.mitra_efektif)
            })
        };
        let jadwal = isi
            || self.mahasiswa_pengguna_id == Some(p.id)
            || self.mentor_id == Some(p.id)
            || di_mitra(Peran::PicMitra)
            // Kunjungan ke mitra menyangkut seluruh Mentor di mitra itu; kunjungan berkas hanya Mentor berkasnya.
            || (self.berkas_id.is_none() && di_mitra(Peran::MentorMitra));
        Akses { isi, jadwal }
    }

    fn ke_dto(self, p: &Pengguna) -> KunjunganDto {
        let a = self.akses(p);
        let dijadwalkan = self.status == "dijadwalkan";
        let petugas = self.petugas_id == p.id;
        let mut aksi_tersedia = Vec::new();
        if dijadwalkan && petugas && self.sudah_tiba {
            aksi_tersedia.push(AksiKunjungan::Selesaikan);
        }
        if dijadwalkan && p.punya_peran(Peran::StafBiroImmersion) {
            aksi_tersedia.push(AksiKunjungan::Batalkan);
        }
        KunjunganDto {
            id: self.id,
            berkas_id: self.berkas_id,
            mitra_id: self.mitra_id,
            mitra: self.mitra_nama,
            mahasiswa: self.mahasiswa,
            nim: self.nim,
            tanggal: self.tanggal.to_string(),
            petugas: Orang {
                id: self.petugas_id,
                nama: self.petugas_nama,
            },
            tujuan: self.tujuan,
            status: self.status,
            boleh_lihat_berita_acara: a.isi,
            ringkasan: self.ringkasan.filter(|_| a.isi),
            temuan: self.temuan.filter(|_| a.isi),
            nama_lampiran: self.nama_lampiran.filter(|_| a.isi),
            selesai_pada: self.selesai_pada,
            alasan_batal: self.alasan_batal,
            boleh_unggah_lampiran: dijadwalkan && petugas,
            aksi_tersedia,
        }
    }
}

async fn muat(
    koneksi: &mut PgConnection,
    id: Option<Uuid>,
    status: Option<&str>,
) -> Result<Vec<Baris>, sqlx::Error> {
    sqlx::query_as!(
        Baris,
        r#"SELECT k.id, k.berkas_id, k.mitra_id,
                  COALESCE(k.mitra_id, l.mitra_id) AS "mitra_efektif?",
                  mt.nama AS "mitra_nama?", m.nama AS "mahasiswa?", m.nim AS "nim?",
                  m.pengguna_id AS "mahasiswa_pengguna_id?", d.pengguna_id AS "dosen_pengguna_id?",
                  pe.mentor_id AS "mentor_id?", m.prodi_id AS "prodi_id?",
                  k.tanggal,
                  (k.tanggal <= (now() AT TIME ZONE 'Asia/Jakarta')::date) AS "sudah_tiba!",
                  k.petugas_id, pt.nama AS petugas_nama, k.tujuan, k.status::text AS "status!",
                  k.ringkasan, k.temuan, k.nama_lampiran,
                  to_char(k.selesai_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "selesai_pada?",
                  k.alasan_batal
           FROM kunjungan k
           JOIN pengguna pt ON pt.id = k.petugas_id
           LEFT JOIN berkas_immersion b ON b.id = k.berkas_id
           LEFT JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = pe.lowongan_id
           LEFT JOIN mitra mt ON mt.id = COALESCE(k.mitra_id, l.mitra_id)
           WHERE ($1::uuid IS NULL OR k.id = $1) AND ($2::text IS NULL OR k.status::text = $2)
           ORDER BY k.tanggal DESC, k.id
           LIMIT 500"#,
        id,
        status
    )
    .fetch_all(koneksi)
    .await
}

fn tidak_ada() -> GalatApi {
    GalatApi::TidakDitemukan("Kunjungan tidak ditemukan. Muat ulang daftar kunjungan.".into())
}

pub fn tanggal_indonesia(t: NaiveDate) -> String {
    const BULAN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    format!("{} {} {}", t.day(), BULAN[t.month0() as usize], t.year())
}

/// Penerima pemberitahuan jadwal: petugas, mahasiswa, Mentor, dan PIC Mitra yang bersangkutan (bukan pelaku).
async fn penerima_jadwal(
    tx: &mut PgConnection,
    id: Uuid,
    pelaku: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut orang: Vec<Uuid> = sqlx::query_scalar!(
        r#"SELECT DISTINCT u AS "u!" FROM (
               SELECT k.petugas_id AS u FROM kunjungan k WHERE k.id = $1
               UNION
               SELECT m.pengguna_id FROM kunjungan k
                 JOIN berkas_immersion b ON b.id = k.berkas_id
                 JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id WHERE k.id = $1
               UNION
               SELECT pe.mentor_id FROM kunjungan k
                 JOIN penempatan pe ON pe.berkas_id = k.berkas_id AND pe.status = 'aktif' WHERE k.id = $1
               UNION
               SELECT pp.pengguna_id FROM kunjungan k
                 LEFT JOIN penempatan pe ON pe.berkas_id = k.berkas_id AND pe.status = 'aktif'
                 LEFT JOIN lowongan l ON l.id = pe.lowongan_id
                 JOIN peran_pengguna pp ON pp.mitra_id = COALESCE(k.mitra_id, l.mitra_id)
                 WHERE k.id = $1 AND pp.peran IN ('pic_mitra', 'mentor_mitra')
                   AND (k.berkas_id IS NULL OR pp.peran = 'pic_mitra')
                   AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
           ) t WHERE u IS NOT NULL"#,
        id
    )
    .fetch_all(&mut *tx)
    .await?;
    orang.retain(|u| *u != pelaku);
    Ok(orang)
}

// ---------------------------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyJadwalkan {
    /// Tepat satu dari `berkas_id` dan `mitra_id`.
    pub berkas_id: Option<Uuid>,
    pub mitra_id: Option<Uuid>,
    /// TTTT-BB-HH, hari ini atau sesudahnya (zona WIB menurut server).
    pub tanggal: String,
    /// Staf Biro, atau Dosen Pembimbing berkas itu (kunjungan berkas).
    pub petugas_id: Uuid,
    pub tujuan: String,
}

/// Staf Biro menjadwalkan kunjungan ke satu berkas atau satu mitra dan menunjuk petugasnya.
#[utoipa::path(post, path = "/api/monitoring/kunjungan", operation_id = "monitoring_jadwalkan_kunjungan",
    request_body = BodyJadwalkan, responses(
    (status = 201, body = KunjunganDto),
    (status = 403, body = BodyGalat, description = "Bukan Staf Biro Immersion"),
    (status = 404, body = BodyGalat, description = "Berkas atau mitra tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas belum dalam pelaksanaan"),
    (status = 422, body = BodyGalat, description = "Isian tidak sah"),
))]
pub async fn jadwalkan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyJadwalkan>,
) -> Result<(StatusCode, Json<KunjunganDto>), GalatApi> {
    wajib_peran(&pengguna, &[Peran::StafBiroImmersion])?;
    let tujuan = teks_wajib(&b.tujuan, "Tujuan kunjungan", MAKS_TUJUAN)?;
    let tanggal = NaiveDate::parse_from_str(b.tanggal.trim(), "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid("Tanggal harus berformat TTTT-BB-HH, misalnya 2026-12-03.".into())
    })?;
    if b.berkas_id.is_some() == b.mitra_id.is_some() {
        return Err(GalatApi::DataTidakValid(
            "Pilih tepat satu tujuan kunjungan: satu berkas mahasiswa atau satu mitra.".into(),
        ));
    }
    let mut tx = status.db.begin().await?;
    let dosen_berkas = if let Some(berkas_id) = b.berkas_id {
        let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;
        let st = sqlx::query_scalar!(
            r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1"#,
            berkas_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if !STATUS_BERKAS_KUNJUNGAN.contains(&st.as_str()) {
            return Err(GalatApi::UrutanTidakSah(
                "Kunjungan hanya bisa dijadwalkan untuk berkas yang sedang atau sudah selesai pelaksanaan.".into(),
            ));
        }
        objek.dosen_pembimbing_pengguna_id
    } else {
        let ada = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM mitra WHERE id = $1) AS "ada!""#,
            b.mitra_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if !ada {
            return Err(GalatApi::TidakDitemukan(
                "Mitra tidak ditemukan. Pilih mitra dari daftar mitra aktif.".into(),
            ));
        }
        None
    };
    let hari_ini =
        sqlx::query_scalar!(r#"SELECT (now() AT TIME ZONE 'Asia/Jakarta')::date AS "d!""#)
            .fetch_one(&mut *tx)
            .await?;
    if tanggal < hari_ini {
        return Err(GalatApi::DataTidakValid(
            "Tanggal kunjungan sudah lewat. Pilih hari ini atau sesudahnya.".into(),
        ));
    }
    let petugas_staf = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM peran_pengguna pp JOIN pengguna u ON u.id = pp.pengguna_id
               WHERE pp.pengguna_id = $1 AND pp.peran = 'staf_biro_immersion' AND u.aktif
                 AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
           ) AS "ada!""#,
        b.petugas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !petugas_staf && dosen_berkas != Some(b.petugas_id) {
        return Err(GalatApi::DataTidakValid(
            "Petugas harus Staf Biro Immersion, atau Dosen Pembimbing berkas ini untuk kunjungan berkas. Pilih petugas lain.".into(),
        ));
    }
    let id = sqlx::query_scalar!(
        "INSERT INTO kunjungan (berkas_id, mitra_id, tanggal, petugas_id, tujuan, dijadwalkan_oleh)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        b.berkas_id,
        b.mitra_id,
        tanggal,
        b.petugas_id,
        tujuan,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    let peran = peran_pemakai(&pengguna, &[Peran::StafBiroImmersion]);
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "kunjungan",
            id,
            dari: None,
            ke: "dijadwalkan",
            aksi: "jadwalkan",
            pelaku: Some(pengguna.id),
            peran,
            alasan: None,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "jadwalkan_kunjungan",
            entitas: "kunjungan",
            entitas_id: Some(id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(json!({
                "status": "dijadwalkan", "tanggal": tanggal.to_string(),
                "berkas_id": b.berkas_id, "mitra_id": b.mitra_id, "petugas_id": b.petugas_id
            })),
            alasan: None,
        },
    )
    .await?;
    for u in penerima_jadwal(&mut tx, id, pengguna.id).await? {
        notifikasi_orang(
            &mut tx,
            b.berkas_id,
            "kunjungan_dijadwalkan",
            u,
            &format!(
                "Kunjungan dijadwalkan pada {}: {tujuan}",
                tanggal_indonesia(tanggal)
            ),
            &format!("/modul/monitoring/kunjungan/{id}"),
        )
        .await?;
    }
    let baris = muat(&mut tx, Some(id), None)
        .await?
        .pop()
        .ok_or_else(tidak_ada)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(baris.ke_dto(&pengguna))))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterKunjungan {
    /// `dijadwalkan`, `selesai`, atau `dibatalkan`. Kosong = semua.
    pub status: Option<String>,
}

/// Kunjungan yang boleh Anda lihat jadwalnya (isi berita acara hanya tampil bagi yang berwenang).
#[utoipa::path(get, path = "/api/monitoring/kunjungan", operation_id = "monitoring_daftar_kunjungan",
    params(ParameterKunjungan), responses(
    (status = 200, body = Vec<KunjunganDto>),
    (status = 422, body = BodyGalat, description = "Status tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterKunjungan>,
) -> Result<Json<Vec<KunjunganDto>>, GalatApi> {
    if let Some(s) = &q.status {
        if !["dijadwalkan", "selesai", "dibatalkan"].contains(&s.as_str()) {
            return Err(GalatApi::DataTidakValid(
                "Status tidak dikenal. Pilih dijadwalkan, selesai, atau dibatalkan.".into(),
            ));
        }
    }
    let mut koneksi = status.db.acquire().await?;
    let baris = muat(&mut koneksi, None, q.status.as_deref()).await?;
    Ok(Json(
        baris
            .into_iter()
            .filter(|k| k.akses(&pengguna).jadwal)
            .take(200)
            .map(|k| k.ke_dto(&pengguna))
            .collect(),
    ))
}

async fn muat_satu_dengan_akses(
    koneksi: &mut PgConnection,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<Baris, GalatApi> {
    let k = muat(koneksi, Some(id), None)
        .await?
        .pop()
        .ok_or_else(tidak_ada)?;
    if !k.akses(pengguna).jadwal {
        return Err(GalatApi::Dilarang(
            "Kunjungan ini tidak menyangkut Anda. Hanya pengelola, petugas, dan pihak yang dikunjungi yang dapat melihatnya.".into(),
        ));
    }
    Ok(k)
}

/// Detail satu kunjungan. Berita acara hanya tampil bagi Staf dan Kepala Biro, petugas, Dosen Pembimbing berkas, dan
/// Kaprodi prodi mahasiswa.
#[utoipa::path(get, path = "/api/monitoring/kunjungan/{id}", operation_id = "monitoring_detail_kunjungan",
    params(("id" = Uuid, Path, description = "ID kunjungan")), responses(
    (status = 200, body = KunjunganDto),
    (status = 403, body = BodyGalat, description = "Kunjungan ini bukan untuk Anda"),
    (status = 404, body = BodyGalat, description = "Kunjungan tidak ada"),
))]
pub async fn detail(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<KunjunganDto>, GalatApi> {
    let mut koneksi = status.db.acquire().await?;
    let k = muat_satu_dengan_akses(&mut koneksi, &pengguna, id).await?;
    Ok(Json(k.ke_dto(&pengguna)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiKunjungan {
    pub aksi: AksiKunjungan,
    /// `selesaikan`: wajib; hasil pengamatan kunjungan.
    pub ringkasan: Option<String>,
    /// `selesaikan`: temuan yang perlu ditindaklanjuti (opsional).
    pub temuan: Option<String>,
    /// `batalkan`: wajib.
    pub alasan: Option<String>,
}

/// Menyelesaikan kunjungan dengan berita acara (hanya petugas, mulai hari kunjungan) atau membatalkannya (Staf Biro).
#[utoipa::path(post, path = "/api/monitoring/kunjungan/{id}/aksi", operation_id = "monitoring_aksi_kunjungan",
    params(("id" = Uuid, Path, description = "ID kunjungan")), request_body = BodyAksiKunjungan, responses(
    (status = 200, body = KunjunganDto),
    (status = 403, body = BodyGalat, description = "Bukan petugas/Staf Biro, atau di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Kunjungan tidak ada"),
    (status = 409, body = BodyGalat, description = "Kunjungan sudah selesai/dibatalkan, atau harinya belum tiba"),
    (status = 422, body = BodyGalat, description = "Ringkasan atau alasan belum diisi"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiKunjungan>,
) -> Result<Json<KunjunganDto>, GalatApi> {
    let mut tx = status.db.begin().await?;
    sqlx::query_scalar!("SELECT id FROM kunjungan WHERE id = $1 FOR UPDATE", id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(tidak_ada)?;
    let k = muat_satu_dengan_akses(&mut tx, &pengguna, id).await?;
    let peran_ok = match b.aksi {
        AksiKunjungan::Selesaikan => k.petugas_id == pengguna.id,
        AksiKunjungan::Batalkan => pengguna.punya_peran(Peran::StafBiroImmersion),
    };
    if !peran_ok {
        return Err(GalatApi::Dilarang(match b.aksi {
            AksiKunjungan::Selesaikan => "Hanya petugas yang ditunjuk yang dapat menyelesaikan kunjungan dan mengisi berita acara. Peran lain tidak dapat melakukannya atas nama petugas.".into(),
            AksiKunjungan::Batalkan => "Hanya Staf Biro Immersion yang dapat membatalkan kunjungan.".into(),
        }));
    }
    if k.status != "dijadwalkan" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Kunjungan ini sudah {}, jadi tidak dapat diubah. Buat kunjungan baru bila perlu.",
            k.status
        )));
    }
    let peran = if b.aksi == AksiKunjungan::Batalkan {
        peran_pemakai(&pengguna, &[Peran::StafBiroImmersion])
    } else {
        peran_pemakai(
            &pengguna,
            &[Peran::StafBiroImmersion, Peran::DosenPembimbing],
        )
    };
    let (ke, aksi_nama, alasan) = match b.aksi {
        AksiKunjungan::Selesaikan => {
            if !k.sudah_tiba {
                return Err(GalatApi::UrutanTidakSah(format!(
                    "Kunjungan dijadwalkan pada {}. Berita acara baru dapat diisi mulai hari itu.",
                    tanggal_indonesia(k.tanggal)
                )));
            }
            let ringkasan = teks_wajib(
                b.ringkasan.as_deref().unwrap_or(""),
                "Ringkasan hasil kunjungan",
                MAKS_TEKS,
            )?;
            let temuan = match b.temuan.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                Some(t) if t.chars().count() > MAKS_TEKS => {
                    return Err(GalatApi::DataTidakValid(format!(
                        "Temuan paling banyak {MAKS_TEKS} karakter. Ringkas lalu simpan lagi."
                    )))
                }
                t => t.map(str::to_string),
            };
            sqlx::query!(
                "UPDATE kunjungan SET status = 'selesai', ringkasan = $2, temuan = $3, selesai_pada = now(),
                        status_sejak = now() WHERE id = $1",
                id,
                ringkasan,
                temuan
            )
            .execute(&mut *tx)
            .await?;
            notifikasi_peran(
                &mut tx,
                k.berkas_id,
                "kunjungan_selesai",
                Peran::StafBiroImmersion,
                &format!(
                    "Berita acara kunjungan {} sudah diisi: {}",
                    tanggal_indonesia(k.tanggal),
                    k.tujuan
                ),
                &format!("/modul/monitoring/kunjungan/{id}"),
            )
            .await?;
            ("selesai", "selesaikan", None)
        }
        AksiKunjungan::Batalkan => {
            let alasan = teks_wajib(
                b.alasan.as_deref().unwrap_or(""),
                "Alasan pembatalan",
                MAKS_TUJUAN,
            )?;
            sqlx::query!(
                "UPDATE kunjungan SET status = 'dibatalkan', alasan_batal = $2, status_sejak = now() WHERE id = $1",
                id,
                alasan
            )
            .execute(&mut *tx)
            .await?;
            for u in penerima_jadwal(&mut tx, id, pengguna.id).await? {
                notifikasi_orang(
                    &mut tx,
                    k.berkas_id,
                    "kunjungan_dibatalkan",
                    u,
                    &format!(
                        "Kunjungan {} dibatalkan: {alasan}",
                        tanggal_indonesia(k.tanggal)
                    ),
                    &format!("/modul/monitoring/kunjungan/{id}"),
                )
                .await?;
            }
            ("dibatalkan", "batalkan", Some(alasan))
        }
    };
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "kunjungan",
            id,
            dari: Some("dijadwalkan"),
            ke,
            aksi: aksi_nama,
            pelaku: Some(pengguna.id),
            peran,
            alasan: alasan.as_deref(),
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: &format!("{aksi_nama}_kunjungan"),
            entitas: "kunjungan",
            entitas_id: Some(id),
            peran,
            nilai_lama: Some(json!({ "status": "dijadwalkan" })),
            nilai_baru: Some(json!({ "status": ke })),
            alasan: alasan.as_deref(),
        },
    )
    .await?;
    let baru = muat(&mut tx, Some(id), None)
        .await?
        .pop()
        .ok_or_else(tidak_ada)?;
    tx.commit().await?;
    Ok(Json(baru.ke_dto(&pengguna)))
}

// ---------------------------------------------------------------------------------------------------------------
// Lampiran berita acara

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterLampiran {
    /// Nama berkas asli untuk ditampilkan (opsional).
    pub nama: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilLampiran {
    pub nama_asli: String,
    pub jenis_isi: String,
    pub ukuran_byte: i32,
}

/// Petugas mengunggah (atau mengganti) lampiran berita acara sebagai isi mentah permintaan, selagi kunjungan masih
/// dijadwalkan. PDF, PNG, atau JPEG, maksimal 5 MB.
#[utoipa::path(post, path = "/api/monitoring/kunjungan/{id}/lampiran", operation_id = "monitoring_unggah_lampiran_kunjungan",
    params(("id" = Uuid, Path, description = "ID kunjungan"), ParameterLampiran),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses(
    (status = 201, body = HasilLampiran),
    (status = 403, body = BodyGalat, description = "Bukan petugas kunjungan ini"),
    (status = 404, body = BodyGalat, description = "Kunjungan tidak ada"),
    (status = 409, body = BodyGalat, description = "Kunjungan sudah selesai atau dibatalkan"),
    (status = 413, body = BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = BodyGalat, description = "Isi berkas tidak valid"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unggah_lampiran(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    Query(q): Query<ParameterLampiran>,
    isi: Bytes,
) -> Result<(StatusCode, Json<HasilLampiran>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("unggah lampiran kunjungan ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let mut tx = status.db.begin().await?;
    sqlx::query_scalar!("SELECT id FROM kunjungan WHERE id = $1 FOR UPDATE", id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(tidak_ada)?;
    let k = muat_satu_dengan_akses(&mut tx, &pengguna, id).await?;
    if k.petugas_id != pengguna.id {
        return Err(GalatApi::Dilarang(
            "Hanya petugas yang ditunjuk yang dapat mengunggah lampiran berita acara.".into(),
        ));
    }
    if k.status != "dijadwalkan" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Kunjungan ini sudah {}, jadi lampirannya tidak dapat diubah.",
            k.status
        )));
    }
    if isi.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Berkas kosong. Pilih berkas PDF, PNG, atau JPEG yang berisi lalu unggah lagi.".into(),
        ));
    }
    if isi.len() > MAKS_BYTE {
        return Err(GalatApi::IsiTerlaluBesar);
    }
    let Some((jenis_isi, ekstensi)) = jenis_dari_isi(&isi) else {
        return Err(GalatApi::DataTidakValid(
            "Jenis berkas tidak didukung. Unggah berkas PDF, PNG, atau JPEG (maksimal 5 MB)."
                .into(),
        ));
    };
    let nama_asli = nama_tampil(q.nama.as_deref(), &format!("berita-acara.{ekstensi}"));
    let sha = Sha256::digest(&isi).to_vec();
    let ukuran = i32::try_from(isi.len()).map_err(|_| GalatApi::IsiTerlaluBesar)?;
    let lama = sqlx::query_scalar!("SELECT kunci_lampiran FROM kunjungan WHERE id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    let kunci = format!("kunjungan/{id}/{}", Uuid::new_v4());
    sqlx::query!(
        "UPDATE kunjungan SET kunci_lampiran = $2, nama_lampiran = $3, jenis_lampiran = $4, sha256_lampiran = $5
         WHERE id = $1",
        id,
        kunci,
        nama_asli,
        jenis_isi,
        sha
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unggah_lampiran_kunjungan",
            entitas: "kunjungan",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &[Peran::StafBiroImmersion, Peran::DosenPembimbing]),
            nilai_lama: None,
            nilai_baru: Some(json!({ "jenis_isi": jenis_isi, "ukuran_byte": ukuran, "mengganti": lama.is_some() })),
            alasan: None,
        },
    )
    .await?;
    // Tulis ke penyimpanan SEBELUM commit: bila gagal, metadata ikut batal dan tidak ada lampiran "hantu".
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &nama_unduh(&nama_asli))
        .await
    {
        tracing::error!(error = %e, "gagal menulis lampiran kunjungan ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await;
        return Err(e.into());
    }
    if let Some(lama) = lama {
        // Lampiran yang diganti tidak lagi dirujuk siapa pun; gagal menghapusnya tidak membatalkan unggahan.
        if let Err(e) = simpanan.hapus(&lama).await {
            tracing::warn!(error = %e, "lampiran kunjungan lama tidak terhapus dari penyimpanan");
        }
    }
    Ok((
        StatusCode::CREATED,
        Json(HasilLampiran {
            nama_asli,
            jenis_isi: jenis_isi.to_string(),
            ukuran_byte: ukuran,
        }),
    ))
}

/// Tautan unduh bertanda tangan (5 menit) untuk lampiran berita acara. Hanya yang berhak membaca berita acara;
/// pembukaan dicatat di audit.
#[utoipa::path(get, path = "/api/monitoring/kunjungan/{id}/lampiran", operation_id = "monitoring_unduh_lampiran_kunjungan",
    params(("id" = Uuid, Path, description = "ID kunjungan")), responses(
    (status = 200, body = TautanUnduh),
    (status = 403, body = BodyGalat, description = "Tidak berhak membaca berita acara"),
    (status = 404, body = BodyGalat, description = "Kunjungan atau lampiran tidak ada"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unduh_lampiran(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<TautanUnduh>, GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        return Err(GalatApi::LayananTidakTersedia);
    };
    let mut tx = status.db.begin().await?;
    let k = muat_satu_dengan_akses(&mut tx, &pengguna, id).await?;
    if !k.akses(&pengguna).isi {
        return Err(GalatApi::Dilarang(
            "Anda hanya dapat melihat jadwal kunjungan ini. Berita acara dan lampirannya hanya untuk pengelola, petugas, Dosen Pembimbing, dan Kaprodi.".into(),
        ));
    }
    let l = sqlx::query!(
        "SELECT kunci_lampiran, nama_lampiran FROM kunjungan WHERE id = $1",
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    let (Some(kunci), Some(nama)) = (l.kunci_lampiran, l.nama_lampiran) else {
        return Err(GalatApi::TidakDitemukan(
            "Kunjungan ini tidak punya lampiran berita acara.".into(),
        ));
    };
    let url = simpanan
        .url_unduh(&kunci, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan unduh lampiran kunjungan");
            GalatApi::LayananTidakTersedia
        })?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unduh_lampiran_kunjungan",
            entitas: "kunjungan",
            entitas_id: Some(id),
            peran: peran_pemakai(
                &pengguna,
                &[
                    Peran::StafBiroImmersion,
                    Peran::KepalaBiroImmersion,
                    Peran::DosenPembimbing,
                    Peran::Kaprodi,
                ],
            ),
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(TautanUnduh {
        url,
        berlaku_detik: DETIK_TAUTAN,
        nama,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterCalonPetugas {
    /// Kunjungan berkas: menambahkan Dosen Pembimbing berkas itu sebagai calon. Kosong = hanya Staf Biro.
    pub berkas_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CalonPetugas {
    pub id: Uuid,
    pub nama: String,
    /// `staf_biro_immersion` atau `dosen_pembimbing`.
    pub peran: String,
}

/// Calon petugas untuk menjadwalkan kunjungan: semua Staf Biro aktif, dan Dosen Pembimbing berkas bila `berkas_id`
/// diberikan. Aturan sama dengan validasi saat menjadwalkan, jadi daftar ini tidak pernah memuat orang yang akan ditolak.
#[utoipa::path(get, path = "/api/monitoring/kunjungan/calon-petugas", operation_id = "monitoring_calon_petugas",
    params(ParameterCalonPetugas), responses(
    (status = 200, body = Vec<CalonPetugas>),
    (status = 403, body = BodyGalat, description = "Hanya Staf Biro Immersion"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn calon_petugas(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterCalonPetugas>,
) -> Result<Json<Vec<CalonPetugas>>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::StafBiroImmersion])?;
    let mut calon: Vec<CalonPetugas> = sqlx::query!(
        r#"SELECT DISTINCT u.id, u.nama
           FROM peran_pengguna pp JOIN pengguna u ON u.id = pp.pengguna_id
           WHERE pp.peran = 'staf_biro_immersion' AND u.aktif
             AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
           ORDER BY u.nama"#
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| CalonPetugas {
        id: r.id,
        nama: r.nama,
        peran: "staf_biro_immersion".into(),
    })
    .collect();
    if let Some(berkas_id) = q.berkas_id {
        let objek = muat_objek_berkas(&status.db, berkas_id).await?;
        if let Some(dosen) = objek.dosen_pembimbing_pengguna_id {
            let nama =
                sqlx::query_scalar!("SELECT nama FROM pengguna WHERE id = $1 AND aktif", dosen)
                    .fetch_optional(&status.db)
                    .await?;
            if let Some(nama) = nama {
                if !calon.iter().any(|c| c.id == dosen) {
                    calon.push(CalonPetugas {
                        id: dosen,
                        nama,
                        peran: "dosen_pembimbing".into(),
                    });
                }
            }
        }
    }
    Ok(Json(calon))
}
