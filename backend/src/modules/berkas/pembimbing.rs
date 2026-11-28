//! Layar Kaprodi "Penunjukan Pembimbing": daftar berkas (tanpa atau sudah punya pembimbing) dan dosen yang boleh
//! dipilih. Aturan aksinya ada di `workflow::pembimbing`; di sini hanya HTTP dan kueri baca.

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::{types::Uuid, PgPool};
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::inbox::pola_cari,
    workflow::{
        pembimbing::{self, prodi_kaprodi, status_bimbingan_teks, AksiPembimbing, Perintah},
        StatusBerkas,
    },
};

const UKURAN_BAWAAN: i64 = 20;
const UKURAN_MAKS: i64 = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DaftarPembimbing {
    /// Berkas tanpa pembimbing aktif: belum ditunjuk, atau pembimbingnya tidak lagi berperan.
    #[default]
    Tanpa,
    /// Berkas yang pembimbingnya aktif (untuk diganti).
    Ada,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPembimbing {
    /// Mulai dari 1.
    pub halaman: Option<i64>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<i64>,
    /// Cari nama atau NIM mahasiswa.
    pub cari: Option<String>,
    /// Bawaan `tanpa`.
    pub daftar: Option<DaftarPembimbing>,
}

#[derive(Serialize, ToSchema)]
pub struct BerkasPembimbing {
    pub id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi_id: Uuid,
    pub prodi: String,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    /// Nama pembimbing saat ini (kosong bila belum ditunjuk).
    pub pembimbing: Option<String>,
    /// Pembimbing tercatat tetapi tidak lagi aktif di prodi ini: pakai `ganti_pembimbing` (alasan wajib).
    pub pembimbing_nonaktif: bool,
}

#[derive(Serialize, ToSchema)]
pub struct DosenPilihan {
    pub id: Uuid,
    pub nama: String,
    pub nidn: String,
    /// Prodi tempat peran Dosen Pembimbingnya berlaku; hanya boleh dipilih untuk mahasiswa prodi ini.
    pub prodi_id: Uuid,
    /// Jumlah berkas yang sedang ia bimbing (Eligible sampai Berjalan, termasuk Intervensi), lintas prodi.
    pub bimbingan_aktif: i64,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanPembimbing {
    pub berkas: Vec<BerkasPembimbing>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
    /// Semua dosen yang boleh dipilih di prodi yang Anda pimpin.
    pub dosen: Vec<DosenPilihan>,
}

/// Berkas di prodi Anda yang pembimbingnya dapat ditunjuk atau diganti, beserta dosen pilihan dan beban bimbingannya.
#[utoipa::path(get, path = "/api/pembimbing", operation_id = "pembimbing_daftar", params(ParameterPembimbing), responses(
    (status = 200, body = HalamanPembimbing),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Kaprodi"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPembimbing>,
) -> Result<Json<HalamanPembimbing>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Kaprodi])?;
    let halaman = q.halaman.unwrap_or(1).clamp(1, 1_000_000);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let tanpa = q.daftar.unwrap_or_default() == DaftarPembimbing::Tanpa;
    let pola = pola_cari(q.cari.as_deref());
    let prodi = prodi_kaprodi(&pengguna);
    let statuses = status_bimbingan_teks();

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE m.prodi_id = ANY($1) AND b.status::text = ANY($2)
             AND (NOT pembimbing_aktif(b.dosen_pembimbing_id, m.prodi_id)) = $3
             AND ($4::text IS NULL OR m.nama ILIKE $4 OR m.nim ILIKE $4)"#,
        &prodi,
        &statuses,
        tanpa,
        pola
    )
    .fetch_one(&status.db)
    .await?;

    // Yang sedang pelaksanaan tampil lebih dulu: tanpa pembimbing, logbooknya tidak bisa divalidasi.
    let berkas = sqlx::query!(
        r#"SELECT b.id, b.status AS "status: StatusBerkas", m.nama AS mahasiswa, m.nim, m.prodi_id,
                  pr.nama AS prodi, d.nama AS "pembimbing?",
                  (b.dosen_pembimbing_id IS NOT NULL AND NOT pembimbing_aktif(b.dosen_pembimbing_id, m.prodi_id)) AS "pembimbing_nonaktif!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id
           WHERE m.prodi_id = ANY($1) AND b.status::text = ANY($2)
             AND (NOT pembimbing_aktif(b.dosen_pembimbing_id, m.prodi_id)) = $3
             AND ($4::text IS NULL OR m.nama ILIKE $4 OR m.nim ILIKE $4)
           ORDER BY (b.status IN ('berjalan', 'intervensi')) DESC, b.status_sejak, b.id
           LIMIT $5 OFFSET $6"#,
        &prodi,
        &statuses,
        tanpa,
        pola,
        ukuran,
        (halaman - 1) * ukuran
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| BerkasPembimbing {
        id: r.id,
        mahasiswa: r.mahasiswa,
        nim: r.nim,
        prodi_id: r.prodi_id,
        prodi: r.prodi,
        status: r.status,
        status_label: r.status.label(),
        pembimbing: r.pembimbing,
        pembimbing_nonaktif: r.pembimbing_nonaktif,
    })
    .collect();

    let dosen = sqlx::query_as!(
        DosenPilihan,
        r#"SELECT DISTINCT d.id, d.nama, d.nidn, pp.prodi_id AS "prodi_id!",
                  (SELECT count(*) FROM berkas_immersion b
                    WHERE b.dosen_pembimbing_id = d.id AND b.status::text = ANY($2)) AS "bimbingan_aktif!"
           FROM dosen d
           JOIN pengguna p ON p.id = d.pengguna_id
           JOIN peran_pengguna pp ON pp.pengguna_id = p.id AND pp.peran = 'dosen_pembimbing'
                AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
           WHERE d.aktif AND p.aktif AND pp.prodi_id = ANY($1)
           ORDER BY d.nama, d.id"#,
        &prodi,
        &statuses
    )
    .fetch_all(&status.db)
    .await?;

    Ok(Json(HalamanPembimbing {
        berkas,
        total,
        halaman,
        ukuran,
        dosen,
    }))
}

