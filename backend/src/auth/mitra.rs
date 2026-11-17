//! Login akun mitra: email + kata sandi (Argon2id) lalu OTP email. Lima kegagalan berturut-turut
//! (kata sandi atau OTP) mengunci akun 15 menit.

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
    login::{agen_pengguna, catat_peristiwa_akun, mulai_sesi, respons_login},
    sesi::sama_waktu_tetap,
};
use crate::{
    app::Status,
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

const MAKS_PERCOBAAN_OTP: i32 = 5;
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

/// Mencatat satu kegagalan. Pada kegagalan ke-5: hitungan di-reset dan akun dikunci 15 menit.
/// Mengembalikan true bila akun baru saja terkunci.
async fn catat_kegagalan(tx: &mut PgConnection, pengguna_id: Uuid) -> Result<bool, sqlx::Error> {
    let terkunci = sqlx::query_scalar!(
        r#"UPDATE pengguna
           SET gagal_login = CASE WHEN gagal_login + 1 >= 5 THEN 0 ELSE gagal_login + 1 END,
               terkunci_sampai = CASE WHEN gagal_login + 1 >= 5 THEN now() + interval '15 minutes'
                                      ELSE terkunci_sampai END
           WHERE id = $1
           RETURNING (gagal_login = 0) AS "terkunci!""#,
        pengguna_id
    )
    .fetch_one(tx)
    .await?;
    Ok(terkunci)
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
    (status = 403, body = crate::error::BodyGalat, description = "Akun terkunci"),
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

    let akun = sqlx::query!(
        r#"SELECT id, email, kata_sandi_hash AS "kata_sandi_hash!",
                  CASE WHEN terkunci_sampai > now()
                       THEN CEIL(EXTRACT(EPOCH FROM (terkunci_sampai - now())) / 60)::bigint END AS menit_kunci
           FROM pengguna
           WHERE lower(email) = lower($1) AND tipe = 'mitra' AND aktif AND kata_sandi_hash IS NOT NULL"#,
        b.email.trim()
    )
    .fetch_optional(&status.db)
    .await?;

    if let Some(menit) = akun.as_ref().and_then(|a| a.menit_kunci) {
        return Err(GalatApi::AkunTerkunci { menit });
    }

    let hash = akun
        .as_ref()
        .map(|a| a.kata_sandi_hash.clone())
        .unwrap_or_else(|| hash_tiruan().to_string());
    let benar = kata_sandi_cocok(hash, b.kata_sandi).await && akun.is_some();

    let Some(akun) = akun.filter(|_| benar) else {
        return Err(kegagalan_kata_sandi(&status, &konteks, &b.email).await?);
    };

    // Kata sandi benar: terbitkan OTP baru; OTP lama yang belum dipakai dibatalkan.
    let tantangan_id = Uuid::new_v4();
    let kode = format!("{:06}", rand::rng().random_range(0..1_000_000u32));

    let mut tx = status.db.begin().await?;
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
/// Pesan sama untuk email tak dikenal dan kata sandi salah.
async fn kegagalan_kata_sandi(
    status: &Status,
    konteks: &KonteksPermintaan,
    email: &str,
) -> Result<GalatApi, GalatApi> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM pengguna WHERE lower(email) = lower($1) AND tipe = 'mitra' AND aktif",
        email.trim()
    )
    .fetch_optional(&status.db)
    .await?;
    let Some(id) = id else {
        return Ok(GalatApi::KredensialSalah);
    };

    let mut tx = status.db.begin().await?;
    let terkunci = catat_kegagalan(&mut tx, id).await?;
    catat_peristiwa_akun(
        &mut tx,
        konteks,
        "masuk_gagal",
        id,
        json!({ "metode": "kata_sandi" }),
    )
    .await?;
    if terkunci {
        catat_peristiwa_akun(
            &mut tx,
            konteks,
            "akun_terkunci",
            id,
            json!({ "menit": 15 }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(if terkunci {
        GalatApi::AkunTerkunci { menit: 15 }
    } else {
        GalatApi::KredensialSalah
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
    (status = 403, body = crate::error::BodyGalat, description = "Akun terkunci"),
))]
pub async fn verifikasi_otp(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    headers: HeaderMap,
    JsonAman(b): JsonAman<VerifikasiOtp>,
) -> Result<Response, GalatApi> {
    let otp = sqlx::query!(
        r#"SELECT o.id, o.pengguna_id, o.kode_hash, o.percobaan,
                  (o.terpakai_pada IS NULL AND o.kedaluwarsa_pada > now()) AS "masih_berlaku!",
                  CASE WHEN p.terkunci_sampai > now()
                       THEN CEIL(EXTRACT(EPOCH FROM (p.terkunci_sampai - now())) / 60)::bigint END AS menit_kunci
           FROM otp_login o
           JOIN pengguna p ON p.id = o.pengguna_id
           WHERE o.id = $1 AND p.aktif AND p.tipe = 'mitra'"#,
        b.tantangan_id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or(GalatApi::OtpSalah)?;

    if let Some(menit) = otp.menit_kunci {
        return Err(GalatApi::AkunTerkunci { menit });
    }
    // Kunci akun diperiksa lebih dulu: OTP yang sudah hangus tidak boleh menutupi status terkunci.
    if !otp.masih_berlaku {
        return Err(GalatApi::OtpSalah);
    }

    let cocok = sama_waktu_tetap(&hash_otp(otp.id, b.kode.trim()), &otp.kode_hash);
    let mut tx = status.db.begin().await?;

    if !cocok {
        // OTP dibatalkan setelah 5 tebakan salah; setiap tebakan juga dihitung untuk penguncian akun.
        sqlx::query!(
            "UPDATE otp_login
             SET percobaan = percobaan + 1,
                 terpakai_pada = CASE WHEN percobaan + 1 >= $2 THEN now() END
             WHERE id = $1",
            otp.id,
            MAKS_PERCOBAAN_OTP
        )
        .execute(&mut *tx)
        .await?;
        let terkunci = catat_kegagalan(&mut tx, otp.pengguna_id).await?;
        catat_peristiwa_akun(
            &mut tx,
            &konteks,
            "masuk_gagal",
            otp.pengguna_id,
            json!({ "metode": "otp" }),
        )
        .await?;
        if terkunci {
            catat_peristiwa_akun(
                &mut tx,
                &konteks,
                "akun_terkunci",
                otp.pengguna_id,
                json!({ "menit": 15 }),
            )
            .await?;
        }
        tx.commit().await?;
        return Err(if terkunci {
            GalatApi::AkunTerkunci { menit: 15 }
        } else {
            GalatApi::OtpSalah
        });
    }

    sqlx::query!(
        "UPDATE otp_login SET terpakai_pada = now() WHERE id = $1",
        otp.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE pengguna SET gagal_login = 0, terkunci_sampai = NULL WHERE id = $1",
        otp.pengguna_id
    )
    .execute(&mut *tx)
    .await?;
    let baru = mulai_sesi(
        &mut tx,
        &konteks,
        otp.pengguna_id,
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
