//! M6 Presensi foto berlokasi. Foto hanya dari kamera di aplikasi, lokasi hanya diambil saat tombol absen ditekan, dan
//! waktu hanya dari server. Tidak ada unggah dari galeri dan tidak ada jalur absen susulan.
//! Irisan A: perhitungan murni (jarak, hasil, jadwal) dan skema basis data. Irisan B: absen, kalender, dan foto.

pub mod absen;
pub mod geo;
pub mod jadwal;

use axum::Router;

use crate::app::Status;

pub fn rute() -> Router<Status> {
    absen::rute()
}
