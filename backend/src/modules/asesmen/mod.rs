//! M8 Asesmen dan Rekognisi. Irisan B: penilaian per semester per komponen rubrik. Irisan C: konversi 40 SKS dan posting. Rubrik dan bobot dibaca dari Aturan
//! Skema program berkas (tidak ada `if skema == ...`). Dosen Pembimbing atau Mentor mengisi komponen menurut `penilai`
//! pada rubrik, sistem menghitung kelengkapan dan nilai berbobot, Kaprodi menetapkan. Nilai hanya lahir di sini.

pub mod koreksi;
pub mod penilaian;
pub mod rekognisi;

use axum::{
    routing::{get, post},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/asesmen/berkas", get(penilaian::daftar_berkas))
        .route("/api/asesmen/berkas/{id}/penilaian", get(penilaian::lihat))
        .route(
            "/api/asesmen/berkas/{id}/penilaian/{semester}/nilai",
            post(penilaian::isi_nilai),
        )
        .route("/api/asesmen/penilaian", get(penilaian::daftar))
        .route("/api/asesmen/penilaian/{id}/aksi", post(penilaian::aksi))
        .route("/api/asesmen/rekognisi", get(rekognisi::daftar))
        .route("/api/asesmen/berkas/{id}/koreksi", post(koreksi::ajukan))
        .route("/api/asesmen/koreksi", get(koreksi::daftar))
        .route("/api/asesmen/koreksi/{id}", get(koreksi::detail))
        .route("/api/asesmen/koreksi/{id}/aksi", post(koreksi::aksi))
        .route("/api/asesmen/berkas/{id}/rekognisi", get(rekognisi::lihat))
        .route(
            "/api/asesmen/berkas/{id}/rekognisi/posting",
            post(rekognisi::posting),
        )
}
