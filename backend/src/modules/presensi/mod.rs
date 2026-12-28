//! M6 Presensi foto berlokasi. Foto hanya dari kamera di aplikasi, lokasi hanya diambil saat tombol absen ditekan, dan
//! waktu hanya dari server. Tidak ada unggah dari galeri dan tidak ada jalur absen susulan.
//! Irisan A: perhitungan murni (jarak, hasil, jadwal) dan skema basis data. Irisan B: absen, kalender, dan foto. Irisan C: keputusan Mentor dan izin.

pub mod absen;
pub mod geo;
pub mod izin;
pub mod jadwal;
pub mod keputusan;
pub mod kode;
pub mod ringkasan;

use axum::Router;

use crate::app::Status;

pub fn rute() -> Router<Status> {
    use axum::routing::{get, post};
    absen::rute()
        .merge(izin::rute())
        .route("/api/presensi/kode", get(kode::kode))
        .route("/api/presensi/ringkasan", get(ringkasan::ringkasan))
        .route("/api/presensi/{id}/aksi", post(keputusan::aksi))
}