/// Isi permintaan aksi pembimbing. Sengaja tanpa field status.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPembimbing {
    pub aksi: AksiPembimbing,
    /// 1 sampai 50 berkas.
    pub berkas_ids: Vec<Uuid>,
    pub dosen_id: Uuid,
    /// Wajib untuk `ganti_pembimbing`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilPembimbing {
    /// Jumlah berkas yang berubah.
    pub jumlah: usize,
    /// Nama pembimbing yang ditunjuk.
    pub dosen: String,
}

/// Menunjuk atau mengganti Dosen Pembimbing. Semua berkas berhasil, atau tidak ada yang berubah.
#[utoipa::path(post, path = "/api/pembimbing", operation_id = "pembimbing_aksi", request_body = BodyPembimbing, responses(
    (status = 200, body = HasilPembimbing),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Kaprodi, atau ada berkas di luar prodi Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Status berkas atau keberadaan pembimbing tidak sesuai aksi"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong, pilihan berkas tidak sah, atau dosen tidak memenuhi syarat"),
))]
pub async fn jalankan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyPembimbing>,
) -> Result<Json<HasilPembimbing>, GalatApi> {
    let hasil = pembimbing::jalankan(
        &status.db,
        &konteks,
        &pengguna,
        Perintah {
            aksi: b.aksi,
            berkas_ids: &b.berkas_ids,
            dosen_id: b.dosen_id,
            alasan: b.alasan.as_deref(),
        },
    )
    .await?;
    Ok(Json(HasilPembimbing {
        jumlah: hasil.jumlah,
        dosen: hasil.dosen,
    }))
}

/// Berkas Berjalan (termasuk Intervensi) tanpa pembimbing aktif di prodi yang dipimpin pengguna; 0 bagi selain Kaprodi.
/// Dipakai peringatan di Inbox.
pub(crate) async fn jumlah_berjalan_tanpa_pembimbing(
    db: &PgPool,
    pengguna: &Pengguna,
) -> Result<i64, sqlx::Error> {
    let prodi = prodi_kaprodi(pengguna);
    if prodi.is_empty() {
        return Ok(0);
    }
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE m.prodi_id = ANY($1) AND b.status IN ('berjalan', 'intervensi')
             AND NOT pembimbing_aktif(b.dosen_pembimbing_id, m.prodi_id)"#,
        &prodi
    )
    .fetch_one(db)
    .await
}
