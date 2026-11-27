//! Pekerjaan terjadwal. Semuanya idempoten dan aman dijalankan berulang atau dari beberapa instance sekaligus
//! (baris dikunci `FOR UPDATE SKIP LOCKED`); pelakunya "sistem" (pelaku_id kosong) di riwayat dan audit.

pub mod keuangan;
pub mod notifikasi;
pub mod pendaftaran;
pub mod pengingat;
pub mod presensi;
pub mod siakad;

use std::time::Duration;

use sqlx::{types::Uuid, PgPool};

use crate::{
    konteks::KonteksPermintaan,
    modules::mitra::transisi::{self, cari, Perpindahan, MITRA, PKS},
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HasilKedaluwarsa {
    pub pks_kedaluwarsa: u64,
    pub mitra_dinonaktifkan: u64,
}

pub(crate) fn konteks_job(nama: &str) -> KonteksPermintaan {
    KonteksPermintaan {
        id_permintaan: format!("job-{nama}-{}", Uuid::new_v4()),
        ip: None,
        pelaku: None,
    }
}

/// PKS berlaku yang tanggal berakhirnya sudah lewat (WIB) menjadi Kedaluwarsa; mitra Aktif yang tidak lagi punya
/// PKS berlaku menjadi Nonaktif. Pengaktifan kembali dilakukan BKS setelah PKS baru berlaku.
pub async fn kedaluwarsakan_pks(db: &PgPool) -> Result<HasilKedaluwarsa, sqlx::Error> {
    let konteks = konteks_job("kedaluwarsa-pks");
    let mut tx = db.begin().await?;
    let mut hasil = HasilKedaluwarsa::default();

    let t_pks = cari(PKS, "berlaku", "kedaluwarsakan").expect("transisi PKS kedaluwarsakan ada");
    let lewat = sqlx::query_scalar!(
        "SELECT id FROM pks
         WHERE status = 'berlaku' AND tanggal_berakhir < (now() AT TIME ZONE 'Asia/Jakarta')::date
         FOR UPDATE SKIP LOCKED"
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in lewat {
        sqlx::query!(
            "UPDATE pks SET status = $2::text::status_pks WHERE id = $1",
            id,
            t_pks.ke
        )
        .execute(&mut *tx)
        .await?;
        transisi::catat(
            &mut tx,
            &konteks,
            Perpindahan {
                entitas: "pks",
                id,
                dari: "berlaku",
                ke: t_pks.ke,
                aksi: t_pks.aksi,
                pelaku_id: None,
                peran: None,
                alasan: None,
            },
        )
        .await?;
        hasil.pks_kedaluwarsa += 1;
    }

    let t_mitra = cari(MITRA, "aktif", "nonaktifkan").expect("transisi mitra nonaktifkan ada");
    let tanpa_pks = sqlx::query_scalar!(
        "SELECT m.id FROM mitra m
         WHERE m.status = 'aktif'
           AND NOT EXISTS (
             SELECT 1 FROM pks p WHERE p.mitra_id = m.id AND p.status = 'berlaku'
               AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN p.tanggal_mulai AND p.tanggal_berakhir)
         FOR UPDATE OF m SKIP LOCKED"
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in tanpa_pks {
        sqlx::query!(
            "UPDATE mitra SET status = $2::text::status_mitra WHERE id = $1",
            id,
            t_mitra.ke
        )
        .execute(&mut *tx)
        .await?;
        transisi::catat(
            &mut tx,
            &konteks,
            Perpindahan {
                entitas: "mitra",
                id,
                dari: "aktif",
                ke: t_mitra.ke,
                aksi: t_mitra.aksi,
                pelaku_id: None,
                peran: None,
                alasan: None,
            },
        )
        .await?;
        hasil.mitra_dinonaktifkan += 1;
    }

    tx.commit().await?;
    Ok(hasil)
}

/// Menjalankan semua pekerjaan terjadwal: sekali saat mulai, lalu tiap `jeda`. Galat dicatat dan tidak
/// menghentikan penjadwal.
pub fn jalankan_berkala(db: PgPool, jeda: Duration) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(jeda);
        loop {
            tick.tick().await;
            match kedaluwarsakan_pks(&db).await {
                Ok(h) if h != HasilKedaluwarsa::default() => {
                    tracing::info!(
                        pks = h.pks_kedaluwarsa,
                        mitra = h.mitra_dinonaktifkan,
                        "job kedaluwarsa PKS"
                    );
                }
                Ok(_) => {}
                Err(e) => tracing::error!(error = %e, "job kedaluwarsa PKS gagal"),
            }
            match pendaftaran::kedaluwarsakan_revisi(&db).await {
                Ok(0) => {}
                Ok(berkas) => tracing::info!(berkas, "job kedaluwarsa revisi pendaftaran"),
                Err(e) => tracing::error!(error = %e, "job kedaluwarsa revisi pendaftaran gagal"),
            }
        }
    });
}
