use std::net::SocketAddr;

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

    // Gagal cepat dengan pesan yang jelas, sebelum membuka koneksi atau port apa pun.
    let konfig = match Konfigurasi::dari_lingkungan() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    // Koneksi malas: /api/health tetap hidup walau database belum menyala.
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect_lazy(&konfig.database_url)?;

    // Pekerjaan terjadwal (kedaluwarsa PKS) berjalan sekali saat mulai, lalu tiap jam.
    immersion_backend::jobs::jalankan_berkala(db.clone(), std::time::Duration::from_secs(3600));

    // Impor SIAKAD harian, hanya bila folder CSV dikonfigurasi. Memakai role immersion_sinkron, bukan role aplikasi.
    if let (Some(folder), Some(url)) = (
        konfig.siakad_csv_dir.clone(),
        konfig.database_url_sinkron.as_deref(),
    ) {
        let db_sinkron = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(std::time::Duration::from_secs(3))
            .connect_lazy(url)?;
        immersion_backend::jobs::siakad::jalankan_berkala(
            db_sinkron,
            immersion_backend::jobs::siakad::SumberCsv { folder },
            std::time::Duration::from_secs(24 * 3600),
        );
    }

    // Impor status pembayaran dari sistem keuangan harian, hanya bila folder CSV dikonfigurasi. Memakai role aplikasi:
    // yang ditulis hanyalah pelunasan tagihan, lewat fungsi yang sama dengan konfirmasi Biro Keuangan.
    if let Some(folder) = konfig.keuangan_csv_dir.clone() {
        immersion_backend::jobs::keuangan::jalankan_berkala(
            db.clone(),
            immersion_backend::jobs::keuangan::SumberCsv { folder },
            std::time::Duration::from_secs(24 * 3600),
        );
    }

    let status = Status::baru(db, konfig.clone());
    // Penghapusan foto presensi dan bukti izin yang melewati masa simpan: sekali saat mulai, lalu tiap 6 jam.
    immersion_backend::jobs::presensi::jalankan_berkala(
        status.db.clone(),
        status.penyimpanan.clone(),
        konfig.presensi_masa_simpan_hari,
        std::time::Duration::from_secs(6 * 3600),
    );
    // Pekerja notifikasi: memecah penerima dan mengirim email/WhatsApp, tiap 30 detik. Aman dijalankan di beberapa
    // instance sekaligus (FOR UPDATE SKIP LOCKED).
    immersion_backend::jobs::notifikasi::jalankan_berkala(
        immersion_backend::jobs::notifikasi::Pekerja::baru(
            status.db.clone(),
            status.email.clone(),
            status.whatsapp.clone(),
            konfig
                .frontend_origin
                .to_str()
                .unwrap_or_default()
                .to_string(),
        ),
        std::time::Duration::from_secs(30),
    );
    // Pembangkit pengingat dan eskalasi (logbook Senin 12.00 WIB, tenggat pemeriksa, peringatan dini, kasus tanpa
    // respons), tiap 5 menit. Idempoten: kunci dedup mencegah pesan atau kasus ganda walau banyak instance.
    immersion_backend::jobs::pengingat::jalankan_berkala(
        status.db.clone(),
        std::time::Duration::from_secs(300),
    );
    let router = bangun_router(status);
    let listener = TcpListener::bind(konfig.alamat_bind).await?;
    tracing::info!(alamat = %konfig.alamat_bind, "server berjalan");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
