//! Jejak audit. Setiap aksi yang mengubah data dicatat ke `jejak_audit` DI DALAM transaksi yang sama
//! dengan perubahannya: bila perubahan dibatalkan, catatannya ikut batal; bila berhasil, keduanya tersimpan.
//! Aplikasi tidak punya hak UPDATE/DELETE pada tabel ini (lihat migrasi hak akses).

use axum::{
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::Response,
};
use serde_json::Value;
use sqlx::{types::Uuid, PgConnection, PgPool};

use crate::konteks::KonteksPermintaan;

pub struct Entri<'a> {
    /// Nama aksi, mis. `ajukan`, `ubah_nama`.
    pub aksi: &'a str,
    /// Nama tabel/entitas, mis. `berkas_immersion`.
    pub entitas: &'a str,
    pub entitas_id: Option<Uuid>,
    /// Peran yang dipakai pelaku untuk aksi ini (seseorang bisa memegang banyak peran).
    pub peran: Option<crate::auth::Peran>,
    pub nilai_lama: Option<Value>,
    pub nilai_baru: Option<Value>,
    pub alasan: Option<&'a str>,
}

/// Mencatat satu baris audit. Waktu diambil dari server database (`now()`), bukan dari klien.
/// Panggil dengan `&mut *tx` dari transaksi yang sama dengan perubahan data.
pub async fn catat(
    koneksi: &mut PgConnection,
    konteks: &KonteksPermintaan,
    entri: Entri<'_>,
) -> Result<(), sqlx::Error> {
    let pelaku_id = konteks.pelaku.as_ref().map(|p| p.pengguna_id);
    let peran = entri.peran.map(|p| p.sebagai_str());
    let ip = konteks.ip.map(|ip| ip.to_string());
    sqlx::query!(
        "INSERT INTO jejak_audit
             (pelaku_id, peran, aksi, entitas, entitas_id, nilai_lama, nilai_baru, alasan, ip, id_permintaan)
         VALUES ($1, $2::text::peran, $3, $4, $5, $6, $7, $8, $9::text::inet, $10)",
        pelaku_id,
        peran,
        entri.aksi,
        entri.entitas,
        entri.entitas_id,
        entri.nilai_lama,
        entri.nilai_baru,
        entri.alasan,
        ip,
        konteks.id_permintaan,
    )
    .execute(koneksi)
    .await?;
    Ok(())
}

/// Ada tidaknya catatan audit untuk satu permintaan.
pub async fn ada_catatan(db: &PgPool, id_permintaan: &str) -> Result<bool, sqlx::Error> {
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM jejak_audit WHERE id_permintaan = $1) AS "ada!""#,
        id_permintaan
    )
    .fetch_one(db)
    .await?;
    Ok(ada)
}

/// Jaring pengaman: request yang mengubah data (POST/PUT/PATCH/DELETE) dan berhasil, tetapi tidak
/// meninggalkan catatan di `jejak_audit`, dilaporkan sebagai galat di log supaya cepat diperbaiki.
/// Ini tidak menggantikan `catat`: nilai lama dan baru hanya diketahui handler.
pub async fn jaga_audit_mutasi(State(db): State<PgPool>, req: Request, next: Next) -> Response {
    let mutasi = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let konteks = req.extensions().get::<KonteksPermintaan>().cloned();
    let metode = req.method().clone();
    let path = req.uri().path().to_string();

    let respons = next.run(req).await;

    if mutasi && respons.status().is_success() {
        if let Some(k) = konteks {
            match ada_catatan(&db, &k.id_permintaan).await {
                Ok(true) => {}
                Ok(false) => tracing::error!(
                    id_permintaan = %k.id_permintaan, %metode, %path,
                    "permintaan mengubah data berhasil tanpa catatan jejak_audit: panggil audit::catat di handler"
                ),
                Err(e) => tracing::warn!(error = %e, "gagal memeriksa catatan audit"),
            }
        }
    }
    respons
}
