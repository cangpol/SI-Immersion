use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{app::Status, error::GalatApi};

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusLayanan {
    /// `sehat` atau `siap`
    pub status: String,
}

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/health", get(sehat))
        .route("/api/ready", get(siap))
}

/// Proses hidup. Tidak menyentuh database.
#[utoipa::path(get, path = "/api/health", responses((status = 200, body = StatusLayanan)))]
pub async fn sehat() -> Json<StatusLayanan> {
    Json(StatusLayanan {
        status: "sehat".into(),
    })
}

/// Siap melayani: koneksi database berfungsi.
#[utoipa::path(get, path = "/api/ready", responses(
    (status = 200, body = StatusLayanan),
    (status = 503, body = GalatApi),
))]
pub async fn siap(State(status): State<Status>) -> Result<Json<StatusLayanan>, GalatApi> {
    match sqlx::query("SELECT 1").execute(&status.db).await {
        Ok(_) => Ok(Json(StatusLayanan {
            status: "siap".into(),
        })),
        Err(e) => {
            tracing::error!(error = %e, "cek database gagal");
            Err(GalatApi::baru(
                StatusCode::SERVICE_UNAVAILABLE,
                "db_tidak_siap",
                "Database belum dapat dihubungi. Pastikan PostgreSQL berjalan dan DATABASE_URL benar, lalu coba lagi.",
            ))
        }
    }
}
