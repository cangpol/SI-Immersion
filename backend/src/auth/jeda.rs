//! Jeda bertahap login mitra per akun (email) + IP, pengganti kunci akun untuk semua IP.
//!
//! Percobaan dihitung SEBELUM kata sandi atau OTP diperiksa ("memesan tempat"): satu pernyataan SQL menaikkan hitungan
//! dan memasang jeda, sehingga tebakan yang dikirim serentak tidak bisa lolos sebelum terhitung. Percobaan yang ternyata
//! benar dikembalikan (`kembalikan`) atau menghapus hitungannya (`hapus`, setelah login lengkap).
//!
//! Kesalahan ke-1 sampai ke-4 tidak ditahan; ke-5 ditahan 1 menit, ke-6 5 menit, ke-7 dan seterusnya 15 menit.
//! Hitungan mulai lagi setelah 24 jam tanpa percobaan. Waktu seluruhnya dari server database.

use std::net::{IpAddr, Ipv4Addr};

use sha2::{Digest, Sha256};
use sqlx::PgExecutor;

use crate::{error::GalatApi, jaringan::kelompok_ip};

/// Email dan IP yang sedang mencoba masuk. Email hanya disimpan sebagai hash.
#[derive(Debug, Clone, Copy)]
pub struct Kunci {
    pub email_hash: [u8; 32],
    pub ip: IpAddr,
}

pub fn hash_email(email: &str) -> [u8; 32] {
    Sha256::digest(email.trim().to_lowercase().as_bytes()).into()
}

impl Kunci {
    pub fn baru(email: &str, ip: Option<IpAddr>) -> Self {
        Self {
            email_hash: hash_email(email),
            // Tanpa info koneksi (hanya di tes) semua permintaan dianggap dari satu alamat.
            ip: kelompok_ip(ip.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))),
        }
    }
}

/// Satu percobaan yang sudah dihitung.
#[derive(Debug, Clone, Copy)]
pub struct Percobaan {
    /// Lama jeda yang berlaku bila percobaan ini ternyata salah.
    pub jeda_detik: Option<u64>,
}

fn detik(nilai: Option<i64>) -> Option<u64> {
    nilai.and_then(|d| u64::try_from(d).ok()).filter(|d| *d > 0)
}

/// 429 bila percobaan dari kunci ini sedang ditahan.
pub async fn periksa<'e, E: PgExecutor<'e>>(db: E, k: Kunci) -> Result<(), GalatApi> {
    let sisa = sqlx::query_scalar!(
        r#"SELECT CEIL(EXTRACT(EPOCH FROM (ditahan_sampai - now())))::bigint AS detik
           FROM percobaan_masuk
           WHERE email_hash = $1 AND ip = $2::text::inet AND ditahan_sampai > now()"#,
        &k.email_hash[..],
        k.ip.to_string()
    )
    .fetch_optional(db)
    .await?
    .flatten();
    match detik(sisa) {
        Some(detik) => Err(GalatApi::PercobaanDitahan { detik }),
        None => Ok(()),
    }
}

/// Menghitung satu percobaan secara atomik. 429 bila sedang ditahan (percobaan itu tidak dihitung dan tidak diperiksa).
pub async fn pesan_tempat(db: &sqlx::PgPool, k: Kunci) -> Result<Percobaan, GalatApi> {
    let hasil = sqlx::query!(
        r#"INSERT INTO percobaan_masuk AS c (email_hash, ip, gagal)
           VALUES ($1, $2::text::inet, 1)
           ON CONFLICT (email_hash, ip) DO UPDATE SET
               gagal = CASE WHEN c.terakhir_pada <= now() - interval '24 hours' THEN 1 ELSE c.gagal + 1 END,
               ditahan_sampai = now() + CASE
                   WHEN c.terakhir_pada <= now() - interval '24 hours' THEN NULL
                   WHEN c.gagal + 1 >= 7 THEN interval '15 minutes'
                   WHEN c.gagal + 1 = 6 THEN interval '5 minutes'
                   WHEN c.gagal + 1 = 5 THEN interval '1 minute'
               END,
               terakhir_pada = now()
           WHERE c.ditahan_sampai IS NULL OR c.ditahan_sampai <= now()
           RETURNING CEIL(EXTRACT(EPOCH FROM (ditahan_sampai - now())))::bigint AS detik"#,
        &k.email_hash[..],
        k.ip.to_string()
    )
    .fetch_optional(db)
    .await?;
    match hasil {
        Some(r) => Ok(Percobaan {
            jeda_detik: detik(r.detik),
        }),
        None => {
            periksa(db, k).await?;
            // Jeda habis tepat di antara dua pernyataan: minta klien mengulang sebentar lagi.
            Err(GalatApi::PercobaanDitahan { detik: 1 })
        }
    }
}

/// Percobaan yang baru dipesan ternyata benar tetapi login belum selesai (kata sandi benar, OTP belum): batalkan
/// hitungannya. Jeda aktif tidak mungkin ada sebelum pemesanan, jadi jeda dilepas.
pub async fn kembalikan<'e, E: PgExecutor<'e>>(db: E, k: Kunci) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE percobaan_masuk SET gagal = GREATEST(gagal - 1, 0), ditahan_sampai = NULL
         WHERE email_hash = $1 AND ip = $2::text::inet",
        &k.email_hash[..],
        k.ip.to_string()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Login lengkap: hitungan untuk kunci ini dimulai lagi dari nol.
pub async fn hapus<'e, E: PgExecutor<'e>>(db: E, k: Kunci) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM percobaan_masuk WHERE email_hash = $1 AND ip = $2::text::inet",
        &k.email_hash[..],
        k.ip.to_string()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Melepas semua jeda sebuah email (mis. akun diaktifkan kembali dengan kata sandi baru).
pub async fn hapus_email<'e, E: PgExecutor<'e>>(db: E, email: &str) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM percobaan_masuk WHERE email_hash = $1",
        &hash_email(email)[..]
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Membuang baris yang 24 jam tidak dipakai.
pub async fn bersihkan<'e, E: PgExecutor<'e>>(db: E) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM percobaan_masuk WHERE terakhir_pada <= now() - interval '24 hours'")
        .execute(db)
        .await?;
    Ok(())
}
