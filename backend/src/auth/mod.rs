//! Autentikasi dan otorisasi: sesi, peran, cakupan.

pub mod cakupan;
pub mod dev;
pub mod email;
pub mod jeda;
pub mod login;
pub mod middleware;
pub mod mitra;
pub mod oidc;
pub mod pengguna;
pub mod peran;
pub mod sandi;
mod sandi_umum;
pub mod saya;
pub mod sesi;

use axum::{
    routing::{get, post},
    Router,
};

pub use cakupan::{muat_objek_berkas, wajib_dalam_cakupan, ObjekBerkas};
pub use pengguna::{peran_pemakai, wajib_peran, Pengguna};
pub use peran::{Cakupan, Peran, PeranBerlaku};

use crate::{app::Status, config::Konfigurasi, middleware::dengan_batas_jaringan};

/// Semua rute autentikasi. Rute masuk memakai pembatas laju per IP yang lebih ketat daripada rute lain (login mitra
/// juga dibatasi per akun + IP di handler-nya). Keluar tidak ikut, supaya sesi selalu bisa diakhiri.
pub fn rute(konfig: &Konfigurasi) -> Router<Status> {
    let auth = Router::new()
        .route("/api/auth/oidc/masuk", get(oidc::masuk))
        .route("/api/auth/oidc/callback", get(oidc::callback))
        .route("/api/auth/mitra/masuk", post(mitra::masuk))
        .route("/api/auth/mitra/otp", post(mitra::verifikasi_otp))
        .route(middleware::PATH_GANTI_SANDI, post(sandi::ganti))
        .route("/api/auth/mitra/lupa-sandi", post(sandi::lupa))
        .route("/api/auth/mitra/reset-sandi", post(sandi::reset))
        .route("/api/auth/dev/masuk", post(dev::masuk_dev));
    dengan_batas_jaringan(
        auth,
        konfig.batas_laju_auth_per_menit,
        konfig.batas_laju_auth_kampus_per_menit,
        &konfig.jaringan_kampus,
        konfig.percaya_proxy,
    )
    .route(middleware::PATH_KELUAR, post(saya::keluar))
    .route("/api/saya", get(saya::saya))
    .route(
        "/api/saya/whatsapp",
        get(saya::lihat_whatsapp).put(saya::atur_whatsapp),
    )
}
