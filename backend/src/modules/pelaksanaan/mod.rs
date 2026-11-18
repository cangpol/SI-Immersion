//! M6 Pelaksanaan (Tahap 5 dan 6): logbook mingguan dan laporan berkala. Siklus keduanya berdiri sendiri (bukan status
//! Berkas), jadi aksinya divalidasi di modul ini dan ditulis ke `riwayat_status` serta `jejak_audit` dalam transaksi yang
//! sama dengan perubahannya. Frontend hanya mengirim AKSI, tidak pernah status.
//! Logbook HANYA dibuat dan diisi mahasiswa pemilik berkas; tidak ada endpoint pembuatan untuk peran lain.

pub mod antrean;
pub mod bukti;
pub mod laporan;
pub mod logbook;

use axum::{
    routing::{delete, get, post},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/pelaksanaan/berkas/{id}/logbook", get(logbook::daftar))
        .route(
            "/api/pelaksanaan/berkas/{id}/logbook/{minggu}",
            get(logbook::detail).put(logbook::simpan),
        )
        .route("/api/pelaksanaan/antrean", get(antrean::antrean))
        .route("/api/pelaksanaan/berkas/{id}/laporan", get(laporan::daftar))
        .route("/api/pelaksanaan/laporan/{id}/aksi", post(laporan::aksi))
        .route("/api/pelaksanaan/laporan/{id}/unduh", get(laporan::unduh))
        .route("/api/pelaksanaan/logbook/{id}/aksi", post(logbook::aksi))
        .route("/api/pelaksanaan/bukti/{id}/unduh", get(bukti::unduh))
        .route("/api/pelaksanaan/bukti/{id}", delete(bukti::hapus))
}
