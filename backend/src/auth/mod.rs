//! Autentikasi dan otorisasi: sesi, peran, cakupan.

pub mod cakupan;
pub mod dev;
pub mod email;
pub mod login;
pub mod middleware;
pub mod mitra;
pub mod oidc;
pub mod pengguna;
pub mod peran;
pub mod saya;
pub mod sesi;

use axum::{
    routing::{get, post},
    Router,
};

pub use cakupan::{muat_objek_berkas, wajib_dalam_cakupan, ObjekBerkas};
pub use pengguna::{peran_pemakai, wajib_peran, Pengguna};
pub use peran::{Cakupan, Peran, PeranBerlaku};

use crate::{app::Status, config::Konfigurasi, middleware::dengan_pembatas};

/// Semua rute autentikasi. `/api/auth/*` memakai pembatas laju yang jauh lebih ketat daripada rute lain.
pub fn rute(konfig: &Konfigurasi) -> Router<Status> {
    let auth = Router::new()
        .route("/api/auth/oidc/masuk", get(oidc::masuk))
        .route("/api/auth/oidc/callback", get(oidc::callback))
        .route("/api/auth/mitra/masuk", post(mitra::masuk))
        .route("/api/auth/mitra/otp", post(mitra::verifikasi_otp))
        .route("/api/auth/dev/masuk", post(dev::masuk_dev))
        .route("/api/auth/keluar", post(saya::keluar));
    dengan_pembatas(auth, konfig.batas_laju_auth_per_menit, konfig.percaya_proxy)
        .route("/api/saya", get(saya::saya))
        .route(
            "/api/saya/whatsapp",
            get(saya::lihat_whatsapp).put(saya::atur_whatsapp),
        )
}
