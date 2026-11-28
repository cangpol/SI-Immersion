//! Login akun mitra: email + kata sandi (Argon2id) lalu OTP email. Percobaan gagal ditahan bertahap per akun + IP
//! (`auth::jeda`), login dibatasi per akun + IP per menit, satu OTP hanya boleh ditebak lima kali, dan satu akun
//! paling banyak menerima sepuluh OTP per jam.

use std::sync::OnceLock;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::State, http::HeaderMap, response::Response, Json};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgConnection};
use utoipa::ToSchema;

use super::{
    jeda::{self, Kunci},
    login::{agen_pengguna, catat_peristiwa_akun, mulai_sesi, respons_login},
    sesi::sama_waktu_tetap,
};
use crate::{
    app::Status,
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

const MAKS_PERCOBAAN_OTP: i32 = 5;
/// Paling banyak OTP per akun dalam satu jam. Hanya tercapai oleh pemegang kata sandi yang benar; membatasi tebakan
/// OTP (paling banyak 50 per jam, dari berapa pun IP) dan pengiriman email berulang.
const MAKS_OTP_PER_JAM: i64 = 10;
const MASA_OTP_DETIK: u32 = 10 * 60;

/// Hash kata sandi untuk disimpan di `pengguna.kata_sandi_hash` (Argon2id, parameter bawaan OWASP-sesuai crate).
pub fn hash_kata_sandi(kata_sandi: &str) -> Result<String, argon2::password_hash::Error> {
    let garam = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(kata_sandi.as_bytes(), &garam)?
        .to_string())
}

/// Hash tiruan agar email yang tidak dikenal memakan waktu verifikasi yang sama dengan kata sandi salah.
fn hash_tiruan() -> &'static str {
    static H: OnceLock<String> = OnceLock::new();
    H.get_or_init(|| hash_kata_sandi("tiruan-agar-waktu-seragam").expect("hash tiruan"))
}

async fn kata_sandi_cocok(hash: String, kata_sandi: String) -> bool {
    // Argon2 sengaja berat: jalankan di thread blocking agar tidak menahan runtime.
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash)
            .map(|h| {
                Argon2::default()
                    .verify_password(kata_sandi.as_bytes(), &h)
                    .is_ok()
            })
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

fn hash_otp(tantangan_id: Uuid, kode: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(tantangan_id.as_bytes());
    h.update(kode.as_bytes());
    h.finalize().into()
}

/// Batas login per akun + IP per menit, sebelum kata sandi atau OTP diperiksa.
fn batasi_akun(status: &Status, kunci: Kunci) -> Result<(), GalatApi> {
    status
        .batas_akun
        .periksa(&(kunci.email_hash, kunci.ip))
        .map_err(|detik| GalatApi::BatasAkun { detik })
}

/// Mencatat percobaan gagal di jejak audit, berikut jeda yang dipasangnya.
async fn catat_gagal(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna_id: Uuid,
    metode: &str,
    jeda_detik: Option<u64>,
) -> Result<(), sqlx::Error> {
    catat_peristiwa_akun(
        tx,
        konteks,
        "masuk_gagal",
        pengguna_id,
        json!({ "metode": metode }),
    )
    .await?;
    if let Some(detik) = jeda_detik {
        catat_peristiwa_akun(
            tx,
            konteks,
            "percobaan_ditahan",
            pengguna_id,
            json!({ "menit": detik.div_ceil(60) }),
        )
        .await?;
    }
    Ok(())
}

#[derive(Deserialize, ToSchema)]
pub struct MasukMitra {
    pub email: String,
    pub kata_sandi: String,
}

#[derive(Serialize, ToSchema)]
pub struct TantanganOtp {
    /// Selalu `otp`: langkah berikutnya adalah mengirim kode ke /api/auth/mitra/otp.
    pub langkah: &'static str,
    pub tantangan_id: Uuid,
    pub berlaku_detik: u32,
}

