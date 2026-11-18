//! Penghapusan foto presensi dan bukti izin setelah masa simpan (UU 27/2022). Foto wajah dan bukti sakit adalah data
//! pribadi yang tidak boleh disimpan selamanya. Masa simpan dihitung sejak berkas masuk `direkognisi` (atau `ditutup`
//! bila berkas tidak pernah sampai rekognisi), dan lamanya dari konfigurasi (`PRESENSI_MASA_SIMPAN_HARI`, bawaan 365).
//!
//! Hanya OBJEK di penyimpanan yang dihapus: baris presensi dan izin (tanggal, jam, hasil, keputusan Mentor) tetap, dan
//! hanya penanda `foto_dihapus_pada` atau `bukti_dihapus_pada` yang diisi, sekali. Idempoten dan aman dari beberapa
//! instance (baris dikunci `FOR UPDATE SKIP LOCKED`). Objek dihapus lebih dulu, baru penandanya ditulis: bila penyimpanan
//! gagal, baris dilewati dan dicoba lagi pada putaran berikutnya; bila penandaan gagal sesudah objek terhapus, putaran
//! berikutnya menghapus ulang (penghapusan objek yang sudah hilang tidak galat) lalu menandai.

use std::time::Duration;

use sqlx::PgPool;

use super::konteks_job;
use crate::{
    audit::{self, Entri},
    integrations::penyimpanan::Penyimpanan,
};

/// Paling banyak diproses per jenis dalam satu putaran; sisanya menunggu putaran berikutnya.
const BATAS_PER_PUTARAN: i64 = 200;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HasilPenghapusan {
    pub foto: u64,
    pub bukti: u64,
}

/// Menghapus foto presensi dan bukti izin yang berkasnya sudah melewati `masa_simpan_hari` sejak rekognisi atau
/// penutupan. Mengembalikan jumlah yang berhasil dihapus dan ditandai.
pub async fn hapus_kedaluwarsa(
    db: &PgPool,
    simpanan: &Penyimpanan,
    masa_simpan_hari: u32,
) -> Result<HasilPenghapusan, sqlx::Error> {
    let masa = i32::try_from(masa_simpan_hari).unwrap_or(i32::MAX);
    let mut hasil = HasilPenghapusan::default();

    let foto = sqlx::query!(
        "SELECT p.id, p.kunci_foto FROM presensi p
         WHERE p.foto_dihapus_pada IS NULL
           AND EXISTS (SELECT 1 FROM riwayat_status r
                       WHERE r.entitas = 'berkas_immersion' AND r.entitas_id = p.berkas_id
                         AND r.ke_status IN ('direkognisi', 'ditutup')
                         AND r.waktu < now() - make_interval(days => $1))
         ORDER BY p.id LIMIT $2",
        masa,
        BATAS_PER_PUTARAN
    )
    .fetch_all(db)
    .await?;
    for f in foto {
        let mut tx = db.begin().await?;
        let terkunci = sqlx::query_scalar!(
            "SELECT id FROM presensi WHERE id = $1 AND foto_dihapus_pada IS NULL FOR UPDATE SKIP LOCKED",
            f.id
        )
        .fetch_optional(&mut *tx)
        .await?;
        if terkunci.is_none() {
            continue;
        }
        if let Err(e) = simpanan.hapus(&f.kunci_foto).await {
            tracing::error!(error = %e, presensi = %f.id, "gagal menghapus foto presensi; dicoba lagi nanti");
            continue;
        }
        sqlx::query!(
            "UPDATE presensi SET foto_dihapus_pada = now() WHERE id = $1",
            f.id
        )
        .execute(&mut *tx)
        .await?;
        audit::catat(
            &mut tx,
            &konteks_job("hapus-foto-presensi"),
            Entri {
                aksi: "hapus_foto_presensi",
                entitas: "presensi",
                entitas_id: Some(f.id),
                peran: None,
                nilai_lama: None,
                nilai_baru: None,
                alasan: Some("Melewati masa simpan."),
            },
        )
        .await?;
        tx.commit().await?;
        hasil.foto += 1;
    }

    let bukti = sqlx::query!(
        r#"SELECT i.id, i.kunci_bukti AS "kunci_bukti!" FROM izin_presensi i
           WHERE i.bukti_dihapus_pada IS NULL AND i.kunci_bukti IS NOT NULL
             AND EXISTS (SELECT 1 FROM riwayat_status r
                         WHERE r.entitas = 'berkas_immersion' AND r.entitas_id = i.berkas_id
                           AND r.ke_status IN ('direkognisi', 'ditutup')
                           AND r.waktu < now() - make_interval(days => $1))
           ORDER BY i.id LIMIT $2"#,
        masa,
        BATAS_PER_PUTARAN
    )
    .fetch_all(db)
    .await?;
    for b in bukti {
        let mut tx = db.begin().await?;
        let terkunci = sqlx::query_scalar!(
            "SELECT id FROM izin_presensi WHERE id = $1 AND bukti_dihapus_pada IS NULL FOR UPDATE SKIP LOCKED",
            b.id
        )
        .fetch_optional(&mut *tx)
        .await?;
        if terkunci.is_none() {
            continue;
        }
        if let Err(e) = simpanan.hapus(&b.kunci_bukti).await {
            tracing::error!(error = %e, izin = %b.id, "gagal menghapus bukti izin; dicoba lagi nanti");
            continue;
        }
        sqlx::query!(
            "UPDATE izin_presensi SET bukti_dihapus_pada = now() WHERE id = $1",
            b.id
        )
        .execute(&mut *tx)
        .await?;
        audit::catat(
            &mut tx,
            &konteks_job("hapus-bukti-izin"),
            Entri {
                aksi: "hapus_bukti_izin_presensi",
                entitas: "izin_presensi",
                entitas_id: Some(b.id),
                peran: None,
                nilai_lama: None,
                nilai_baru: None,
                alasan: Some("Melewati masa simpan."),
            },
        )
        .await?;
        tx.commit().await?;
        hasil.bukti += 1;
    }
    Ok(hasil)
}

/// Menjalankan penghapusan sekali saat mulai, lalu tiap `jeda`. Tanpa penyimpanan (development tanpa S3) tidak ada
/// objek untuk dihapus, jadi tugas tidak dijalankan.
pub fn jalankan_berkala(
    db: PgPool,
    simpanan: Option<Penyimpanan>,
    masa_simpan_hari: u32,
    jeda: Duration,
) {
    let Some(simpanan) = simpanan else {
        tracing::info!(
            "penyimpanan berkas belum dikonfigurasi; penghapusan foto presensi tidak dijalankan"
        );
        return;
    };
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(jeda);
        loop {
            tick.tick().await;
            match hapus_kedaluwarsa(&db, &simpanan, masa_simpan_hari).await {
                Ok(h) if h != HasilPenghapusan::default() => {
                    tracing::info!(
                        foto = h.foto,
                        bukti = h.bukti,
                        "job penghapusan foto presensi dan bukti izin"
                    );
                }
                Ok(_) => {}
                Err(e) => tracing::error!(error = %e, "job penghapusan foto presensi gagal"),
            }
        }
    });
}
