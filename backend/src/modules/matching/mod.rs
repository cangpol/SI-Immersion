//! M5 Matching dan Penempatan (Tahap 4). Mahasiswa Eligible memilih paling banyak 3 preferensi lowongan; Staf Biro
//! melihat rekomendasi kecocokan dan mengirim shortlist; PIC Mitra menerima atau menolak; Kepala Biro menetapkan
//! penempatan setelah catatan CPL Kaprodi; Learning Agreement ditandatangani berurutan.
//! Perpindahan status Berkas tetap HANYA lewat `workflow::jalankan_aksi`.

pub mod kandidat;
pub mod kecocokan;
pub mod penempatan;
pub mod preferensi;
pub mod rekomendasi;

use axum::{
    routing::{get, post},
    Router,
};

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
        .route(
            "/api/matching/berkas/{id}/kandidat",
            get(kandidat::per_berkas).post(kandidat::shortlist),
        )
        .route("/api/matching/kandidat", get(kandidat::untuk_mitra))
        .route("/api/kandidat/{id}/aksi", post(kandidat::aksi))
        .route(
            "/api/matching/berkas/{id}/catatan-cpl",
            get(penempatan::lihat_catatan).put(penempatan::simpan_catatan),
        )
        .route(
            "/api/matching/berkas/{id}/penempatan",
            post(penempatan::tetapkan),
        )
}
