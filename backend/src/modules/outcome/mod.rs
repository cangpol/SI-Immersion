//! M9 Outcome dan Peningkatan. Irisan A: survei dan tracer study; B: ketercapaian CPL; C: evaluasi PPEPP dan tindakan perbaikan. Biro Layanan Immersion
//! menyusun dan membuka instrumen per periode; responden hanya menjawab untuk berkasnya sendiri (mahasiswa) atau
//! berkas peserta di mitranya (PIC Mitra).

pub mod cpl;
pub mod ppepp;
pub mod rekap;
pub mod survei;
pub mod tindakan;

use axum::{
    routing::{delete, get, post, put},
    Router,
};

use crate::app::Status;

pub fn rute() -> Router<Status> {
    Router::new()
        .route(
            "/api/outcome/survei/instrumen",
            get(survei::daftar_instrumen).post(survei::buat_instrumen),
        )
        .route(
            "/api/outcome/survei/instrumen/{id}/pertanyaan",
            post(survei::tambah_pertanyaan),
        )
        .route(
            "/api/outcome/survei/pertanyaan/{id}",
            delete(survei::hapus_pertanyaan),
        )
        .route(
            "/api/outcome/survei/instrumen/{id}/aksi",
            post(survei::aksi_instrumen),
        )
        .route("/api/outcome/survei/tugas", get(survei::tugas))
        .route("/api/outcome/survei/rekap", get(rekap::rekap))
        .route("/api/outcome/cpl", get(cpl::ketercapaian))
        .route("/api/outcome/ppepp", get(ppepp::baca))
        .route("/api/outcome/ppepp/{periode_id}", put(ppepp::simpan))
        .route("/api/outcome/ppepp/{periode_id}/aksi", post(ppepp::aksi))
        .route(
            "/api/outcome/tindakan",
            get(tindakan::daftar).post(tindakan::buat),
        )
        .route("/api/outcome/tindakan/{id}/aksi", post(tindakan::aksi))
        .route(
            "/api/outcome/survei/instrumen/{id}/berkas/{berkas_id}/jawaban",
            post(survei::kirim_jawaban),
        )
}
