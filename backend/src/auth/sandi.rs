//! Ganti dan reset kata sandi akun mitra. Akun dengan `wajib_ganti_sandi` (kata sandi sementara) hanya boleh memanggil
//! `ganti` dan keluar (`auth::middleware`). Reset memakai aturan OTP yang sama dengan login (`auth::mitra`), tetapi
//! tujuan dan jatahnya terpisah. Kata sandi, kode, dan email tidak pernah ditulis ke log atau jejak audit.

use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection};
use utoipa::ToSchema;

use super::{
    jeda::{self, Kunci},
    login::catat_peristiwa_akun,
    mitra::{
        ambil_jatah, batasi_akun, catat_gagal, hash_kata_sandi, kata_sandi_cocok, kunci_akun,
        pakai_otp, simpan_otp, Tujuan, MASA_OTP_DETIK,
    },
    pengguna::{Pengguna, TipeAkun},
    sandi_umum::terlalu_umum,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

const MIN_KARAKTER: usize = 12;
/// Batas atas agar hash Argon2 tidak diberi isian raksasa.
const MAKS_KARAKTER: usize = 128;
const PESAN_SAMA_LAMA: &str =
    "Kata sandi baru tidak boleh sama dengan kata sandi lama. Pilih kata sandi lain.";

/// Aturan kata sandi pilihan pengguna. Tidak bergantung pada isi database, jadi aman diperiksa sebelum akun dicari.
fn periksa_sandi_baru(baru: &str, email: &str) -> Result<(), GalatApi> {
    let panjang = baru.chars().count();
    let masalah = if panjang < MIN_KARAKTER {
        format!("Kata sandi baru minimal {MIN_KARAKTER} karakter. Beberapa kata yang tidak berhubungan mudah diingat.")
    } else if panjang > MAKS_KARAKTER {
        format!("Kata sandi baru maksimal {MAKS_KARAKTER} karakter.")
    } else if baru.trim().to_lowercase() == email.trim().to_lowercase() {
        "Kata sandi baru tidak boleh sama dengan email Anda. Pilih kata sandi lain.".into()
    } else if terlalu_umum(baru) {
        "Kata sandi ini terlalu umum atau mudah ditebak. Pakai beberapa kata yang tidak berhubungan.".into()
    } else {
        return Ok(());
    };
    Err(GalatApi::DataTidakValid(masalah))
}

async fn hash_baru(kata_sandi: String) -> Result<String, GalatApi> {
    // Argon2 sengaja berat: jangan menahan runtime async.
    tokio::task::spawn_blocking(move || hash_kata_sandi(&kata_sandi))
        .await
        .map_err(|_| GalatApi::Internal)?
        .map_err(|_| GalatApi::Internal)
}

/// Satu-satunya tempat pengguna mengganti hash kata sandinya sendiri; pemanggil WAJIB sudah memanggil `kunci_akun`.
/// Semua OTP dihanguskan dan semua sesi dicabut kecuali `sesi_dipertahankan`. Urutannya penting: OTP lebih dulu, baru
/// sesi. Verifikasi OTP yang sedang berjalan lalu gagal, atau sesinya sudah tersimpan saat pencabutan dijalankan.
async fn pasang_sandi(
    tx: &mut PgConnection,
    pengguna_id: Uuid,
    hash: &str,
    sesi_dipertahankan: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE pengguna SET kata_sandi_hash = $2, wajib_ganti_sandi = false WHERE id = $1",
        pengguna_id,
        hash
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE otp_login SET terpakai_pada = now() WHERE pengguna_id = $1 AND terpakai_pada IS NULL",
        pengguna_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE sesi SET dicabut_pada = now()
         WHERE pengguna_id = $1 AND dicabut_pada IS NULL AND id IS DISTINCT FROM $2",
        pengguna_id,
        sesi_dipertahankan
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GantiSandi {
    pub sandi_lama: String,
    /// 12 sampai 128 karakter, berbeda dari kata sandi lama dan dari email, dan bukan kata sandi umum atau berpola.
    pub sandi_baru: String,
}

/// Mengganti kata sandi akun mitra yang sedang masuk. Sesi lain dicabut; sesi ini tetap.
#[utoipa::path(post, path = "/api/auth/mitra/sandi", operation_id = "ganti_sandi", request_body = GantiSandi, responses(
    (status = 204, description = "Kata sandi diganti"),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan akun mitra berkata sandi"),
    (status = 409, body = BodyGalat, description = "Kata sandi baru saja diubah lewat jalur lain"),
    (status = 422, body = BodyGalat, description = "Kata sandi lama salah, atau kata sandi baru tidak memenuhi aturan"),
    (status = 429, body = BodyGalat, description = "Ditahan karena percobaan gagal atau terlalu sering (lihat Retry-After)"),
))]
pub async fn ganti(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<GantiSandi>,
) -> Result<StatusCode, GalatApi> {
    let hash = match pengguna.tipe {
        TipeAkun::Mitra => {
            sqlx::query_scalar!(
                "SELECT kata_sandi_hash FROM pengguna WHERE id = $1",
                pengguna.id
            )
            .fetch_one(&status.db)
            .await?
        }
        TipeAkun::Kampus => None,
    };
    let Some(hash) = hash else {
        return Err(GalatApi::Dilarang(
            "Akun ini tidak memakai kata sandi portal. Akun kampus masuk lewat SSO; ganti kata sandinya di sistem SSO kampus.".into(),
        ));
    };
    periksa_sandi_baru(&b.sandi_baru, &pengguna.email)?;

    // Tebakan kata sandi lama (mis. dari sesi yang dicuri) ditahan seperti tebakan saat login.
    let kunci = Kunci::baru(&pengguna.email, konteks.ip);
    batasi_akun(&status, kunci)?;
    let percobaan = jeda::pesan_tempat(&status.db, kunci).await?;
    if !kata_sandi_cocok(hash.clone(), b.sandi_lama.clone()).await {
        let mut tx = status.db.begin().await?;
        catat_gagal(
            &mut tx,
            &konteks,
            "ganti_sandi_gagal",
            pengguna.id,
            "kata_sandi_lama",
            percobaan.jeda_detik,
        )
        .await?;
        tx.commit().await?;
        return Err(match percobaan.jeda_detik {
            Some(detik) => GalatApi::PercobaanDitahan { detik },
            None => GalatApi::DataTidakValid(
                "Kata sandi lama salah. Periksa kembali; bila lupa, keluar lalu pilih \"Lupa kata sandi?\" di halaman masuk.".into(),
            ),
        });
    }
    if b.sandi_baru == b.sandi_lama {
        jeda::kembalikan(&status.db, kunci).await?;
        return Err(GalatApi::DataTidakValid(PESAN_SAMA_LAMA.into()));
    }
    let baru = hash_baru(b.sandi_baru).await?;

    let mut tx = status.db.begin().await?;
    if kunci_akun(&mut tx, pengguna.id).await? != Some(hash) {
        return Err(GalatApi::UrutanTidakSah(
            "Kata sandi akun ini baru saja diubah. Muat ulang halaman lalu coba lagi.".into(),
        ));
    }
    pasang_sandi(&mut tx, pengguna.id, &baru, Some(pengguna.sesi_id)).await?;
    jeda::hapus(&mut *tx, kunci).await?;
    catat_peristiwa_akun(&mut tx, &konteks, "ganti_sandi", pengguna.id, json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LupaSandi {
    pub email: String,
}

#[derive(Serialize, ToSchema)]
pub struct TantanganReset {
    /// Dikirim kembali bersama kode. Terisi juga untuk email yang tidak terdaftar, agar jawabannya sama.
    pub tantangan_id: Uuid,
    pub berlaku_detik: u32,
}

/// Meminta kode reset. Jawabannya sama untuk email terdaftar maupun tidak.
#[utoipa::path(post, path = "/api/auth/mitra/lupa-sandi", operation_id = "lupa_sandi", request_body = LupaSandi, responses(
    (status = 202, body = TantanganReset, description = "Bila email terdaftar, kode dikirim ke email itu"),
    (status = 429, body = BodyGalat, description = "Terlalu sering (lihat Retry-After)"),
    (status = 503, body = BodyGalat, description = "Pengiriman email belum dikonfigurasi"),
))]
pub async fn lupa(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<LupaSandi>,
) -> Result<(StatusCode, Json<TantanganReset>), GalatApi> {
    if !status.email.tersedia() {
        return Err(GalatApi::LayananTidakTersedia);
    }
    batasi_akun(&status, Kunci::baru(&b.email, konteks.ip))?;
    let akun = sqlx::query!(
        "SELECT id, email FROM pengguna
         WHERE lower(email) = lower($1) AND tipe = 'mitra' AND aktif AND kata_sandi_hash IS NOT NULL",
        b.email.trim()
    )
    .fetch_optional(&status.db)
    .await?;
    let mut koneksi = status.db.acquire().await?;
    audit::catat(
        &mut koneksi,
        &konteks,
        Entri {
            aksi: "minta_reset_sandi",
            entitas: "pengguna",
            entitas_id: akun.as_ref().map(|a| a.id),
            peran: None,
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    drop(koneksi);

    let tantangan_id = Uuid::new_v4();
    // Kode dibuat dan dikirim SESUDAH menjawab: lama pengiriman email hanya ada pada akun terdaftar, sehingga tidak
    // boleh menentukan lama jawaban.
    if let Some(a) = akun {
        tokio::spawn(async move {
            if let Err(e) = kirim_kode_reset(&status, &konteks, a.id, &a.email, tantangan_id).await
            {
                tracing::error!(galat = %e, "kode reset kata sandi tidak terkirim");
            }
        });
    }
    Ok((
        StatusCode::ACCEPTED,
        Json(TantanganReset {
            tantangan_id,
            berlaku_detik: MASA_OTP_DETIK,
        }),
    ))
}

async fn kirim_kode_reset(
    status: &Status,
    konteks: &KonteksPermintaan,
    pengguna_id: Uuid,
    email: &str,
    tantangan_id: Uuid,
) -> Result<(), String> {
    let db = |e: sqlx::Error| e.to_string();
    let mut tx = status.db.begin().await.map_err(db)?;
    if kunci_akun(&mut tx, pengguna_id)
        .await
        .map_err(db)?
        .is_none()
    {
        return Ok(());
    }
    let hasil = simpan_otp(&mut tx, konteks, pengguna_id, Tujuan::Reset, tantangan_id)
        .await
        .map_err(db)?;
    let Ok(kode) = hasil else {
        // Jatah habis: sudah dicatat, tidak ada email. Peminta tidak diberi tahu.
        return tx.commit().await.map_err(db);
    };
    catat_peristiwa_akun(
        &mut tx,
        konteks,
        "otp_reset_dikirim",
        pengguna_id,
        json!({ "tantangan_id": tantangan_id }),
    )
    .await
    .map_err(db)?;
    // Commit sebelum mengirim: kunci akun tidak boleh tertahan selama server email lambat, karena login menunggunya.
    tx.commit().await.map_err(db)?;
    if let Err(e) = status.email.kirim_otp_reset(email, &kode).await {
        // Kode yang tidak pernah sampai tidak memakan jatah.
        sqlx::query!("DELETE FROM otp_login WHERE id = $1", tantangan_id)
            .execute(&status.db)
            .await
            .map_err(db)?;
        return Err(e);
    }
    Ok(())
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetSandi {
    pub email: String,
    /// Dari jawaban /api/auth/mitra/lupa-sandi.
    pub tantangan_id: Uuid,
    /// 6 digit dari email
    pub kode: String,
    /// 12 sampai 128 karakter, berbeda dari kata sandi lama dan dari email, dan bukan kata sandi umum atau berpola.
    pub sandi_baru: String,
}

/// Memasang kata sandi baru dengan kode dari email. Semua sesi dan OTP akun itu dicabut; pengguna lalu masuk seperti
/// biasa (kata sandi baru dan OTP).
#[utoipa::path(post, path = "/api/auth/mitra/reset-sandi", operation_id = "reset_sandi", request_body = ResetSandi, responses(
    (status = 204, description = "Kata sandi diganti"),
    (status = 401, body = BodyGalat, description = "Kode salah atau kedaluwarsa"),
    (status = 422, body = BodyGalat, description = "Kata sandi baru tidak memenuhi aturan"),
    (status = 429, body = BodyGalat, description = "Ditahan karena percobaan gagal atau terlalu sering (lihat Retry-After)"),
))]
pub async fn reset(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<ResetSandi>,
) -> Result<StatusCode, GalatApi> {
    let kunci = Kunci::baru(&b.email, konteks.ip);
    batasi_akun(&status, kunci)?;
    periksa_sandi_baru(&b.sandi_baru, &b.email)?;
    // Dihitung per email yang diketik SEBELUM akun dicari: email terdaftar dan tidak terdaftar diperlakukan sama.
    let percobaan = jeda::pesan_tempat(&status.db, kunci).await?;

    let akun = sqlx::query!(
        r#"SELECT p.id, p.email, p.kata_sandi_hash AS "kata_sandi_hash!",
                  EXISTS (SELECT 1 FROM otp_login o
                          WHERE o.id = $2 AND o.pengguna_id = p.id AND o.tujuan = 'reset') AS "kodenya!"
           FROM pengguna p
           WHERE lower(p.email) = lower($1) AND p.tipe = 'mitra' AND p.aktif AND p.kata_sandi_hash IS NOT NULL"#,
        b.email.trim(),
        b.tantangan_id
    )
    .fetch_optional(&status.db)
    .await?;
    let jatah = match &akun {
        Some(a) if a.kodenya => ambil_jatah(&status.db, b.tantangan_id, Tujuan::Reset).await?,
        _ => None,
    };
    let benar = jatah
        .as_ref()
        .is_some_and(|j| j.cocok(b.tantangan_id, &b.kode));
    let Some(akun) = akun.as_ref().filter(|_| benar) else {
        let mut tx = status.db.begin().await?;
        if jatah.is_some_and(|j| j.terakhir) {
            pakai_otp(&mut tx, b.tantangan_id).await?;
        }
        if let Some(a) = &akun {
            catat_gagal(
                &mut tx,
                &konteks,
                "reset_sandi_gagal",
                a.id,
                "otp",
                percobaan.jeda_detik,
            )
            .await?;
        }
        jeda::bersihkan(&mut *tx).await?;
        tx.commit().await?;
        return Err(match percobaan.jeda_detik {
            Some(detik) => GalatApi::PercobaanDitahan { detik },
            None => GalatApi::OtpSalah,
        });
    };

    // Baru diperiksa sesudah kode terbukti benar, supaya endpoint ini tidak bisa dipakai menebak kata sandi lama.
    if kata_sandi_cocok(akun.kata_sandi_hash.clone(), b.sandi_baru.clone()).await {
        jeda::kembalikan(&status.db, kunci).await?;
        return Err(GalatApi::DataTidakValid(PESAN_SAMA_LAMA.into()));
    }
    let baru = hash_baru(b.sandi_baru).await?;

    let mut tx = status.db.begin().await?;
    if kunci_akun(&mut tx, akun.id).await?.is_none() || !pakai_otp(&mut tx, b.tantangan_id).await? {
        return Err(GalatApi::OtpSalah);
    }
    pasang_sandi(&mut tx, akun.id, &baru, None).await?;
    // Pemilik email sudah terbukti: jeda dari percobaan dengan kata sandi lama dilepas untuk semua IP.
    jeda::hapus_email(&mut *tx, &akun.email).await?;
    catat_peristiwa_akun(&mut tx, &konteks, "reset_sandi", akun.id, json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn aturan_kata_sandi_baru() {
        let email = "mentor@mitra.contoh.co.id";
        assert!(periksa_sandi_baru("sebelas-krk", email).is_err());
        assert!(periksa_sandi_baru("duabelas-krk", email).is_ok());
        // Dihitung per karakter, bukan byte.
        let beraksen = |n: u32| -> String {
            (0..n)
                .map(|i| char::from_u32(0xC0 + (i * 7) % 23).unwrap())
                .collect()
        };
        assert!(periksa_sandi_baru(&beraksen(11), email).is_err());
        assert!(periksa_sandi_baru(&beraksen(12), email).is_ok());
        assert!(periksa_sandi_baru(&beraksen(128), email).is_ok());
        assert!(periksa_sandi_baru(&"a".repeat(129), email).is_err());
        assert!(periksa_sandi_baru(" MENTOR@mitra.contoh.co.id ", email).is_err());
    }
}