/// Langkah 1: kata sandi. Bila benar, kode OTP dikirim ke email akun.
#[utoipa::path(post, path = "/api/auth/mitra/masuk", request_body = MasukMitra, responses(
    (status = 200, body = TantanganOtp),
    (status = 401, body = crate::error::BodyGalat, description = "Email atau kata sandi salah"),
    (status = 429, body = crate::error::BodyGalat, description = "Ditahan karena percobaan gagal, terlalu sering, atau terlalu banyak OTP (lihat Retry-After)"),
    (status = 503, body = crate::error::BodyGalat, description = "Pengiriman email belum dikonfigurasi"),
))]
pub async fn masuk(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<MasukMitra>,
) -> Result<Json<TantanganOtp>, GalatApi> {
    if !status.email.tersedia() {
        return Err(GalatApi::LayananTidakTersedia);
    }
    // Kunci memakai email yang diketik, juga bila tidak terdaftar: jawabannya sama untuk keduanya.
    let kunci = Kunci::baru(&b.email, konteks.ip);
    batasi_akun(&status, kunci)?;
    let percobaan = jeda::pesan_tempat(&status.db, kunci).await?;

    let akun = sqlx::query!(
        r#"SELECT id, email, kata_sandi_hash AS "kata_sandi_hash!"
           FROM pengguna
           WHERE lower(email) = lower($1) AND tipe = 'mitra' AND aktif AND kata_sandi_hash IS NOT NULL"#,
        b.email.trim()
    )
    .fetch_optional(&status.db)
    .await?;

    let hash = akun
        .as_ref()
        .map(|a| a.kata_sandi_hash.clone())
        .unwrap_or_else(|| hash_tiruan().to_string());
    let benar = kata_sandi_cocok(hash, b.kata_sandi).await;

    let Some(akun) = akun.filter(|_| benar) else {
        return Err(kegagalan_kata_sandi(&status, &konteks, &b.email, percobaan).await?);
    };
    // Kata sandi benar belum berarti masuk: percobaan ini tidak dihitung, hitungan lama tetap sampai OTP benar.
    jeda::kembalikan(&status.db, kunci).await?;

    // Terbitkan OTP baru; OTP lama yang belum dipakai dibatalkan.
    let tantangan_id = Uuid::new_v4();
    let kode = format!("{:06}", rand::rng().random_range(0..1_000_000u32));

    let mut tx = status.db.begin().await?;
    // Baris akun dikunci supaya permintaan serentak tidak melewati batas OTP per jam.
    sqlx::query!("SELECT id FROM pengguna WHERE id = $1 FOR UPDATE", akun.id)
        .fetch_one(&mut *tx)
        .await?;
    let tunggu = sqlx::query_scalar!(
        r#"SELECT CEIL(EXTRACT(EPOCH FROM (dibuat_pada + interval '1 hour' - now())))::bigint AS "detik!"
           FROM otp_login
           WHERE pengguna_id = $1 AND dibuat_pada > now() - interval '1 hour'
           ORDER BY dibuat_pada DESC
           OFFSET $2 LIMIT 1"#,
        akun.id,
        MAKS_OTP_PER_JAM - 1
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(detik) = tunggu {
        catat_peristiwa_akun(&mut tx, &konteks, "otp_dibatasi", akun.id, json!({})).await?;
        tx.commit().await?;
        return Err(GalatApi::OtpTerlaluSering {
            detik: u64::try_from(detik).unwrap_or(0).max(1),
        });
    }
    sqlx::query!(
        "UPDATE otp_login SET terpakai_pada = now() WHERE pengguna_id = $1 AND terpakai_pada IS NULL",
        akun.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO otp_login (id, pengguna_id, kode_hash) VALUES ($1, $2, $3)",
        tantangan_id,
        akun.id,
        &hash_otp(tantangan_id, &kode)[..]
    )
    .execute(&mut *tx)
    .await?;
    catat_peristiwa_akun(
        &mut tx,
        &konteks,
        "otp_dikirim",
        akun.id,
        json!({ "tantangan_id": tantangan_id }),
    )
    .await?;

    // Kirim sebelum commit: bila pengiriman gagal, OTP ikut dibatalkan.
    if let Err(e) = status.email.kirim_otp(&akun.email, &kode).await {
        tracing::error!(error = %e, "gagal mengirim email OTP");
        return Err(GalatApi::LayananTidakTersedia);
    }
    tx.commit().await?;

    Ok(Json(TantanganOtp {
        langkah: "otp",
        tantangan_id,
        berlaku_detik: MASA_OTP_DETIK,
    }))
}

/// Mencatat kegagalan kata sandi (bila akunnya ada) dan menentukan galat yang dikembalikan.
/// Jawaban sama untuk email tak dikenal dan kata sandi salah.
async fn kegagalan_kata_sandi(
    status: &Status,
    konteks: &KonteksPermintaan,
    email: &str,
    percobaan: jeda::Percobaan,
) -> Result<GalatApi, GalatApi> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM pengguna WHERE lower(email) = lower($1) AND tipe = 'mitra' AND aktif",
        email.trim()
    )
    .fetch_optional(&status.db)
    .await?;
    let mut tx = status.db.begin().await?;
    if let Some(id) = id {
        catat_gagal(&mut tx, konteks, id, "kata_sandi", percobaan.jeda_detik).await?;
    }
    jeda::bersihkan(&mut *tx).await?;
    tx.commit().await?;
    Ok(match percobaan.jeda_detik {
        Some(detik) => GalatApi::PercobaanDitahan { detik },
        None => GalatApi::KredensialSalah,
    })
}

