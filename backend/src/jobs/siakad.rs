//! Impor cermin SIAKAD (M4). Satu-satunya jalan data akademik (IPK, SKS, semester, status aktif) masuk ke
//! portal; tidak ada formulir yang meminta data ini dari pengguna.
//!
//! `SiakadSource` adalah batas ke sistem luar: sekarang berkas CSV di folder terkonfigurasi (`SumberCsv`),
//! kelak bisa diganti API SIAKAD tanpa mengubah `impor`. Impor idempoten: dijalankan ulang dengan data yang
//! sama tidak mengubah apa pun selain `disinkronkan_pada`.
//!
//! Format CSV: baris pertama judul kolom `nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif`
//! (huruf besar-kecil bebas, urutan bebas, pemisah koma atau titik koma), ditambah `email` yang opsional (hanya
//! untuk mencocokkan login SSO pertama; bila kolomnya tidak ada, email yang tersimpan dipertahankan). IPK boleh
//! `3,75` atau `3.75`;
//! `status_aktif` boleh `true/false`, `1/0`, `aktif/nonaktif`. Mahasiswa yang tidak ada di berkas TIDAK
//! dihapus (Berkas merujuknya); ubah `status_aktif` di SIAKAD bila ia tidak lagi aktif.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    time::Duration,
};

use serde::Serialize;
use sqlx::{types::Uuid, PgPool};
use utoipa::ToSchema;

use crate::{auth::Peran, konteks::KonteksPermintaan};

