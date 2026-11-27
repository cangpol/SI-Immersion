//! Kedaluwarsa berkas pendaftaran: draf HASIL PENGEMBALIAN yang tidak diajukan ulang sampai tenggat revisi (5 hari
//! kerja) atau sampai pendaftaran programnya ditutup (status Program bukan `dibuka`), mana yang lebih dulu. Draf yang
//! belum pernah dikembalikan tidak disentuh. Status berpindah lewat mesin status yang sama dengan aksi pengguna,
//! dengan pelaku "sistem". Waktu seluruhnya dari basis data.

use sqlx::{types::Uuid, PgPool};

use super::konteks_job;
use crate::{
    error::GalatApi,
    workflow::{self, tenggat::tenggat_revisi, Aksi, Pemicu},
};

const ALASAN_TENGGAT: &str = "Tenggat revisi 5 hari kerja sudah lewat.";
const ALASAN_TUTUP: &str = "Pendaftaran program ditutup sebelum berkas diajukan ulang.";

/// Mengembalikan jumlah berkas yang dikedaluwarsakan. Galat pada satu berkas dicatat di log dan tidak menghentikan
/// berkas lain.
pub async fn kedaluwarsakan_revisi(db: &PgPool) -> Result<u64, sqlx::Error> {
    let kandidat = sqlx::query_scalar!(
        "SELECT b.id FROM berkas_immersion b
         WHERE b.status = 'draf'
           AND (SELECT r.aksi FROM riwayat_status r
                WHERE r.entitas = 'berkas_immersion' AND r.entitas_id = b.id
                ORDER BY r.id DESC LIMIT 1) = 'kembalikan'
         ORDER BY b.id"
    )
    .fetch_all(db)
    .await?;

    let mut jumlah = 0;
    for id in kandidat {
        match proses(db, id).await {
            Ok(true) => jumlah += 1,
            Ok(false) => {}
            Err(e) => {
                tracing::error!(berkas = %id, galat = %e.pesan(), "gagal mengedaluwarsakan berkas")
            }
        }
    }
    Ok(jumlah)
}

async fn proses(db: &PgPool, id: Uuid) -> Result<bool, GalatApi> {
    let mut tx = db.begin().await?;
    // Kunci dulu, baru periksa ulang. Ini wajib: mesin status juga mengizinkan sistem mengedaluwarsakan berkas
    // Diajukan, jadi berkas yang baru saja diajukan ulang harus tersaring DI SINI.
    let terkunci = sqlx::query_scalar!(
        "SELECT id FROM berkas_immersion WHERE id = $1 AND status = 'draf' FOR UPDATE SKIP LOCKED",
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if terkunci.is_none() {
        return Ok(false);
    }
    // Pernyataan sesudah penguncian melihat data terbaru yang sudah di-commit (mis. dikembalikan lagi barusan).
    let r = sqlx::query!(
        r#"SELECT r.aksi, (r.waktu AT TIME ZONE 'Asia/Jakarta')::date AS "dikembalikan!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  COALESCE(pg.status <> 'dibuka', false) AS "tutup!"
           FROM berkas_immersion b
           JOIN LATERAL (SELECT aksi, waktu FROM riwayat_status
                         WHERE entitas = 'berkas_immersion' AND entitas_id = b.id
                         ORDER BY id DESC LIMIT 1) r ON true
           LEFT JOIN program pg ON pg.id = b.program_id
           WHERE b.id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if r.aksi != "kembalikan" {
        return Ok(false);
    }
    let alasan = if r.hari_ini > tenggat_revisi(r.dikembalikan) {
        ALASAN_TENGGAT
    } else if r.tutup {
        ALASAN_TUTUP
    } else {
        return Ok(false);
    };
    workflow::jalankan_aksi_dalam(
        &mut tx,
        &konteks_job("kedaluwarsa-revisi"),
        Pemicu::Sistem,
        id,
        Aksi::Kedaluwarsa,
        Some(alasan),
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}
