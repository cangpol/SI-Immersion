//! M7 Monitoring dan Intervensi (Tahap 6). Irisan A: tiket Kasus dengan satu penanggung jawab menurut RACI. Irisan B:
//! kunjungan dengan berita acara dan progress report bulanan Mentor. Peringatan dini dan notifikasi menyusul.

pub mod kasus;
pub mod kunjungan;
pub mod progress_report;

use axum::{
    routing::{get, post},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/monitoring/berkas/{id}/kasus", post(kasus::buka))
        .route("/api/monitoring/kasus", get(kasus::daftar))
        .route("/api/monitoring/kasus/{id}", get(kasus::detail))
        .route(
            "/api/monitoring/kasus/{id}/calon-penanggung-jawab",
            get(kasus::calon_penanggung_jawab),
        )
        .route("/api/monitoring/kasus/{id}/aksi", post(kasus::aksi))
        .route(
            "/api/monitoring/berkas/{id}/progress-report",
            post(progress_report::isi).get(progress_report::daftar),
        )
        .merge(kunjungan::rute())
}
