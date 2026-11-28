//! Login akun mitra: email + kata sandi (Argon2id) lalu OTP email. Percobaan gagal ditahan bertahap per akun + IP
//! (`auth::jeda`), login dibatasi per akun + IP per menit, satu OTP hanya boleh ditebak lima kali, dan satu akun
//! paling banyak menerima sepuluh OTP per jam untuk tiap tujuan. Aturan OTP di sini juga dipakai reset kata sandi
//! (`auth::sandi`).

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
/// Paling banyak OTP per akun dalam satu jam, per tujuan. Membatasi tebakan OTP (paling banyak 50 per jam, dari berapa
/// pun IP) dan pengiriman email berulang. Jatah login dan reset TERPISAH: siapa pun yang tahu email bisa meminta kode
/// reset, dan itu tidak boleh menghabiskan jatah login pemiliknya.
const MAKS_OTP_PER_JAM: i64 = 10;
pub(super) const MASA_OTP_DETIK: u32 = 10 * 60;

/// Keperluan sebuah OTP. OTP satu tujuan tidak pernah berlaku untuk tujuan lain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tujuan {
    Masuk,
    Reset,
}

impl Tujuan {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Masuk => "masuk",
            Self::Reset => "reset",
        }
    }
}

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

pub(super) async fn kata_sandi_cocok(hash: String, kata_sandi: String) -> bool {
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

/// Batas per akun + IP per menit, sebelum kata sandi atau OTP diperiksa.
pub(super) fn batasi_akun(status: &Status, kunci: Kunci) -> Result<(), GalatApi> {
    status
        .batas_akun
        .periksa(&(kunci.email_hash, kunci.ip))
        .map_err(|detik| GalatApi::BatasAkun { detik })
}

/// Mengunci baris akun aktif sampai transaksi selesai dan mengembalikan hash kata sandinya saat itu. Dipakai semua
/// yang menerbitkan OTP atau mengganti kata sandi, supaya bergantian. `NO KEY UPDATE`: tidak bertabrakan dengan
/// pemeriksaan kunci asing saat sesi dibuat, sehingga tidak saling menunggu dengan verifikasi OTP.
pub(super) async fn kunci_akun(
    tx: &mut PgConnection,
    pengguna_id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    let hash = sqlx::query_scalar!(
        "SELECT kata_sandi_hash FROM pengguna WHERE id = $1 AND aktif FOR NO KEY UPDATE",
        pengguna_id
    )
    .fetch_optional(tx)
    .await?;
    Ok(hash.flatten())
}

/// Menyimpan OTP baru bila jatah per jam tujuan itu belum habis; pemanggil WAJIB sudah memanggil `kunci_akun`.
/// `Ok(Err(detik))` = jatah habis, sudah dicatat di audit (pemanggil meng-commit). OTP login baru membatalkan OTP
/// login lama. Kode reset lama TIDAK dibatalkan, supaya permintaan orang lain tidak menghanguskan kode pemiliknya.
pub(super) async fn simpan_otp(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna_id: Uuid,
    tujuan: Tujuan,
    tantangan_id: Uuid,
) -> Result<Result<String, u64>, sqlx::Error> {
    let tunggu = sqlx::query_scalar!(
        r#"SELECT CEIL(EXTRACT(EPOCH FROM (dibuat_pada + interval '1 hour' - now())))::bigint AS "detik!"
           FROM otp_login
           WHERE pengguna_id = $1 AND tujuan = $2 AND dibuat_pada > now() - interval '1 hour'
           ORDER BY dibuat_pada DESC
           OFFSET $3 LIMIT 1"#,
        pengguna_id,
        tujuan.sebagai_str(),
        MAKS_OTP_PER_JAM - 1
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(detik) = tunggu {
        catat_peristiwa_akun(
            tx,
            konteks,
            "otp_dibatasi",
            pengguna_id,
            json!({ "tujuan": tujuan.sebagai_str() }),
        )
        .await?;
        return Ok(Err(u64::try_from(detik).unwrap_or(0).max(1)));
    }
    if tujuan == Tujuan::Masuk {
        sqlx::query!(
            "UPDATE otp_login SET terpakai_pada = now()
             WHERE pengguna_id = $1 AND tujuan = 'masuk' AND terpakai_pada IS NULL",
            pengguna_id
        )
        .execute(&mut *tx)
        .await?;
    }
    let kode = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
    sqlx::query!(
        "INSERT INTO otp_login (id, pengguna_id, tujuan, kode_hash) VALUES ($1, $2, $3, $4)",
        tantangan_id,
        pengguna_id,
        tujuan.sebagai_str(),
        &hash_otp(tantangan_id, &kode)[..]
    )
    .execute(&mut *tx)
    .await?;
    Ok(Ok(kode))
}

/// Satu jatah tebakan atas sebuah OTP.
pub(super) struct Jatah {
    kode_hash: Vec<u8>,
    /// Ini tebakan terakhir yang diizinkan.
    pub(super) terakhir: bool,
}

impl Jatah {
    pub(super) fn cocok(&self, tantangan_id: Uuid, kode: &str) -> bool {
        sama_waktu_tetap(&hash_otp(tantangan_id, kode.trim()), &self.kode_hash)
    }
}

/// Mengambil jatah tebakan secara atomik, sehingga tebakan serentak (dari IP mana pun) tetap paling banyak lima.
/// Kosong bila OTP tidak ada, tujuannya lain, sudah dipakai, kedaluwarsa, atau jatahnya habis.
pub(super) async fn ambil_jatah(
    db: &sqlx::PgPool,
    tantangan_id: Uuid,
    tujuan: Tujuan,
) -> Result<Option<Jatah>, sqlx::Error> {
    let r = sqlx::query!(
        "UPDATE otp_login SET percobaan = percobaan + 1
         WHERE id = $1 AND tujuan = $2 AND terpakai_pada IS NULL AND kedaluwarsa_pada > now() AND percobaan < $3
         RETURNING kode_hash, percobaan",
        tantangan_id,
        tujuan.sebagai_str(),
        MAKS_PERCOBAAN_OTP as i16
    )
    .fetch_optional(db)
    .await?;
    Ok(r.map(|r| Jatah {
        terakhir: i32::from(r.percobaan) >= MAKS_PERCOBAAN_OTP,
        kode_hash: r.kode_hash,
    }))
}

/// Menghanguskan sebuah OTP. `false` bila sudah dipakai: satu OTP hanya bisa dipakai sekali, juga bila dikirim dua
/// kali serentak.
pub(super) async fn pakai_otp(
    tx: &mut PgConnection,
    tantangan_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let r = sqlx::query!(
        "UPDATE otp_login SET terpakai_pada = now() WHERE id = $1 AND terpakai_pada IS NULL",
        tantangan_id
    )
    .execute(tx)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Mencatat percobaan gagal di jejak audit, berikut jeda yang dipasangnya.
pub(super) async fn catat_gagal(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    aksi: &str,
    pengguna_id: Uuid,
    metode: &str,
    jeda_detik: Option<u64>,
) -> Result<(), sqlx::Error> {
    catat_peristiwa_akun(tx, konteks, aksi, pengguna_id, json!({ "metode": metode })).await?;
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
    let benar = kata_sandi_cocok(hash.clone(), b.kata_sandi).await;

    let Some(akun) = akun.filter(|_| benar) else {
        return Err(kegagalan_kata_sandi(&status, &konteks, &b.email, percobaan).await?);
    };
    // Kata sandi benar belum berarti masuk: percobaan ini tidak dihitung, hitungan lama tetap sampai OTP benar.
    jeda::kembalikan(&status.db, kunci).await?;

    let tantangan_id = Uuid::new_v4();
    let mut tx = status.db.begin().await?;
    // Baris akun dikunci: batas OTP per jam tidak terlewati oleh permintaan serentak, dan kata sandi yang diganti
    // selagi diperiksa tidak menghasilkan OTP.
    if kunci_akun(&mut tx, akun.id).await? != Some(hash) {
        return Err(GalatApi::KredensialSalah);
    }
    let kode = match simpan_otp(&mut tx, &konteks, akun.id, Tujuan::Masuk, tantangan_id).await? {
        Ok(kode) => kode,
        Err(detik) => {
            tx.commit().await?;
            return Err(GalatApi::OtpTerlaluSering { detik });
        }
    };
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
        catat_gagal(
            &mut tx,
            konteks,
            "masuk_gagal",
            id,
            "kata_sandi",
            percobaan.jeda_detik,
        )
        .await?;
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
           WHERE o.id = $1 AND o.tujuan = 'masuk' AND p.aktif AND p.tipe = 'mitra'"#,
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

    let jatah = ambil_jatah(&status.db, b.tantangan_id, Tujuan::Masuk)
        .await?
        .ok_or(GalatApi::OtpSalah)?;

    let cocok = jatah.cocok(b.tantangan_id, &b.kode);
    let mut tx = status.db.begin().await?;

    if !cocok {
        if jatah.terakhir {
            pakai_otp(&mut tx, b.tantangan_id).await?;
        }
        catat_gagal(
            &mut tx,
            &konteks,
            "masuk_gagal",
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

    // Juga menolak bila kata sandi diganti (semua OTP dihanguskan) sejak jatah diambil.
    if !pakai_otp(&mut tx, b.tantangan_id).await? {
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