#[derive(Deserialize, ToSchema)]
pub struct VerifikasiOtp {
    pub tantangan_id: Uuid,
    /// 6 digit dari email
    pub kode: String,
}

/// Langkah 2: kode OTP. Bila benar, sesi dibuat.
#[utoipa::path(post, path = "/api/auth/mitra/otp", request_body = VerifikasiOtp, responses(
    (status = 200, description = "Sesi dibuat; cookie `sesi` dan `csrf` terpasang"),
    (status = 401, body = crate::error::BodyGalat, description = "Kode salah atau kedaluwarsa"),
    (status = 429, body = crate::error::BodyGalat, description = "Ditahan karena percobaan gagal atau terlalu sering (lihat Retry-After)"),
))]
pub async fn verifikasi_otp(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    headers: HeaderMap,
    JsonAman(b): JsonAman<VerifikasiOtp>,
) -> Result<Response, GalatApi> {
    let akun = sqlx::query!(
        r#"SELECT o.pengguna_id, p.email,
                  (o.terpakai_pada IS NULL AND o.kedaluwarsa_pada > now()) AS "masih_berlaku!"
           FROM otp_login o
           JOIN pengguna p ON p.id = o.pengguna_id
           WHERE o.id = $1 AND p.aktif AND p.tipe = 'mitra'"#,
        b.tantangan_id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or(GalatApi::OtpSalah)?;

    let kunci = Kunci::baru(&akun.email, konteks.ip);
    batasi_akun(&status, kunci)?;
    // Jeda diperiksa lebih dulu: OTP yang sudah hangus tidak boleh menutupi status ditahan.
    jeda::periksa(&status.db, kunci).await?;
    if !akun.masih_berlaku {
        return Err(GalatApi::OtpSalah);
    }
    let percobaan = jeda::pesan_tempat(&status.db, kunci).await?;

    // Jatah tebakan OTP diambil secara atomik, sehingga tebakan serentak (dari IP mana pun) tetap paling banyak lima.
    let jatah = sqlx::query!(
        "UPDATE otp_login SET percobaan = percobaan + 1
         WHERE id = $1 AND terpakai_pada IS NULL AND kedaluwarsa_pada > now() AND percobaan < $2
         RETURNING kode_hash, percobaan",
        b.tantangan_id,
        MAKS_PERCOBAAN_OTP as i16
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or(GalatApi::OtpSalah)?;

    let cocok = sama_waktu_tetap(&hash_otp(b.tantangan_id, b.kode.trim()), &jatah.kode_hash);
    let mut tx = status.db.begin().await?;

    if !cocok {
        if i32::from(jatah.percobaan) >= MAKS_PERCOBAAN_OTP {
            sqlx::query!(
                "UPDATE otp_login SET terpakai_pada = now() WHERE id = $1 AND terpakai_pada IS NULL",
                b.tantangan_id
            )
            .execute(&mut *tx)
            .await?;
        }
        catat_gagal(
            &mut tx,
            &konteks,
            akun.pengguna_id,
            "otp",
            percobaan.jeda_detik,
        )
        .await?;
        jeda::bersihkan(&mut *tx).await?;
        tx.commit().await?;
        return Err(match percobaan.jeda_detik {
            Some(detik) => GalatApi::PercobaanDitahan { detik },
            None => GalatApi::OtpSalah,
        });
    }

    // Satu OTP hanya bisa dipakai sekali, juga bila dikirim dua kali serentak.
    let dipakai = sqlx::query!(
        "UPDATE otp_login SET terpakai_pada = now() WHERE id = $1 AND terpakai_pada IS NULL",
        b.tantangan_id
    )
    .execute(&mut *tx)
    .await?;
    if dipakai.rows_affected() == 0 {
        return Err(GalatApi::OtpSalah);
    }
    jeda::hapus(&mut *tx, kunci).await?;
    let baru = mulai_sesi(
        &mut tx,
        &konteks,
        akun.pengguna_id,
        "mitra_otp",
        agen_pengguna(&headers),
    )
    .await?;
    tx.commit().await?;

    Ok(respons_login(
        &baru,
        status.konfig.cookie_secure,
        json!({ "ok": true }),
    ))
}
