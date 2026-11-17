use axum::{http::HeaderValue, routing::get, Json, Router};
use sqlx::PgPool;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use utoipa::OpenApi;

use crate::{
    error::GalatApi,
    modules::kesehatan::{self, StatusLayanan},
};

#[derive(Clone)]
pub struct Status {
    pub db: PgPool,
}

#[derive(OpenApi)]
#[openapi(
    info(title = "Portal Immersion UPITRA", version = "0.1.0"),
    paths(kesehatan::sehat, kesehatan::siap),
    components(schemas(StatusLayanan, GalatApi))
)]
pub struct DokumenApi;

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(DokumenApi::openapi())
}

pub fn bangun_router(status: Status, cors_origin: Option<&str>) -> Router {
    let mut router = Router::new()
        .merge(kesehatan::rute())
        .route("/api/openapi.json", get(openapi))
        .with_state(status)
        .layer(TraceLayer::new_for_http());

    if let Some(origin) = cors_origin.and_then(|o| o.parse::<HeaderValue>().ok()) {
        router = router.layer(CorsLayer::new().allow_origin(origin));
    }
    router
}
