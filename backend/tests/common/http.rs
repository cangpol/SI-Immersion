//! Pengguna, sesi, dan permintaan terotentikasi untuk tes HTTP.

use axum::{body::Body, http::Request};
use sqlx::{types::Uuid, PgPool};

use super::{kirim, status, Respons};

pub struct Sesi {
    pub token: String,
    pub csrf: String,
}

/// (nama peran, prodi, mitra)
pub type PeranUji<'a> = (&'a str, Option<Uuid>, Option<Uuid>);

/// Pengguna dengan peran dan sesi yang dibuat langsung di basis data.
pub async fn pengguna_dengan_sesi(
    pool: &PgPool,
    email: &str,
    tipe: &str,
    peran: &[PeranUji<'_>],
) -> (Uuid, Sesi) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ($1::tipe_akun, $2, $2) RETURNING id",
    )
    .bind(tipe)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();
    for (nama, prodi, mitra) in peran {
        sqlx::query("INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, mitra_id) VALUES ($1, $2::peran, $3, $4)")
            .bind(id)
            .bind(nama)
            .bind(prodi)
            .bind(mitra)
            .execute(pool)
            .await
            .unwrap();
    }
    let sesi = Sesi {
        token: format!("t{}", Uuid::new_v4().simple()),
        csrf: format!("c{}", Uuid::new_v4().simple()),
    };
    sqlx::query("INSERT INTO sesi (pengguna_id, token_hash, csrf_hash) VALUES ($1, sha256($2::text::bytea), sha256($3::text::bytea))")
        .bind(id)
        .bind(&sesi.token)
        .bind(&sesi.csrf)
        .execute(pool)
        .await
        .unwrap();
    (id, sesi)
}

/// Permintaan dengan cookie sesi dan (untuk metode pengubah) header CSRF.
pub fn minta(
    metode: &str,
    path: &str,
    sesi: Option<&Sesi>,
    body: Option<serde_json::Value>,
) -> Request<Body> {
    let mut b = Request::builder().method(metode).uri(path);
    if let Some(s) = sesi {
        b = b.header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf));
        if metode != "GET" {
            b = b.header("x-csrf-token", s.csrf.as_str());
        }
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap()
}

/// Kirim satu permintaan terotentikasi ke router baru.
pub async fn panggil(
    pool: &PgPool,
    metode: &str,
    path: &str,
    sesi: &Sesi,
    body: Option<serde_json::Value>,
) -> Respons {
    kirim(
        &immersion_backend::app::bangun_router(status(pool, &[])),
        minta(metode, path, Some(sesi), body),
    )
    .await
}
