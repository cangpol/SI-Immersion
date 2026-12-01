use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{app::Status, error::GalatApi};

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusLayanan {
    /// `sehat` atau `siap`
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusEmail {
    /// Pengirim SMTP terpasang. Bukan bukti bahwa pesan sampai: uji dengan `immersion-backend --uji-email`.
    Siap,
    TidakDikonfigurasi,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusSehat {
    /// `sehat`
    pub status: String,
    pub email: StatusEmail,
}

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/health", get(sehat))
        .route("/api/ready", get(siap))
}

/// Proses hidup. Tidak menyentuh database. Selalu 200 (dipakai healthcheck); `email` untuk pemantauan.
#[utoipa::path(get, path = "/api/health", responses((status = 200, body = StatusSehat)))]
pub async fn sehat(State(status): State<Status>) -> Json<StatusSehat> {
    Json(StatusSehat {
        status: "sehat".into(),
        email: if status.smtp_terpasang {
            StatusEmail::Siap
        } else {
            StatusEmail::TidakDikonfigurasi
        },
    })
}

/// Siap melayani: koneksi database berfungsi.
#[utoipa::path(get, path = "/api/ready", responses(
    (status = 200, body = StatusLayanan),
    (status = 503, body = crate::error::BodyGalat),
))]
pub async fn siap(State(status): State<Status>) -> Result<Json<StatusLayanan>, GalatApi> {
    match sqlx::query("SELECT 1").execute(&status.db).await {
        Ok(_) => Ok(Json(StatusLayanan {
            status: "siap".into(),
        })),
        Err(e) => {
            tracing::error!(error = %e, "cek database gagal");
            Err(GalatApi::DbTidakSiap)
        }
    }
}
