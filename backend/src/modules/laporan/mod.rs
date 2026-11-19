//! M12 Dashboard dan Laporan. Hanya membaca: semua angka dihitung dari data operasional yang sama, jadi tidak ada
//! laporan yang disusun ulang secara manual dan tidak ada aksi yang mengubah status. Irisan D1: indikator utama per
//! periode untuk dashboard Pimpinan dan Mutu.

pub mod indikator;

use axum::{routing::get, Router};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new().route("/api/laporan/indikator", get(indikator::indikator))
}
