//! Impor status pembayaran dari sistem keuangan (M11). `SumberKeuangan` adalah batas ke sistem luar: sekarang berkas
//! CSV di folder terkonfigurasi (`SumberCsv`), kelak bisa API tanpa mengubah `impor`. Impor hanya MENAMBAH pelunasan
//! (baris `lunas`); ia tidak pernah membuat tagihan atau membatalkan pelunasan. Penulisan status lewat
//! `tagihan::tandai_lunas`, sama dengan konfirmasi Biro Keuangan. Idempoten.
//!
//! Format CSV: judul `nim,komponen,status` (urutan bebas, pemisah koma atau titik koma); `status` = `lunas` atau
//! `belum`. Baris yang NIM atau komponennya tidak punya tagihan dilaporkan sebagai ditolak.

use std::{future::Future, path::PathBuf, time::Duration};

use sqlx::PgPool;

use crate::modules::keuangan::tagihan::tandai_lunas;

const MAKS_BYTE: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarisPembayaran {
    /// Nomor baris di sumber (1 = judul), untuk pesan galat.
    pub nomor: usize,
    pub nim: String,
    pub komponen: String,
    pub lunas: bool,
}

#[derive(Debug, Default)]
pub struct BacaanKeuangan {
    pub sumber: String,
    pub baris: Vec<BarisPembayaran>,
    pub ditolak: Vec<(usize, String)>,
}

