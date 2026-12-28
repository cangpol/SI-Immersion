#![allow(dead_code)] // dipakai sebagian oleh tiap berkas tes

use std::sync::{Arc, Mutex};

use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use immersion_backend::config::Konfigurasi;
use tower::ServiceExt;
use tracing_subscriber::fmt::MakeWriter;

pub mod http;
#[allow(unused_imports)]
pub use http::{panggil, pengguna_dengan_sesi, Sesi};

/// Memasang subscriber global yang membuang keluaran. Tanpa ini, tes yang berjalan paralel dapat membuat
/// Callsite `tracing` tersimpan sebagai "tidak diminati" sebelum tes penangkap log memasang subscriber-nya,
/// sehingga log yang diperiksa tes hilang secara acak.
fn subscriber_global() {
    static SEKALI: std::sync::Once = std::sync::Once::new();
    SEKALI.call_once(|| {
        let _ = tracing::subscriber::set_global_default(
            tracing_subscriber::fmt()
                .with_writer(std::io::sink)
                .with_max_level(tracing::Level::INFO)
                .finish(),
        );
    });
}

/// Konfigurasi tes: batas laju longgar kecuali diubah lewat `ubah`.
pub fn konfig(ubah: &[(&str, &str)]) -> Konfigurasi {
    subscriber_global();
    let mut peta: Vec<(String, String)> = vec![
        ("DATABASE_URL".into(), "postgres://x:x@127.0.0.1:1/x".into()),
        ("FRONTEND_ORIGIN".into(), "http://localhost:5173".into()),
        ("RATE_LIMIT_PER_MENIT".into(), "10000".into()),
        ("AUTH_RATE_LIMIT_PER_MENIT".into(), "10000".into()),
        ("AUTH_RATE_LIMIT_AKUN_PER_MENIT".into(), "10000".into()),
        ("APP_ENV".into(), "development".into()),
        // Acak dimatikan agar hasil tes pasti; tes pemeriksaan acak memakai 100.
        ("PRESENSI_CEK_ACAK_PERSEN".into(), "0".into()),
    ];
    for (k, v) in ubah {
        peta.retain(|(n, _)| n != k);
        peta.push((k.to_string(), v.to_string()));
    }
    Konfigurasi::dari_peta(|k| peta.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()))
        .expect("konfigurasi tes valid")
}

pub struct Respons {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Respons {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| {
            panic!("body bukan JSON: {:?}", String::from_utf8_lossy(&self.body))
        })
    }
    pub fn header(&self, nama: &str) -> Option<&str> {
        self.headers.get(nama).and_then(|v| v.to_str().ok())
    }
}

pub async fn kirim(router: &Router, req: Request<Body>) -> Respons {
    let res = router.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    Respons {
        status: parts.status,
        headers: parts.headers,
        body: body.collect().await.unwrap().to_bytes().to_vec(),
    }
}

pub fn get(path: &str) -> Request<Body> {
    Request::get(path).body(Body::empty()).unwrap()
}

pub fn kirim_json(metode: &str, path: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(metode)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// Menangkap keluaran log selama tes.
#[derive(Clone, Default)]
pub struct Tangkap(Arc<Mutex<Vec<u8>>>);

impl Tangkap {
    pub fn teks(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).to_string()
    }
}

impl std::io::Write for Tangkap {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Tangkap {
    type Writer = Tangkap;
    fn make_writer(&'a self) -> Tangkap {
        self.clone()
    }
}

/// Pasang penangkap log untuk thread tes ini (runtime `sqlx::test` berjalan di satu thread).
pub fn tangkap_log() -> (Tangkap, tracing::subscriber::DefaultGuard) {
    subscriber_global();
    let t = Tangkap::default();
    let guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(t.clone())
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .finish(),
    );
    (t, guard)
}

pub fn status(pool: &sqlx::PgPool, ubah: &[(&str, &str)]) -> immersion_backend::app::Status {
    immersion_backend::app::Status::baru(pool.clone(), konfig(ubah))
}
