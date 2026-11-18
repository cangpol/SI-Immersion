//! M10 Gate dan keputusan pimpinan. Gate berlaku untuk satu periode sekaligus: Biro Immersion menyusun paket dari
//! data berkas (kelayakan dihitung server, tidak diketik), Dekan memberi catatan, WR Akademik meninjau, dan penetap
//! (Rektor atau WR Akademik menurut konfigurasi) memutuskan. Perpindahan status Berkas tetap HANYA lewat
//! `workflow::jalankan_aksi_dalam`. Penyusunan paket, rantai keputusan, dan konfigurasi penetap ada di sini; SK PDF ada di `sk.rs`.
//! Gate yang aktif: Eligibility dan Placement. Program Readiness dan Completion menyusul bersama modul pemiliknya.

pub mod keputusan;
pub mod konfigurasi;
pub mod kriteria;
pub mod paket;
pub mod pdf;
pub mod sk;

use axum::{
    routing::{get, post, put},
    Router,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::Status;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisGate {
    Eligibility,
    Placement,
}

impl JenisGate {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Eligibility => "eligibility",
            Self::Placement => "placement",
        }
    }

    pub fn dari_str(s: &str) -> Option<Self> {
        match s {
            "eligibility" => Some(Self::Eligibility),
            "placement" => Some(Self::Placement),
            _ => None,
        }
    }
}

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/gate/paket", get(paket::daftar).post(paket::susun))
        .route("/api/gate/paket/{id}", get(paket::detail))
        .route("/api/gate/paket/{id}/sk.pdf", get(sk::unduh))
        .route("/api/gate/paket/{id}/aksi", post(keputusan::aksi))
        .route("/api/gate/paket/{id}/catatan", post(keputusan::catatan))
        .route("/api/gate/konfigurasi", get(konfigurasi::lihat))
        .route("/api/gate/konfigurasi/{jenis}", put(konfigurasi::ubah))
}
