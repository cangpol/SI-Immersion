//! M12 Dashboard dan Laporan. Hanya membaca: semua angka dihitung dari data operasional yang sama, jadi tidak ada
//! laporan yang disusun ulang secara manual dan tidak ada aksi yang mengubah status. Irisan D1: indikator utama per
//! periode untuk dashboard Pimpinan dan Mutu. Irisan D2: dashboard Operasional dan Prodi. Irisan D3: Berkas Saya, Bimbingan, Mitra, Keuangan. Irisan D4: ekspor CSV dan PDF.

pub mod dashboard;
pub mod dashboard_peran;
pub mod ekspor;
pub mod indikator;

use axum::{routing::get, Router};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/laporan/indikator", get(indikator::indikator))
        .route("/api/laporan/operasional", get(dashboard::operasional))
        .route("/api/laporan/prodi", get(dashboard::prodi))
        .route(
            "/api/laporan/berkas-saya",
            get(dashboard_peran::berkas_saya),
        )
        .route("/api/laporan/bimbingan", get(dashboard_peran::bimbingan))
        .route("/api/laporan/mitra", get(dashboard_peran::mitra))
        .route("/api/laporan/keuangan", get(dashboard_peran::keuangan))
        .route("/api/laporan/ekspor/{jenis}", get(ekspor::ekspor))
}
