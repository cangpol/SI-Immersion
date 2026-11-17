use immersion_backend::{
    app::{bangun_router, Status},
    config::Konfigurasi,
};
use sqlx::postgres::PgPoolOptions;
use tokio::{net::TcpListener, signal};
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let konfig = Konfigurasi::dari_lingkungan()?;
    // Koneksi malas: /api/health tetap hidup walau database belum menyala.
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect_lazy(&konfig.database_url)?;

    let router = bangun_router(Status { db }, konfig.cors_origin.as_deref());
    let listener = TcpListener::bind(&konfig.alamat_bind).await?;
    tracing::info!(alamat = %konfig.alamat_bind, "server berjalan");
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