const MAKS_BYTE: u64 = 20 * 1024 * 1024;
const MAKS_BARIS: usize = 100_000;
/// Paling banyak baris perubahan yang dirinci di hasil; jumlah seluruhnya tetap ada di `dibuat` dan `diperbarui`.
const MAKS_RINCIAN: usize = 100;
const KOLOM: [&str; 7] = [
    "nim",
    "nama",
    "kode_prodi",
    "semester",
    "ipk",
    "sks_lulus",
    "status_aktif",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarisSiakad {
    /// Nomor baris di sumber (1 = baris judul), untuk pesan galat.
    pub nomor: usize,
    pub nim: String,
    pub nama: String,
    pub kode_prodi: String,
    pub semester: i16,
    /// Desimal dengan titik, dua digit di belakang titik paling banyak (mis. `3.75`).
    pub ipk: String,
    pub sks_lulus: i16,
    pub status_aktif: bool,
    /// Huruf kecil; `None` bila kosong atau kolomnya tidak ada.
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BarisDitolak {
    pub nomor: usize,
    pub alasan: String,
}

#[derive(Debug, Default)]
pub struct BacaanSiakad {
    /// Nama sumber untuk log dan audit (mis. nama berkas).
    pub sumber: String,
    /// Sumber memuat kolom `email`. Bila tidak, email yang tersimpan tidak diubah.
    pub ada_email: bool,
    pub baris: Vec<BarisSiakad>,
    pub ditolak: Vec<BarisDitolak>,
}

#[derive(Debug, thiserror::Error)]
pub enum GalatImpor {
    #[error("{0}")]
    Sumber(String),
    #[error("basis data: {0}")]
    Db(#[from] sqlx::Error),
}

/// Batas ke SIAKAD. `Ok(None)` = belum ada data baru untuk dibaca (bukan galat).
pub trait SiakadSource {
    fn baca(&self) -> impl Future<Output = Result<Option<BacaanSiakad>, GalatImpor>> + Send;
}

/// Membaca berkas `.csv` dengan nama terurut terbesar di folder (konvensi: `siakad-2026-11-18.csv`).
#[derive(Debug, Clone)]
pub struct SumberCsv {
    pub folder: PathBuf,
}

impl SiakadSource for SumberCsv {
    async fn baca(&self) -> Result<Option<BacaanSiakad>, GalatImpor> {
        let mut isi = tokio::fs::read_dir(&self.folder).await.map_err(|e| {
            GalatImpor::Sumber(format!(
                "Folder SIAKAD_CSV_DIR \"{}\" tidak bisa dibaca ({e}). Pastikan folder ada dan bisa dibaca backend.",
                self.folder.display()
            ))
        })?;
        let mut terbaru: Option<(String, PathBuf)> = None;
        while let Some(e) = isi
            .next_entry()
            .await
            .map_err(|e| GalatImpor::Sumber(e.to_string()))?
        {
            let nama = e.file_name().to_string_lossy().to_string();
            if !nama.to_lowercase().ends_with(".csv") {
                continue;
            }
            if terbaru.as_ref().is_none_or(|(n, _)| nama > *n) {
                terbaru = Some((nama, e.path()));
            }
        }
        let Some((nama, jalur)) = terbaru else {
            return Ok(None);
        };
        let meta = tokio::fs::metadata(&jalur)
            .await
            .map_err(|e| GalatImpor::Sumber(format!("{nama}: {e}")))?;
        if meta.len() > MAKS_BYTE {
            return Err(GalatImpor::Sumber(format!(
                "{nama} lebih dari {} MB. Pecah berkas atau hubungi BAA.",
                MAKS_BYTE / 1024 / 1024
            )));
        }
        let mentah = tokio::fs::read(&jalur)
            .await
            .map_err(|e| GalatImpor::Sumber(format!("{nama}: {e}")))?;
        let teks = String::from_utf8(mentah).map_err(|_| {
            GalatImpor::Sumber(format!(
                "{nama} bukan UTF-8. Ekspor ulang CSV dengan penyandian UTF-8."
            ))
        })?;
        urai_csv(&nama, &teks).map(Some)
    }
}

/// Mengurai isi CSV menjadi baris sah dan baris ditolak (dengan alasan per baris). Galat hanya bila judul
/// kolom salah, karena itu berarti seluruh berkas tidak bisa dipercaya.
pub fn urai_csv(sumber: &str, teks: &str) -> Result<BacaanSiakad, GalatImpor> {
    let teks = teks.strip_prefix('\u{feff}').unwrap_or(teks);
    let pemisah = match teks.lines().next() {
        Some(h) if h.contains(';') && !h.contains(',') => b';',
        _ => b',',
    };
    let mut pembaca = csv::ReaderBuilder::new()
        .delimiter(pemisah)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(teks.as_bytes());
    let judul: Vec<String> = pembaca
        .headers()
        .map_err(|e| GalatImpor::Sumber(format!("{sumber}: judul kolom tidak terbaca ({e})")))?
        .iter()
        .map(|h| h.to_lowercase())
        .collect();
    let kurang: Vec<&str> = KOLOM
        .iter()
        .copied()
        .filter(|k| !judul.iter().any(|h| h == k))
        .collect();
    if !kurang.is_empty() {
        return Err(GalatImpor::Sumber(format!(
            "{sumber}: kolom {} tidak ada di baris judul. Judul yang dibutuhkan: {}.",
            kurang.join(", "),
            KOLOM.join(",")
        )));
    }
    let indeks = |k: &str| judul.iter().position(|h| h == k).unwrap_or(0);
    let (i_nim, i_nama, i_prodi, i_sem, i_ipk, i_sks, i_aktif) = (
        indeks("nim"),
        indeks("nama"),
        indeks("kode_prodi"),
        indeks("semester"),
        indeks("ipk"),
        indeks("sks_lulus"),
        indeks("status_aktif"),
    );

    let i_email = judul.iter().position(|h| h == "email");

    let mut hasil = BacaanSiakad {
        sumber: sumber.to_string(),
        ada_email: i_email.is_some(),
        ..Default::default()
    };
    let mut terlihat: HashSet<String> = HashSet::new();
    for (n, rekaman) in pembaca.records().enumerate() {
        let nomor = n + 2;
        if hasil.baris.len() + hasil.ditolak.len() >= MAKS_BARIS {
            return Err(GalatImpor::Sumber(format!(
                "{sumber} lebih dari {MAKS_BARIS} baris. Pecah berkas atau hubungi BAA."
            )));
        }
        let rekaman = match rekaman {
            Ok(r) => r,
            Err(e) => {
                hasil.ditolak.push(BarisDitolak {
                    nomor,
                    alasan: format!("baris tidak terbaca ({e})"),
                });
                continue;
            }
        };
        if rekaman.iter().all(str::is_empty) {
            continue;
        }
        let ambil = |i: usize| rekaman.get(i).unwrap_or("").to_string();
        match urai_baris(
            nomor,
            ambil(i_nim),
            ambil(i_nama),
            ambil(i_prodi),
            &ambil(i_sem),
            &ambil(i_ipk),
            &ambil(i_sks),
            &ambil(i_aktif),
        )
        .and_then(|b| {
            let email = i_email.map(ambil).unwrap_or_default().to_lowercase();
            if email.is_empty() {
                Ok(b)
            } else if email.len() <= 254
                && email.contains('@')
                && !email.chars().any(char::is_whitespace)
            {
                Ok(BarisSiakad {
                    email: Some(email),
                    ..b
                })
            } else {
                Err(format!("email \"{email}\" tidak sah"))
            }
        }) {
            Ok(b) if !terlihat.insert(b.nim.clone()) => hasil.ditolak.push(BarisDitolak {
                nomor,
                alasan: format!("NIM {} muncul lebih dari sekali di berkas ini", b.nim),
            }),
            Ok(b) => hasil.baris.push(b),
            Err(alasan) => hasil.ditolak.push(BarisDitolak { nomor, alasan }),
        }
    }
    Ok(hasil)
}

#[allow(clippy::too_many_arguments)]
fn urai_baris(
    nomor: usize,
    nim: String,
    nama: String,
    kode_prodi: String,
    semester: &str,
    ipk: &str,
    sks: &str,
    aktif: &str,
) -> Result<BarisSiakad, String> {
    let mut masalah: Vec<String> = Vec::new();
    if nim.is_empty()
        || nim.len() > 30
        || !nim
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        masalah.push(format!(
            "NIM \"{nim}\" tidak sah (huruf, angka, titik, garis; maksimal 30 karakter)"
        ));
    }
    if nama.is_empty() || nama.chars().count() > 200 {
        masalah.push("nama kosong atau lebih dari 200 karakter".into());
    }
    if kode_prodi.is_empty() {
        masalah.push("kode_prodi kosong".into());
    }
    let semester_n = match semester.parse::<i16>() {
        Ok(v) if v >= 1 => v,
        _ => {
            masalah.push(format!(
                "semester \"{semester}\" harus bilangan bulat minimal 1"
            ));
            0
        }
    };
    let sks_n = match sks.parse::<i16>() {
        Ok(v) if v >= 0 => v,
        _ => {
            masalah.push(format!(
                "sks_lulus \"{sks}\" harus bilangan bulat minimal 0"
            ));
            0
        }
    };
    let ipk_norm = ipk.replace(',', ".");
    let ipk_ok = ipk_norm
        .parse::<f64>()
        .is_ok_and(|v| (0.0..=4.0).contains(&v))
        && ipk_norm.split_once('.').is_none_or(|(_, d)| d.len() <= 2)
        && ipk_norm.chars().all(|c| c.is_ascii_digit() || c == '.');
    if !ipk_ok {
        masalah.push(format!(
            "IPK \"{ipk}\" harus antara 0 dan 4 dengan paling banyak 2 desimal (contoh 3,75)"
        ));
    }
    let status_aktif = match aktif.to_lowercase().as_str() {
        "true" | "1" | "aktif" | "ya" => true,
        "false" | "0" | "nonaktif" | "tidak" => false,
        _ => {
            masalah.push(format!(
                "status_aktif \"{aktif}\" harus true/false, 1/0, atau aktif/nonaktif"
            ));
            false
        }
    };
    if !masalah.is_empty() {
        return Err(masalah.join("; "));
    }
    Ok(BarisSiakad {
        nomor,
        nim,
        nama,
        kode_prodi,
        semester: semester_n,
        ipk: ipk_norm,
        sks_lulus: sks_n,
        status_aktif,
        email: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisPerubahan {
    Baru,
    Diperbarui,
}

/// Satu mahasiswa yang berubah. Sengaja hanya nama kolom, tanpa nilainya: pratinjau tidak menampilkan IPK atau SKS.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct PerubahanBaris {
    pub nim: String,
    pub nama: String,
    pub jenis: JenisPerubahan,
    /// Kolom yang berubah; kosong untuk mahasiswa baru.
    pub kolom: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct HasilImpor {
    /// Nama sumber yang dibaca; `None` bila belum ada berkas.
    pub sumber: Option<String>,
    pub dibuat: u64,
    pub diperbarui: u64,
    pub tetap: u64,
    pub ditolak: Vec<BarisDitolak>,
    /// Paling banyak 100 perubahan pertama.
    pub perubahan: Vec<PerubahanBaris>,
}

struct Ada {
    nama: String,
    prodi_id: Uuid,
    semester: i16,
    ipk: String,
    sks_lulus: i16,
    status_aktif: bool,
    email: Option<String>,
}

/// Siapa yang menjalankan impor. Job harian tidak punya pelaku; unggahan lewat layar mencatat orangnya.
pub struct Pemicu {
    pub konteks: KonteksPermintaan,
    /// Terisi untuk unggahan lewat layar: impor selalu dicatat di audit, juga bila tidak ada yang berubah.
    pub peran: Option<Peran>,
    /// `false` = pratinjau: semua dijalankan lalu dibatalkan.
    pub terapkan: bool,
}

/// Impor oleh job harian.
pub async fn impor<S: SiakadSource>(db: &PgPool, sumber: &S) -> Result<HasilImpor, GalatImpor> {
    let pemicu = Pemicu {
        konteks: super::konteks_job("sinkron-siakad"),
        peran: None,
        terapkan: true,
    };
    impor_oleh(db, sumber, pemicu).await
}

/// Menerapkan satu bacaan ke `mahasiswa_siakad` dalam satu transaksi. Baris tak sah (termasuk kode prodi yang
/// tidak dikenal) dilaporkan dan dilewati; baris sah tetap masuk. `pengguna_id` tidak pernah disentuh.
pub async fn impor_oleh<S: SiakadSource>(
    db: &PgPool,
    sumber: &S,
    pemicu: Pemicu,
) -> Result<HasilImpor, GalatImpor> {
    let Some(bacaan) = sumber.baca().await? else {
        return Ok(HasilImpor::default());
    };
    let mut hasil = HasilImpor {
        sumber: Some(bacaan.sumber.clone()),
        ditolak: bacaan.ditolak,
        ..Default::default()
    };

    let mut tx = db.begin().await?;
    // Satu impor pada satu waktu, juga bila ada beberapa instance backend.
    sqlx::query!("SELECT pg_advisory_xact_lock(7305101)")
        .execute(&mut *tx)
        .await?;

    let prodi: HashMap<String, Uuid> = sqlx::query!("SELECT id, kode FROM prodi")
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|r| (r.kode, r.id))
        .collect();
    let nims: Vec<String> = bacaan.baris.iter().map(|b| b.nim.clone()).collect();
    let ada: HashMap<String, Ada> = sqlx::query!(
        r#"SELECT nim, nama, prodi_id, semester, ipk::text AS "ipk!", sks_lulus, status_aktif, email
           FROM mahasiswa_siakad WHERE nim = ANY($1)"#,
        &nims
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|r| {
        (
            r.nim,
            Ada {
                nama: r.nama,
                prodi_id: r.prodi_id,
                semester: r.semester,
                ipk: r.ipk,
                sks_lulus: r.sks_lulus,
                status_aktif: r.status_aktif,
                email: r.email,
            },
        )
    })
    .collect();

    let mut tak_berubah: Vec<String> = Vec::new();
    for b in &bacaan.baris {
        let Some(&prodi_id) = prodi.get(&b.kode_prodi) else {
            hasil.ditolak.push(BarisDitolak {
                nomor: b.nomor,
                alasan: format!(
                    "kode_prodi \"{}\" tidak dikenal. Daftarkan prodi di portal atau perbaiki kodenya",
                    b.kode_prodi
                ),
            });
            continue;
        };
        let lama = ada.get(&b.nim);
        let berubah: Vec<String> = lama.map_or_else(Vec::new, |a| {
            [
                ("nama", a.nama != b.nama),
                ("prodi", a.prodi_id != prodi_id),
                ("semester", a.semester != b.semester),
                (
                    "ipk",
                    a.ipk.parse::<f64>().ok() != b.ipk.parse::<f64>().ok(),
                ),
                ("sks_lulus", a.sks_lulus != b.sks_lulus),
                ("status_aktif", a.status_aktif != b.status_aktif),
                ("email", bacaan.ada_email && a.email != b.email),
            ]
            .into_iter()
            .filter(|(_, beda)| *beda)
            .map(|(k, _)| k.to_string())
            .collect()
        });
        if lama.is_some() && berubah.is_empty() {
            tak_berubah.push(b.nim.clone());
            hasil.tetap += 1;
            continue;
        }
        sqlx::query!(
            "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, email)
             VALUES ($1, $2, $3, $4, $5::text::numeric, $6, $7, $8)
             ON CONFLICT (nim) DO UPDATE SET
                nama = EXCLUDED.nama, prodi_id = EXCLUDED.prodi_id, semester = EXCLUDED.semester,
                ipk = EXCLUDED.ipk, sks_lulus = EXCLUDED.sks_lulus, status_aktif = EXCLUDED.status_aktif,
                email = CASE WHEN $9 THEN EXCLUDED.email ELSE mahasiswa_siakad.email END,
                disinkronkan_pada = now()",
            b.nim,
            b.nama,
            prodi_id,
            b.semester,
            b.ipk,
            b.sks_lulus,
            b.status_aktif,
            b.email,
            bacaan.ada_email
        )
        .execute(&mut *tx)
        .await?;
        let jenis = if lama.is_some() {
            hasil.diperbarui += 1;
            JenisPerubahan::Diperbarui
        } else {
            hasil.dibuat += 1;
            JenisPerubahan::Baru
        };
        if hasil.perubahan.len() < MAKS_RINCIAN {
            hasil.perubahan.push(PerubahanBaris {
                nim: b.nim.clone(),
                nama: b.nama.clone(),
                jenis,
                kolom: berubah,
            });
        }
    }
    if !tak_berubah.is_empty() {
        sqlx::query!(
            "UPDATE mahasiswa_siakad SET disinkronkan_pada = now() WHERE nim = ANY($1)",
            &tak_berubah
        )
        .execute(&mut *tx)
        .await?;
    }

    hasil.ditolak.sort_by_key(|d| d.nomor);
    if !pemicu.terapkan {
        tx.rollback().await?;
        return Ok(hasil);
    }
    if pemicu.peran.is_some() || hasil.dibuat + hasil.diperbarui > 0 || !hasil.ditolak.is_empty() {
        let ringkas = serde_json::json!({
            "sumber": hasil.sumber,
            "dibuat": hasil.dibuat,
            "diperbarui": hasil.diperbarui,
            "tetap": hasil.tetap,
            "ditolak": hasil.ditolak.len(),
        });
        crate::audit::catat(
            &mut tx,
            &pemicu.konteks,
            crate::audit::Entri {
                aksi: "sinkron_siakad",
                entitas: "mahasiswa_siakad",
                entitas_id: None,
                peran: pemicu.peran,
                nilai_lama: None,
                nilai_baru: Some(ringkas),
                alasan: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(hasil)
}

/// Menjalankan impor sekali saat mulai lalu tiap `jeda` (harian). Galat dicatat dan tidak menghentikan
/// penjadwal; baris yang ditolak dicatat sebagai peringatan agar BAA bisa memperbaiki berkasnya.
pub fn jalankan_berkala<S: SiakadSource + Send + Sync + 'static>(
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
                        tracing::info!(
                            sumber = %s, dibuat = h.dibuat, diperbarui = h.diperbarui,
                            tetap = h.tetap, ditolak = h.ditolak.len(), "impor SIAKAD selesai"
                        );
                    }
                    for d in h.ditolak.iter().take(20) {
                        tracing::warn!(baris = d.nomor, alasan = %d.alasan, "baris SIAKAD ditolak");
                    }
                }
                Err(e) => tracing::error!(error = %e, "impor SIAKAD gagal"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUDUL: &str = "nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif";

    #[test]
    fn baris_sah_dan_tidak_sah_dipisah() {
        let teks = format!(
            "{JUDUL}\n2201,Ani,TI,5,\"3,75\",100,aktif\n2202,Budi,TI,5,4.5,100,true\n2203,Cici,TI,0,3.0,x,?\n"
        );
        let b = urai_csv("a.csv", &teks).unwrap();
        assert_eq!(b.baris.len(), 1);
        assert_eq!(b.baris[0].ipk, "3.75");
        assert!(b.baris[0].status_aktif);
        assert_eq!(b.ditolak.len(), 2);
        assert_eq!(b.ditolak[0].nomor, 3);
        assert!(b.ditolak[0].alasan.contains("IPK"));
        assert!(
            b.ditolak[1].alasan.contains("semester") && b.ditolak[1].alasan.contains("sks_lulus")
        );
    }

    #[test]
    fn titik_koma_bom_urutan_kolom_dan_huruf_besar() {
        let teks = "\u{feff}NIM;Nama;IPK;SKS_Lulus;Semester;Kode_Prodi;Status_Aktif\n2201;Ani;3,5;90;4;MJ;1\n";
        let b = urai_csv("a.csv", teks).unwrap();
        assert_eq!(b.baris.len(), 1);
        assert_eq!(b.baris[0].kode_prodi, "MJ");
        assert_eq!(b.baris[0].sks_lulus, 90);
    }

    #[test]
    fn judul_kurang_menolak_seluruh_berkas_dan_menyebut_kolomnya() {
        let e = urai_csv("a.csv", "nim,nama\n1,A\n")
            .unwrap_err()
            .to_string();
        assert!(e.contains("kode_prodi") && e.contains("ipk"), "{e}");
    }

    #[test]
    fn nim_ganda_dan_ipk_tiga_desimal_ditolak() {
        let teks = format!("{JUDUL}\n1,A,TI,1,3.5,0,1\n1,B,TI,1,3.5,0,1\n2,C,TI,1,3.123,0,1\n");
        let b = urai_csv("a.csv", &teks).unwrap();
        assert_eq!(b.baris.len(), 1);
        assert!(b.ditolak[0].alasan.contains("lebih dari sekali"));
        assert!(b.ditolak[1].alasan.contains("2 desimal"));
    }
}
