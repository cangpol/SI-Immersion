use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use immersion_backend::{
    app::{bangun_router, Status},
    config::Konfigurasi,
    modules::kesehatan,
};
use sqlx::postgres::PgPoolOptions;
use tokio::{net::TcpListener, signal};
use tracing_subscriber::{fmt, EnvFilter};

const BANTUAN: &str = "Pemakaian: immersion-backend [--migrasi | --cek-sehat | --uji-email <alamat>]\n  \
tanpa argumen  menjalankan server (peran proses diatur PROSES=api|pekerja|semua)\n  \
--migrasi      menerapkan migrasi basis data dengan MIGRATOR_DATABASE_URL (role immersion_migrator), lalu keluar\n  \
--cek-sehat    memanggil /api/health di proses lokal; keluar 0 bila sehat, 1 bila tidak (untuk healthcheck container)\n  \
--uji-email    mengirim satu email uji lewat SMTP dengan konfigurasi aplikasi, lalu keluar (tanpa basis data)";

/// Healthcheck untuk container tanpa shell atau curl: satu permintaan HTTP ke proses lokal.
fn cek_sehat() -> i32 {
    let alamat = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let port = alamat.rsplit(':').next().unwrap_or("8080");
    let Ok(tujuan) = format!("127.0.0.1:{port}").parse::<SocketAddr>() else {
        eprintln!("BIND_ADDR=\"{alamat}\" tidak valid; port tidak terbaca.");
        return 1;
    };
    let Ok(mut s) = TcpStream::connect_timeout(&tujuan, Duration::from_secs(2)) else {
        return 1;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    if s.write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return 1;
    }
    let mut jawaban = String::new();
    let _ = s.read_to_string(&mut jawaban);
    i32::from(!jawaban.starts_with("HTTP/1.1 200"))
}

/// Menerapkan migrasi. Hanya subperintah ini yang memegang kata sandi role pemilik skema; proses API dan pekerja
/// berjalan dengan role aplikasi yang tidak punya hak mengubah skema.
async fn migrasi() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let Ok(url) = std::env::var("MIGRATOR_DATABASE_URL") else {
        eprintln!("MIGRATOR_DATABASE_URL belum diisi. Isi dengan alamat basis data role immersion_migrator.");
        std::process::exit(1);
    };
    let db = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(30))
        .connect(&url)
        .await
        .map_err(|e| format!("Tidak dapat terhubung ke basis data sebagai role migrator: {e}"))?;
    let m = sqlx::migrate!("./migrations");
    m.run(&db)
        .await
        .map_err(|e| format!("Migrasi gagal: {e}. Perbaiki penyebabnya lalu jalankan ulang; migrasi yang sudah berhasil tidak diulang."))?;
    println!("Migrasi selesai ({} migrasi dikenal).", m.migrations.len());
    Ok(())
}

/// Uji kirim untuk Biro IT, tanpa endpoint publik. Keluar 0 bila server SMTP menerima pesan, 1 bila gagal.
async fn uji_email(ke: &str) -> i32 {
    let _ = dotenvy::dotenv();
    let konfig = match Konfigurasi::dari_lingkungan() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if let Some(c) = &konfig.smtp {
        println!(
            "Mengirim email uji lewat {}:{} (TLS: {:?}), pengirim {} ...",
            c.host, c.port, c.tls, c.dari
        );
    }
    match immersion_backend::auth::email::uji_kirim(konfig.smtp.as_ref(), ke).await {
        Ok(()) => {
            println!("BERHASIL: server SMTP menerima pesan. Periksa kotak masuk (juga folder spam) tujuan.");
            0
        }
        Err(e) => {
            eprintln!("GAGAL: {e}");
            1
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut argumen = std::env::args().skip(1);
    match argumen.next().as_deref() {
        None => {}
        Some("--cek-sehat") => std::process::exit(cek_sehat()),
        Some("--migrasi") => return migrasi().await,
        Some("--uji-email") => match (argumen.next(), argumen.next()) {
            (Some(ke), None) => std::process::exit(uji_email(&ke).await),
            _ => {
                eprintln!("{BANTUAN}");
                std::process::exit(2);
            }
        },
        Some(_) => {
            eprintln!("{BANTUAN}");
            std::process::exit(2);
        }
    }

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
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&konfig.database_url)?;

    let status = Status::baru(db.clone(), konfig.clone());

    if konfig.proses.jalankan_pekerjaan() {
        // Pekerjaan terjadwal (kedaluwarsa PKS dan revisi pendaftaran) berjalan sekali saat mulai, lalu tiap jam.
        immersion_backend::jobs::jalankan_berkala(db.clone(), Duration::from_secs(3600));

        // Impor SIAKAD harian, hanya bila folder CSV dikonfigurasi. Memakai role immersion_sinkron, bukan role aplikasi.
        if let (Some(folder), Some(db_sinkron)) =
            (konfig.siakad_csv_dir.clone(), status.db_sinkron.clone())
        {
            immersion_backend::jobs::siakad::jalankan_berkala(
                db_sinkron,
                immersion_backend::jobs::siakad::SumberCsv { folder },
                Duration::from_secs(24 * 3600),
            );
        }

        // Impor status pembayaran dari sistem keuangan harian, hanya bila folder CSV dikonfigurasi. Memakai role
        // aplikasi: yang ditulis hanyalah pelunasan tagihan, lewat fungsi yang sama dengan konfirmasi Biro Keuangan.
        if let Some(folder) = konfig.keuangan_csv_dir.clone() {
            immersion_backend::jobs::keuangan::jalankan_berkala(
                db.clone(),
                immersion_backend::jobs::keuangan::SumberCsv { folder },
                Duration::from_secs(24 * 3600),
            );
        }

        // Penghapusan foto presensi dan bukti izin yang melewati masa simpan: sekali saat mulai, lalu tiap 6 jam.
        immersion_backend::jobs::presensi::jalankan_berkala(
            status.db.clone(),
            status.penyimpanan.clone(),
            konfig.presensi_masa_simpan_hari,
            Duration::from_secs(6 * 3600),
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
            Duration::from_secs(30),
        );
        // Pembangkit pengingat dan eskalasi (logbook Senin 12.00 WIB, tenggat pemeriksa, peringatan dini, kasus tanpa
        // respons), tiap 5 menit. Idempoten: kunci dedup mencegah pesan atau kasus ganda walau banyak instance.
        immersion_backend::jobs::pengingat::jalankan_berkala(
            status.db.clone(),
            Duration::from_secs(300),
        );
    }

    // Proses pekerja hanya membuka /api/health dan /api/ready (untuk healthcheck); seluruh API ada di proses `api`.
    let router = if konfig.proses.jalankan_api() {
        bangun_router(status)
    } else {
        axum::Router::new()
            .merge(kesehatan::rute())
            .with_state(status)
    };
    let listener = TcpListener::bind(konfig.alamat_bind).await?;
    tracing::info!(alamat = %konfig.alamat_bind, proses = ?konfig.proses, "server berjalan");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(tunggu_berhenti())
    .await?;
    Ok(())
}

/// Menunggu perintah berhenti: Ctrl+C (SIGINT) atau, di container, SIGTERM dari `docker stop`.
async fn tunggu_berhenti() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = signal::ctrl_c().await;
}
