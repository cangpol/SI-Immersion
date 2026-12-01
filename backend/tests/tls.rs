//! Binari backend memuat DUA penyedia kriptografi rustls: `ring` (SMTP, SSO, database) dan `aws-lc-rs` (dibawa
//! `object_store` 0.14). Kode yang memanggil `rustls::ClientConfig::builder()` tanpa memilih penyedia akan panik saat
//! berjalan, dan tes lain tidak membuat koneksi TLS. Tes ini membangun klien TLS yang dipakai production.
//! Tidak menghubungi layanan luar.

use immersion_backend::{
    auth::email::EmailSmtp,
    config::{ConfigS3, ConfigSmtp, ModeTlsSmtp},
    integrations::penyimpanan::Penyimpanan,
};

#[tokio::test]
async fn klien_smtp_dibangun_tanpa_panik() {
    // 465 = TLS langsung, 587 = STARTTLS: keduanya menyiapkan konfigurasi TLS saat dibangun.
    for port in [465, 587] {
        let c = ConfigSmtp {
            host: "smtp.uji.invalid".into(),
            port,
            tls: ModeTlsSmtp::Wajib,
            pengguna: "pengguna-uji".into(),
            kata_sandi: "kata-sandi-uji".into(),
            dari: "Portal Uji <portal@uji.invalid>".into(),
        };
        assert!(EmailSmtp::baru(&c).is_ok(), "port {port}");
    }
}

#[tokio::test]
async fn klien_https_sso_dibangun_tanpa_panik() {
    let klien = openidconnect::reqwest::Client::builder()
        .build()
        .expect("klien HTTP OIDC");
    // Port tertutup: gagal tersambung, bukan panik.
    assert!(klien.get("https://127.0.0.1:1/").send().await.is_err());
}

#[tokio::test]
async fn klien_s3_https_dibangun_dan_gagal_dengan_galat_biasa() {
    let c = ConfigS3 {
        endpoint: "https://127.0.0.1:1".into(),
        endpoint_publik: None,
        bucket: "uji".into(),
        region: "us-east-1".into(),
        access_key: "kunci-uji".into(),
        secret_key: "rahasia-uji".into(),
    };
    let s3 = Penyimpanan::dari_config(&c).expect("klien S3");
    // Tanda tangan unduhan dihitung lokal, tanpa jaringan.
    let url = s3.url_unduh("berkas/x", 300).await.expect("tautan unduh");
    assert!(
        url.starts_with("https://127.0.0.1:1/uji/berkas/x?"),
        "{url}"
    );
    assert!(s3.ambil("berkas/x").await.is_err());
}
