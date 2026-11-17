//! Login pengembangan: masuk sebagai akun contoh tanpa SSO. HANYA aktif bila APP_ENV=development.
//! Pemeriksaan dilakukan di handler pada setiap request, sehingga tidak bergantung pada urutan pemasangan rute.

use axum::{http::HeaderMap, response::Response};
use serde::Deserialize;
use serde_json::json;
use utoipa::ToSchema;

use super::login::{agen_pengguna, mulai_sesi, respons_login};
use crate::{
    app::Status,
    config::Lingkungan,
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

#[derive(Deserialize, ToSchema)]
pub struct MasukDev {
    /// Email akun contoh, mis. `kaprodi@contoh.upitra.test` (lihat backend/seeds/dev.sql)
    pub email: String,
}

/// Masuk tanpa SSO (hanya development).
#[utoipa::path(post, path = "/api/auth/dev/masuk", request_body = MasukDev, responses(
    (status = 200, description = "Sesi dibuat; cookie `sesi` dan `csrf` terpasang"),
    (status = 404, body = crate::error::BodyGalat, description = "Bukan lingkungan development, atau akun tidak ada"),
))]
pub async fn masuk_dev(
    axum::extract::State(status): axum::extract::State<Status>,
    konteks: KonteksPermintaan,
    headers: HeaderMap,
    JsonAman(b): JsonAman<MasukDev>,
) -> Result<Response, GalatApi> {
    if status.konfig.lingkungan != Lingkungan::Development {
        // Sengaja sama dengan rute yang tidak ada: tidak membocorkan keberadaan fitur ini di production.
        return Err(GalatApi::dari_status(axum::http::StatusCode::NOT_FOUND));
    }

    let pengguna_id = sqlx::query_scalar!(
        "SELECT id FROM pengguna WHERE lower(email) = lower($1) AND aktif",
        b.email.trim()
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Akun dengan email itu tidak ada. Jalankan backend/seeds/dev.sql untuk membuat akun contoh.".into(),
        )
    })?;

    let mut tx = status.db.begin().await?;
    let baru = mulai_sesi(
        &mut tx,
        &konteks,
        pengguna_id,
        "pengembangan",
        agen_pengguna(&headers),
    )
    .await?;
    tx.commit().await?;

    tracing::warn!(%pengguna_id, "login pengembangan dipakai (hanya boleh di development)");
    Ok(respons_login(
        &baru,
        status.konfig.cookie_secure,
        json!({ "ok": true }),
    ))
}
