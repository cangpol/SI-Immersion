use axum::{http::StatusCode, response::IntoResponse, response::Response, Json};
use serde::Serialize;
use utoipa::ToSchema;

/// Format galat API: `{ "kode": "...", "pesan": "..." }`.
#[derive(Debug, Serialize, ToSchema)]
pub struct GalatApi {
    pub kode: String,
    pub pesan: String,
    #[serde(skip)]
    #[schema(ignore)]
    pub status: u16,
}

impl GalatApi {
    pub fn baru(status: StatusCode, kode: &str, pesan: &str) -> Self {
        Self {
            kode: kode.into(),
            pesan: pesan.into(),
            status: status.as_u16(),
        }
    }
}

impl IntoResponse for GalatApi {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(self)).into_response()
    }
}
