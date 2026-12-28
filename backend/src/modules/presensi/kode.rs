//! Kode absen yang berganti tiap 30 detik di layar tempat magang. Mahasiswa memindai QR atau mengetik kodenya, sehingga
//! lokasi palsu saja tidak cukup. Kode dihitung dari kunci mitra dan jam server; tidak ada kode yang disimpan.
//! Hanya Mentor dan PIC mitra itu yang boleh menampilkannya. Batasnya: kode masih bisa difoto lalu diteruskan dalam
//! dua menit, karena itu foto wajah dan pemeriksaan acak Mentor tetap dipakai bersama.

use axum::{extract::State, Json};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    auth::{Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
};

/// Lama satu kode tampil di layar.
const DETIK_KODE: i64 = 30;
/// Kode sekarang dan tiga sebelumnya diterima (90 sampai 120 detik): cukup untuk mengambil foto dan menunggu GPS.
const KODE_LAMA_DITERIMA: i64 = 3;
const PANJANG_KODE: usize = 6;
/// Tanpa 0, O, 1, I, dan L agar tidak salah baca. 31^6 (sekitar 887 juta) kemungkinan, dan absen dibatasi lajunya.
const HURUF: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// Masukan hash selalu 40 byte dan keluarannya dipotong, sehingga SHA-256 berkunci ini aman tanpa pustaka HMAC.
fn kode_langkah(rahasia: &[u8], langkah: i64) -> String {
    let h = Sha256::new()
        .chain_update(rahasia)
        .chain_update(langkah.to_be_bytes())
        .finalize();
    // Empat byte per huruf: sisa bagi 31 praktis merata.
    h.chunks_exact(4)
        .take(PANJANG_KODE)
        .map(|c| {
            let n = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as usize;
            char::from(HURUF[n % HURUF.len()])
        })
        .collect()
}

pub fn kode_sekarang(rahasia: &[u8], waktu: DateTime<Utc>) -> String {
    kode_langkah(rahasia, waktu.timestamp().div_euclid(DETIK_KODE))
}

/// Huruf kecil, spasi, dan tanda hubung dari pengguna diabaikan.
pub(super) fn cocok(rahasia: &[u8], waktu: DateTime<Utc>, kode: &str) -> bool {
    let bersih: String = kode
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let langkah = waktu.timestamp().div_euclid(DETIK_KODE);
    (0..=KODE_LAMA_DITERIMA).any(|n| kode_langkah(rahasia, langkah - n) == bersih)
}

#[derive(Serialize, ToSchema)]
pub struct KodeAbsen {
    pub mitra: String,
    pub kode: String,
    /// Detik sampai kode berganti (1 sampai 30); minta lagi sesudahnya.
    pub sisa_detik: i64,
}

fn mitra_dari(p: &Pengguna) -> Option<Uuid> {
    p.peran.iter().find_map(|x| match (x.peran, &x.cakupan) {
        (Peran::MentorMitra | Peran::PicMitra, Cakupan::Mitra(id)) => Some(*id),
        _ => None,
    })
}

/// Kode absen mitra Anda saat ini, untuk ditampilkan di layar tempat magang. Hanya Mentor dan PIC mitra itu.
#[utoipa::path(get, path = "/api/presensi/kode", operation_id = "presensi_kode", responses(
    (status = 200, body = KodeAbsen),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan Mentor atau PIC mitra"),
))]
pub async fn kode(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<KodeAbsen>, GalatApi> {
    let mitra_id = mitra_dari(&pengguna).ok_or_else(|| {
        GalatApi::Dilarang(
            "Kode absen hanya dapat ditampilkan Mentor dan PIC Mitra di tempat magang. Mahasiswa membacanya dari layar di sana.".into(),
        )
    })?;
    let m = sqlx::query!(
        r#"SELECT nama, rahasia_absen, now() AS "waktu!" FROM mitra WHERE id = $1"#,
        mitra_id
    )
    .fetch_one(&status.db)
    .await?;
    Ok(Json(KodeAbsen {
        mitra: m.nama,
        kode: kode_sekarang(&m.rahasia_absen, m.waktu),
        sisa_detik: DETIK_KODE - m.waktu.timestamp().rem_euclid(DETIK_KODE),
    }))
}

#[cfg(test)]
mod tes {
    use super::*;

    fn pada(detik: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(detik, 0).unwrap()
    }

    #[test]
    fn kode_berganti_tiap_30_detik_dan_berbeda_antar_mitra() {
        let k = kode_sekarang(&[1; 32], pada(600));
        assert_eq!(k.len(), PANJANG_KODE);
        assert!(k.bytes().all(|b| HURUF.contains(&b)));
        assert_eq!(k, kode_sekarang(&[1; 32], pada(629)));
        assert_ne!(k, kode_sekarang(&[1; 32], pada(630)));
        assert_ne!(k, kode_sekarang(&[2; 32], pada(600)));
    }

    #[test]
    fn kode_diterima_sampai_tiga_putaran_lalu_kedaluwarsa_dan_kode_masa_depan_ditolak() {
        let r = [7; 32];
        let k = kode_sekarang(&r, pada(600));
        assert!(cocok(&r, pada(600), &k));
        assert!(cocok(&r, pada(719), &k));
        assert!(!cocok(&r, pada(720), &k));
        assert!(!cocok(&r, pada(599), &k));
        assert!(!cocok(&[8; 32], pada(600), &k));
        assert!(!cocok(&r, pada(600), ""));
    }

    #[test]
    fn huruf_kecil_spasi_dan_tanda_hubung_diabaikan() {
        let r = [7; 32];
        let k = kode_sekarang(&r, pada(600)).to_lowercase();
        assert!(cocok(&r, pada(600), &format!(" {}-{} ", &k[..3], &k[3..])));
    }
}
