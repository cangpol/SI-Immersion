mod common;

use common::{get, kirim, konfig};
use immersion_backend::app::{bangun_router, Status};
use sqlx::postgres::PgPoolOptions;

fn router_tanpa_db() -> axum::Router {
    // Port 1 tidak mendengarkan: simulasi database mati.
    let db = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(500))
        .connect_lazy("postgres://x:x@127.0.0.1:1/x")
        .unwrap();
    bangun_router(Status { db }, &konfig(&[]))
}

#[tokio::test]
async fn health_sehat_tanpa_database() {
    let r = kirim(&router_tanpa_db(), get("/api/health")).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "sehat");
}

#[tokio::test]
async fn ready_503_saat_database_mati() {
    let r = kirim(&router_tanpa_db(), get("/api/ready")).await;
    assert_eq!(r.status, 503);
    assert_eq!(r.json()["kode"], "db_tidak_siap");
}

#[sqlx::test]
async fn ready_200_saat_database_hidup(pool: sqlx::PgPool) {
    let router = bangun_router(Status { db: pool }, &konfig(&[]));
    let r = kirim(&router, get("/api/ready")).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "siap");
}
