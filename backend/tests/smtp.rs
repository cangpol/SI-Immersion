//! SMTP (Prompt A2) terhadap server SMTP tiruan di dalam tes: TLS wajib benar-benar wajib, mode tanpa TLS hanya untuk
//! development, header pesan, perintah uji kirim, dan status email pada /api/health. Tanpa layanan luar.

mod common;

use std::sync::{Arc, Mutex};

use common::{get, kirim, konfig, tangkap_log};
use immersion_backend::{
    app::{bangun_router, Status},
    auth::email::uji_kirim,
    config::{ConfigSmtp, ModeTlsSmtp},
};
use sqlx::postgres::PgPoolOptions;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

const SANDI: &str = "rahasia-smtp-uji";

/// Server SMTP minimal TANPA STARTTLS. Semua baris dari klien dicatat.
async fn smtp_tiruan() -> (u16, Arc<Mutex<Vec<String>>>) {
    let pendengar = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = pendengar.local_addr().unwrap().port();
    let catatan = Arc::new(Mutex::new(Vec::new()));
    let salinan = catatan.clone();
    tokio::spawn(async move {
        while let Ok((aliran, _)) = pendengar.accept().await {
            let catatan = salinan.clone();
            tokio::spawn(async move {
                let (baca, mut tulis) = aliran.into_split();
                let mut baris = BufReader::new(baca).lines();
                let mut isi_data = false;
                tulis.write_all(b"220 uji ESMTP\r\n").await.ok()?;
                while let Ok(Some(b)) = baris.next_line().await {
                    catatan.lock().unwrap().push(b.clone());
                    let jawab: &[u8] = if isi_data {
                        if b != "." {
                            continue;
                        }
                        isi_data = false;
                        b"250 diterima\r\n"
                    } else if b.starts_with("EHLO") {
                        b"250-uji\r\n250 AUTH PLAIN LOGIN\r\n"
                    } else if b.starts_with("AUTH") {
                        b"235 ok\r\n"
                    } else if b.starts_with("DATA") {
                        isi_data = true;
                        b"354 lanjut\r\n"
                    } else if b.starts_with("QUIT") {
                        b"221 sampai jumpa\r\n"
                    } else {
                        b"250 ok\r\n"
                    };
                    tulis.write_all(jawab).await.ok()?;
                }
                Some(())
            });
        }
    });
    (port, catatan)
}

fn smtp(port: u16, tls: ModeTlsSmtp) -> ConfigSmtp {
    ConfigSmtp {
        host: "127.0.0.1".into(),
        port,
        tls,
        pengguna: "pengguna-uji".into(),
        kata_sandi: SANDI.into(),
        dari: "Portal Uji <portal@kampus.uji.test>".into(),
    }
}

#[tokio::test]
async fn tls_wajib_menolak_server_tanpa_starttls_sebelum_mengirim_kredensial() {
    let (port, catatan) = smtp_tiruan().await;
    let galat = uji_kirim(Some(&smtp(port, ModeTlsSmtp::Wajib)), "tujuan@uji.test")
        .await
        .unwrap_err();
    assert!(!galat.contains(SANDI), "{galat}");
    let dikirim = catatan.lock().unwrap().join("\n");
    for terlarang in ["AUTH", "MAIL FROM", "DATA"] {
        assert!(!dikirim.contains(terlarang), "{dikirim}");
    }
}

#[tokio::test]
async fn uji_kirim_mengirim_pesan_dengan_date_dan_message_id_berdomain_pengirim() {
    let (port, catatan) = smtp_tiruan().await;
    uji_kirim(Some(&smtp(port, ModeTlsSmtp::Tanpa)), "tujuan@uji.test")
        .await
        .unwrap();
    uji_kirim(Some(&smtp(port, ModeTlsSmtp::Tanpa)), "tujuan@uji.test")
        .await
        .unwrap();
    let baris = catatan.lock().unwrap().clone();
    let awalan = |a: &str| {
        baris
            .iter()
            .filter(|b| b.starts_with(a))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(awalan("Date: ").len(), 2, "{baris:?}");
    let id = awalan("Message-ID: ");
    assert_eq!(id.len(), 2, "{baris:?}");
    assert!(
        id.iter()
            .all(|i| i.starts_with("Message-ID: <") && i.ends_with("@kampus.uji.test>")),
        "{id:?}"
    );
    assert_ne!(id[0], id[1], "tiap pesan punya Message-ID sendiri");
    assert!(awalan("From: ")[0].contains("portal@kampus.uji.test"));
}

#[tokio::test]
async fn uji_kirim_tanpa_konfigurasi_atau_server_mati_melaporkan_galat_jelas() {
    let galat = uji_kirim(None, "tujuan@uji.test").await.unwrap_err();
    assert!(galat.contains("SMTP_HOST"), "{galat}");
    let galat = uji_kirim(Some(&smtp(1, ModeTlsSmtp::Tanpa)), "tujuan@uji.test")
        .await
        .unwrap_err();
    assert!(galat.contains("SMTP") && !galat.contains(SANDI), "{galat}");
}

async fn health(ubah: &[(&str, &str)]) -> serde_json::Value {
    let db = PgPoolOptions::new()
        .connect_lazy("postgres://x:x@127.0.0.1:1/x")
        .unwrap();
    let r = kirim(
        &bangun_router(Status::baru(db, konfig(ubah))),
        get("/api/health"),
    )
    .await;
    // Tetap 200: Caddy dan healthcheck container bergantung padanya, juga tanpa email.
    assert_eq!(r.status, 200);
    r.json()
}

const SMTP_LENGKAP: [(&str, &str); 4] = [
    ("SMTP_HOST", "smtp.uji.invalid"),
    ("SMTP_USER", "u"),
    ("SMTP_PASSWORD", "p"),
    ("SMTP_DARI", "Portal <portal@uji.invalid>"),
];

#[tokio::test]
async fn health_melaporkan_apakah_smtp_terpasang() {
    // Development tanpa SMTP mencatat email ke log: itu bukan SMTP terpasang.
    let tanpa = health(&[]).await;
    assert_eq!(tanpa["status"], "sehat");
    assert_eq!(tanpa["email"], "tidak_dikonfigurasi");
    assert_eq!(health(&SMTP_LENGKAP).await["email"], "siap");
    // Lengkap tetapi tidak bisa dipakai (alamat pengirim rusak).
    let mut rusak = SMTP_LENGKAP;
    rusak[3] = ("SMTP_DARI", "bukan alamat");
    assert_eq!(health(&rusak).await["email"], "tidak_dikonfigurasi");
}

#[tokio::test]
async fn production_tanpa_smtp_tetap_jalan_dan_memperingatkan_keras() {
    let produksi = [
        ("APP_ENV", "production"),
        ("OIDC_ISSUER", "https://sso.uji.invalid"),
        ("OIDC_CLIENT_ID", "portal"),
        ("OIDC_CLIENT_SECRET", "x"),
        (
            "OIDC_REDIRECT_URL",
            "https://portal.uji.invalid/api/auth/oidc/callback",
        ),
        ("S3_ENDPOINT", "http://127.0.0.1:9000"),
        ("S3_BUCKET", "uji"),
        ("S3_ACCESS_KEY", "k"),
        ("S3_SECRET_KEY", "r"),
    ];
    let (log, _jaga) = tangkap_log();
    assert_eq!(health(&produksi).await["email"], "tidak_dikonfigurasi");
    let teks = log.teks();
    assert!(
        teks.contains("ERROR") && teks.contains("SMTP belum dikonfigurasi"),
        "{teks}"
    );
}
