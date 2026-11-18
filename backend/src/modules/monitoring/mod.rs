//! M7 Monitoring dan Intervensi (Tahap 6). Irisan A: tiket Kasus dengan satu penanggung jawab menurut RACI.
//! Kunjungan, progress report, peringatan dini, dan notifikasi menyusul di irisan berikutnya.

pub mod kasus;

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
}
