//! M5 Matching dan Penempatan (Tahap 4). Mahasiswa Eligible memilih paling banyak 3 preferensi lowongan; Staf Biro
//! melihat rekomendasi kecocokan dan mengirim shortlist; PIC Mitra menerima atau menolak; Kepala Biro menetapkan
//! penempatan setelah catatan CPL Kaprodi; Learning Agreement ditandatangani berurutan.
//! Perpindahan status Berkas tetap HANYA lewat `workflow::jalankan_aksi`.

pub mod kecocokan;
pub mod preferensi;
pub mod rekomendasi;

use axum::{routing::get, Router};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route(
            "/api/berkas/{id}/preferensi",
            get(preferensi::lihat).put(preferensi::simpan),
        )
        .route("/api/matching/berkas", get(rekomendasi::daftar))
        .route(
            "/api/matching/berkas/{id}/rekomendasi",
            get(rekomendasi::rekomendasi),
        )
}
