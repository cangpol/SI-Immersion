use std::env;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum GalatKonfigurasi {
    #[error("variabel lingkungan {0} belum diisi; salin backend/.env.example menjadi backend/.env lalu isi nilainya")]
    Kosong(&'static str),
}

#[derive(Debug, Clone)]
pub struct Konfigurasi {
    pub database_url: String,
    pub alamat_bind: String,
    pub cors_origin: Option<String>,
}

impl Konfigurasi {
    pub fn dari_lingkungan() -> Result<Self, GalatKonfigurasi> {
        let database_url =
            env::var("DATABASE_URL").map_err(|_| GalatKonfigurasi::Kosong("DATABASE_URL"))?;
        Ok(Self {
            database_url,
            alamat_bind: env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            cors_origin: env::var("CORS_ORIGIN").ok().filter(|v| !v.is_empty()),
        })
    }
}
