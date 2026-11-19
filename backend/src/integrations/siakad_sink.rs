//! Batas keluar ke SIAKAD (posting nilai rekognisi). Nilai hanya lahir di modul Asesmen lalu dikirim SATU kali oleh BAA;
//! SIAKAD tidak pernah menjadi tempat mengetik nilai di portal ini. Implementasi awal `EksporBerkas` menulis satu CSV
//! per mahasiswa ke folder terkonfigurasi untuk diunggah BAA; API SIAKAD kelak cukup menjadi implementasi lain dari
//! `SiakadSink`, tanpa mengubah modul Asesmen. Nama berkas deterministik, jadi mengirim ulang menimpa berkas yang sama.

use std::{future::Future, path::PathBuf, pin::Pin};

pub type HasilSink<'a> = Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq)]
pub struct BarisPaket {
    pub kode_mk: String,
    pub nama_mk: String,
    pub sks: i16,
    pub nilai_huruf: String,
    pub bobot_mutu: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaketRekognisi {
    pub nim: String,
    pub periode: String,
    pub nilai_akhir: f64,
    /// 1 untuk posting pertama; naik satu untuk tiap Koreksi Nilai yang disetujui.
    pub versi: i32,
    pub baris: Vec<BarisPaket>,
}

pub trait SiakadSink: Send + Sync {
    /// Mengirim satu paket rekognisi. Mengembalikan referensi (mis. nama berkas) yang disimpan bersama rekognisi.
    /// Galat berupa teks tanpa data pribadi.
    fn kirim<'a>(&'a self, paket: &'a PaketRekognisi) -> HasilSink<'a>;
}

/// Dipakai selama `SIAKAD_EKSPOR_DIR` kosong: posting dijawab 503 dengan petunjuk.
pub struct SinkTidakDikonfigurasi;

impl SiakadSink for SinkTidakDikonfigurasi {
    fn kirim<'a>(&'a self, _: &'a PaketRekognisi) -> HasilSink<'a> {
        Box::pin(async {
            Err("Ekspor ke SIAKAD belum dikonfigurasi. Isi SIAKAD_EKSPOR_DIR dengan folder tujuan berkas rekognisi, lalu coba lagi.".into())
        })
    }
}

pub struct EksporBerkas {
    pub folder: PathBuf,
}

fn aman(teks: &str) -> String {
    teks.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Sel CSV: tanda kutip bila memuat pemisah, kutip, atau baris baru; sel yang diawali rumus dinetralkan agar tidak
/// dieksekusi saat dibuka di spreadsheet.
fn sel(teks: &str) -> String {
    let t = if teks.starts_with(['=', '+', '-', '@']) {
        format!("'{teks}")
    } else {
        teks.to_string()
    };
    if t.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t
    }
}

pub fn isi_csv(p: &PaketRekognisi) -> String {
    let mut s = String::from("nim,kode_mk,nama_mk,sks,nilai_huruf,bobot_mutu\n");
    for b in &p.baris {
        s.push_str(&format!(
            "{},{},{},{},{},{}\n",
            sel(&p.nim),
            sel(&b.kode_mk),
            sel(&b.nama_mk),
            b.sks,
            sel(&b.nilai_huruf),
            format!("{:.2}", b.bobot_mutu).replace('.', ",")
        ));
    }
    s
}

impl SiakadSink for EksporBerkas {
    fn kirim<'a>(&'a self, paket: &'a PaketRekognisi) -> HasilSink<'a> {
        Box::pin(async move {
            // Versi 1 memakai nama lama; tiap Koreksi Nilai menulis berkas sendiri agar berkas sebelumnya tidak tertimpa.
            let akhiran = if paket.versi > 1 {
                format!("-koreksi{}", paket.versi)
            } else {
                String::new()
            };
            let nama = format!(
                "rekognisi-{}-{}{akhiran}.csv",
                aman(&paket.periode),
                aman(&paket.nim)
            );
            tokio::fs::create_dir_all(&self.folder)
                .await
                .map_err(|e| format!("Folder ekspor SIAKAD tidak dapat dibuat ({e}). Periksa SIAKAD_EKSPOR_DIR dan izin tulisnya."))?;
            // Tulis ke berkas sementara lalu ganti nama, supaya BAA tidak pernah mengambil berkas setengah jadi.
            let akhir = self.folder.join(&nama);
            let sementara = self.folder.join(format!(".{nama}.tmp"));
            tokio::fs::write(&sementara, isi_csv(paket))
                .await
                .map_err(|e| format!("Berkas ekspor SIAKAD tidak dapat ditulis ({e}). Periksa izin tulis folder ekspor."))?;
            tokio::fs::rename(&sementara, &akhir)
                .await
                .map_err(|e| format!("Berkas ekspor SIAKAD tidak dapat diselesaikan ({e})."))?;
            Ok(nama)
        })
    }
}

/// Galat untuk pengguna saat pengiriman ke SIAKAD gagal. Rincian teknis (jalur folder, galat sistem berkas) hanya
/// masuk log server, tidak ke respons.
pub fn galat_pengiriman() -> crate::error::GalatApi {
    crate::error::GalatApi::LayananLuarGagal(
        "Pengiriman ke SIAKAD gagal, jadi tidak ada yang berubah. Minta Biro IT memeriksa folder ekspor SIAKAD (SIAKAD_EKSPOR_DIR) dan izin tulisnya, lalu ulangi aksinya.".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_menetralkan_rumus_dan_mengutip_pemisah() {
        let p = PaketRekognisi {
            nim: "M1".into(),
            periode: "P".into(),
            nilai_akhir: 80.0,
            versi: 1,
            baris: vec![BarisPaket {
                kode_mk: "=CMD".into(),
                nama_mk: "Magang, Industri".into(),
                sks: 4,
                nilai_huruf: "A-".into(),
                bobot_mutu: 3.7,
            }],
        };
        let c = isi_csv(&p);
        assert!(c.contains("'=CMD"), "{c}");
        assert!(c.contains("\"Magang, Industri\""), "{c}");
        assert!(c.contains(",3,70"), "{c}");
    }
}
