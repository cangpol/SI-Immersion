use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use immersion_backend::app::{bangun_router, Status};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

fn router_tanpa_db() -> axum::Router {
    // Port 1 tidak mendengarkan: simulasi database mati.
    let db = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(500))
        .connect_lazy("postgres://x:x@127.0.0.1:1/x")
        .unwrap();
    bangun_router(Status { db }, None)
}

async fn ambil(path: &str) -> (u16, serde_json::Value) {
    let res = router_tanpa_db()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn health_sehat_tanpa_database() {
    let (status, body) = ambil("/api/health").await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], "sehat");
}

#[tokio::test]
async fn ready_503_saat_database_mati() {
    let (status, body) = ambil("/api/ready").await;
    assert_eq!(status, 503);
    assert_eq!(body["kode"], "db_tidak_siap");
}

#[tokio::test]
async fn openapi_memuat_kedua_endpoint() {
    let (status, body) = ambil("/api/openapi.json").await;
    assert_eq!(status, 200);
    assert!(body["paths"]["/api/health"].is_object());
    assert!(body["paths"]["/api/ready"].is_object());
}