#[derive(Debug, thiserror::Error)]
pub enum GalatKeuangan {
    #[error("{0}")]
    Sumber(String),
    #[error("basis data: {0}")]
    Db(#[from] sqlx::Error),
}

pub trait SumberKeuangan {
    fn baca(&self) -> impl Future<Output = Result<Option<BacaanKeuangan>, GalatKeuangan>> + Send;
}

/// Membaca berkas `.csv` bernama terurut terbesar di folder (konvensi: `keuangan-2026-11-20.csv`).
#[derive(Debug, Clone)]
pub struct SumberCsv {
    pub folder: PathBuf,
}

impl SumberKeuangan for SumberCsv {
    async fn baca(&self) -> Result<Option<BacaanKeuangan>, GalatKeuangan> {
        let mut isi = tokio::fs::read_dir(&self.folder).await.map_err(|e| {
            GalatKeuangan::Sumber(format!(
                "Folder KEUANGAN_CSV_DIR \"{}\" tidak bisa dibaca ({e}). Pastikan folder ada dan bisa dibaca backend.",
                self.folder.display()
            ))
        })?;
        let mut terbaru: Option<(String, PathBuf)> = None;
        while let Some(e) = isi
            .next_entry()
            .await
            .map_err(|e| GalatKeuangan::Sumber(e.to_string()))?
        {
            let nama = e.file_name().to_string_lossy().to_string();
            if nama.to_lowercase().ends_with(".csv")
                && terbaru.as_ref().is_none_or(|(n, _)| nama > *n)
            {
                terbaru = Some((nama, e.path()));
            }
        }
        let Some((nama, jalur)) = terbaru else {
            return Ok(None);
        };
        let meta = tokio::fs::metadata(&jalur)
            .await
            .map_err(|e| GalatKeuangan::Sumber(format!("{nama}: {e}")))?;
        if meta.len() > MAKS_BYTE {
            return Err(GalatKeuangan::Sumber(format!(
                "{nama} lebih dari {} MB. Pecah berkas atau hubungi Biro Keuangan.",
                MAKS_BYTE / 1024 / 1024
            )));
        }
        let mentah = tokio::fs::read(&jalur)
            .await
            .map_err(|e| GalatKeuangan::Sumber(format!("{nama}: {e}")))?;
        let teks = String::from_utf8(mentah).map_err(|_| {
            GalatKeuangan::Sumber(format!(
                "{nama} bukan UTF-8. Ekspor ulang CSV dengan penyandian UTF-8."
            ))
        })?;
        urai_csv(&nama, &teks).map(Some)
    }
}

/// Galat hanya bila judul kolom salah; baris rusak dicatat sebagai ditolak.
pub fn urai_csv(sumber: &str, teks: &str) -> Result<BacaanKeuangan, GalatKeuangan> {
    let teks = teks.strip_prefix('\u{feff}').unwrap_or(teks);
    let pemisah = match teks.lines().next() {
        Some(h) if h.contains(';') && !h.contains(',') => ';',
        _ => ',',
    };
    let mut baris = teks.lines().enumerate();
    let judul: Vec<String> = baris
        .next()
        .map(|(_, h)| h.split(pemisah).map(|c| c.trim().to_lowercase()).collect())
        .unwrap_or_default();
    let indeks = |k: &str| judul.iter().position(|c| c == k);
    let (Some(i_nim), Some(i_komp), Some(i_status)) =
        (indeks("nim"), indeks("komponen"), indeks("status"))
    else {
        return Err(GalatKeuangan::Sumber(format!(
            "{sumber}: baris judul harus memuat kolom nim, komponen, dan status. Perbaiki judul kolom lalu ekspor ulang."
        )));
    };
    let mut hasil = BacaanKeuangan {
        sumber: sumber.to_string(),
        ..Default::default()
    };
    for (i, teks) in baris {
        if teks.trim().is_empty() {
            continue;
        }
        let nomor = i + 1;
        let sel: Vec<&str> = teks.split(pemisah).map(str::trim).collect();
        let ambil = |k: usize| sel.get(k).copied().unwrap_or("");
        let (nim, komponen) = (ambil(i_nim), ambil(i_komp));
        let lunas = match ambil(i_status).to_lowercase().as_str() {
            "lunas" => true,
            "belum" | "belum_lunas" => false,
            _ => {
                hasil
                    .ditolak
                    .push((nomor, "status harus lunas atau belum".into()));
                continue;
            }
        };
        if nim.is_empty() || komponen.is_empty() {
            hasil
                .ditolak
                .push((nomor, "nim dan komponen wajib diisi".into()));
            continue;
        }
        hasil.baris.push(BarisPembayaran {
            nomor,
            nim: nim.to_string(),
            komponen: komponen.to_string(),
            lunas,
        });
    }
    Ok(hasil)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HasilImporKeuangan {
    pub sumber: Option<String>,
    pub dilunasi: u64,
    /// Sudah lunas atau berstatus `belum` di sumber: tidak ada yang berubah.
    pub tetap: u64,
    pub ditolak: Vec<(usize, String)>,
}

pub async fn impor<S: SumberKeuangan>(
    db: &PgPool,
    sumber: &S,
) -> Result<HasilImporKeuangan, GalatKeuangan> {
    let Some(bacaan) = sumber.baca().await? else {
        return Ok(HasilImporKeuangan::default());
    };
    let mut hasil = HasilImporKeuangan {
        sumber: Some(bacaan.sumber),
        ditolak: bacaan.ditolak,
        ..Default::default()
    };
    let mut tx = db.begin().await?;
    for b in bacaan.baris {
        let id: Option<sqlx::types::Uuid> = sqlx::query_scalar!(
            "SELECT t.id FROM tagihan t
             JOIN komponen_biaya k ON k.id = t.komponen_id
             JOIN berkas_immersion br ON br.id = t.berkas_id
             JOIN mahasiswa_siakad m ON m.id = br.mahasiswa_id
             WHERE m.nim = $1 AND k.nama = $2 FOR UPDATE OF t",
            b.nim,
            b.komponen
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(id) = id else {
            hasil.ditolak.push((
                b.nomor,
                format!(
                    "tidak ada tagihan \"{}\" untuk NIM {}; terbitkan tagihannya di modul Keuangan dulu",
                    b.komponen, b.nim
                ),
            ));
            continue;
        };
        if b.lunas && tandai_lunas(&mut tx, id, None).await? {
            hasil.dilunasi += 1;
        } else {
            hasil.tetap += 1;
        }
    }
    tx.commit().await?;
    Ok(hasil)
}

pub fn jalankan_berkala<S: SumberKeuangan + Send + Sync + 'static>(
    db: PgPool,
    sumber: S,
    jeda: Duration,
) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(jeda);
        loop {
            tick.tick().await;
            match impor(&db, &sumber).await {
                Ok(h) => {
                    if let Some(s) = &h.sumber {
                        tracing::info!(sumber = %s, dilunasi = h.dilunasi, tetap = h.tetap,
                            ditolak = h.ditolak.len(), "impor keuangan selesai");
                    }
                    for (n, a) in h.ditolak.iter().take(20) {
                        tracing::warn!(baris = n, alasan = %a, "baris keuangan ditolak");
                    }
                }
                Err(e) => tracing::error!(error = %e, "impor keuangan gagal"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urai_menerima_pemisah_dan_menolak_baris_rusak() {
        let h = urai_csv(
            "k.csv",
            "NIM;Komponen;Status\nM1;Asuransi;lunas\nM2;Asuransi;mungkin\n;X;lunas\n",
        )
        .unwrap();
        assert_eq!(h.baris.len(), 1);
        assert!(h.baris[0].lunas);
        assert_eq!(h.ditolak.len(), 2);
    }

    #[test]
    fn judul_salah_menggagalkan_seluruh_berkas() {
        assert!(urai_csv("k.csv", "a,b\n1,2\n").is_err());
    }
}
