//! M11 Keuangan. Biro Keuangan menetapkan komponen biaya per program, menerbitkan tagihan per berkas, dan
//! mengonfirmasi pelunasan; status yang sama juga bisa diimpor dari sistem keuangan (`jobs::keuangan`), lewat fungsi
//! `tagihan::tandai_lunas` yang sama. Modul lain (rekognisi) hanya MEMBACA `status_keuangan`, tidak pernah menulisnya.

pub mod komponen;
pub mod tagihan;

use axum::{
    routing::{get, post},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route(
            "/api/keuangan/program/{id}/komponen",
            post(komponen::tambah).get(komponen::daftar),
        )
        .route(
            "/api/keuangan/program/{id}/tagihan",
            post(tagihan::terbitkan),
        )
        .route("/api/keuangan/program", get(komponen::daftar_program))
        .route("/api/keuangan/tagihan", get(tagihan::daftar))
        .route("/api/keuangan/tagihan/{id}/aksi", post(tagihan::aksi))
        .route("/api/keuangan/berkas/{id}", get(tagihan::per_berkas))
}
