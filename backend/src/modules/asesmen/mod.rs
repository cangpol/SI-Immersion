//! M8 Asesmen dan Rekognisi. Irisan B: penilaian per semester per komponen rubrik. Rubrik dan bobot dibaca dari Aturan
//! Skema program berkas (tidak ada `if skema == ...`). Dosen Pembimbing atau Mentor mengisi komponen menurut `penilai`
//! pada rubrik, sistem menghitung kelengkapan dan nilai berbobot, Kaprodi menetapkan. Nilai hanya lahir di sini.

pub mod penilaian;

use axum::{
    routing::{get, post},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/asesmen/berkas/{id}/penilaian", get(penilaian::lihat))
        .route(
            "/api/asesmen/berkas/{id}/penilaian/{semester}/nilai",
            post(penilaian::isi_nilai),
        )
        .route("/api/asesmen/penilaian", get(penilaian::daftar))
        .route("/api/asesmen/penilaian/{id}/aksi", post(penilaian::aksi))
}
