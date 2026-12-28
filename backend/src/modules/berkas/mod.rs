//! Endpoint Berkas Immersion. Perubahan status HANYA lewat `workflow::jalankan_aksi`; tidak ada endpoint
//! yang menerima field status dari klien.

pub mod daftar;
pub mod detail;
pub mod dokumen;
pub mod pembimbing;
pub mod pendaftaran;

use axum::{
    extract::{Path, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    auth::{muat_objek_berkas, wajib_dalam_cakupan, Pengguna},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    workflow::{self, Aksi, AksiTersedia, Pemicu, StatusBerkas},
};

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/berkas", get(daftar::daftar))
        .route("/api/berkas/{id}", get(lihat))
        .route("/api/berkas/{id}/aksi", post(jalankan))
        .route("/api/berkas/{id}/isian", put(pendaftaran::simpan_isian))
        .route("/api/pendaftaran/saya", get(pendaftaran::saya))
        .route("/api/pendaftaran", post(pendaftaran::daftar))
        .route(
            "/api/pembimbing",
            get(pembimbing::daftar).post(pembimbing::jalankan),
        )
        .merge(dokumen::rute())
}

#[derive(Serialize, ToSchema)]
pub struct RingkasanBerkas {
    pub id: Uuid,
    pub status: StatusBerkas,
    /// Teks status untuk ditampilkan.
    pub status_label: &'static str,
    /// Tahap 3 sampai 8; kosong pada status akhir (tidak lolos, mengundurkan diri, dst.).
    pub tahap: Option<i16>,
    pub status_sejak: String,
    pub versi: i32,
    pub periode_id: Uuid,
    pub periode: String,
    pub program_id: Option<Uuid>,
    pub nim: String,
    pub mahasiswa: String,
    pub prodi: String,
    /// Data pendaftaran (SIAKAD, isian, dokumen wajib, eligibilitas). Kosong bagi peran mitra dan kerja sama.
    pub pendaftaran: Option<detail::DetailPendaftaran>,
    /// Aksi yang boleh Anda lakukan sekarang. Hanya petunjuk tampilan; server memeriksa ulang saat aksi dikirim.
    pub aksi_tersedia: Vec<AksiTersedia>,
}

pub(crate) async fn ringkasan(
    status: &Status,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<RingkasanBerkas, GalatApi> {
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(pengguna, &objek)?;

    let b = sqlx::query!(
        r#"SELECT b.id, b.mahasiswa_id, b.status AS "status: StatusBerkas", b.tahap AS "tahap?", b.versi, b.program_id,
                  to_char(b.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  p.id AS periode_id, p.nama AS periode,
                  m.nim, m.nama AS mahasiswa, pr.nama AS prodi
           FROM berkas_immersion b
           JOIN periode p ON p.id = b.periode_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.id = $1"#,
        id
    )
    .fetch_one(&status.db)
    .await?;

    let aksi_tersedia = workflow::aksi_tersedia(&status.db, pengguna, &objek, b.status).await?;
    let pendaftaran = detail::muat(
        &status.db,
        pengguna,
        &objek,
        b.id,
        b.mahasiswa_id,
        b.program_id,
        b.status,
    )
    .await?;
    Ok(RingkasanBerkas {
        id: b.id,
        status: b.status,
        status_label: b.status.label(),
        tahap: b.tahap,
        status_sejak: b.status_sejak,
        versi: b.versi,
        periode_id: b.periode_id,
        periode: b.periode,
        program_id: b.program_id,
        nim: b.nim,
        mahasiswa: b.mahasiswa,
        prodi: b.prodi,
        pendaftaran,
        aksi_tersedia,
    })
}

/// Ringkasan berkas beserta aksi yang tersedia bagi pengguna saat ini.
#[utoipa::path(get, path = "/api/berkas/{id}", params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = RingkasanBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Berkas di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<RingkasanBerkas>, GalatApi> {
    Ok(Json(ringkasan(&status, &pengguna, id).await?))
}

/// Isi permintaan aksi. Sengaja TANPA field status: klien hanya mengirim aksi.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksi {
    pub aksi: Aksi,
    /// Wajib untuk aksi yang menolak/mengembalikan/membatalkan.
    pub alasan: Option<String>,
}

/// Menjalankan satu aksi pada berkas, lalu mengembalikan ringkasan terbaru.
#[utoipa::path(post, path = "/api/berkas/{id}/aksi", params(("id" = Uuid, Path, description = "ID berkas")),
    request_body = BodyAksi, responses(
    (status = 200, body = RingkasanBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran atau cakupan tidak sesuai, atau pengaju menyetujui sendiri"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Urutan tidak sah, atau aksi tidak dijalankan lewat endpoint ini"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong atau prasyarat belum terpenuhi"),
))]
pub async fn jalankan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksi>,
) -> Result<Json<RingkasanBerkas>, GalatApi> {
    workflow::jalankan_aksi(
        &status.db,
        &konteks,
        Pemicu::Pengguna(&pengguna),
        id,
        b.aksi,
        b.alasan.as_deref(),
    )
    .await?;
    Ok(Json(ringkasan(&status, &pengguna, id).await?))
}
