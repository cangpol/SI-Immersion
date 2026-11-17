//! Kecocokan sederhana dan TRANSPARAN antara mahasiswa dan lowongan: tumpang tindih kata kunci, bukan model
//! pembelajaran mesin. Setiap skor bisa dijelaskan dengan daftar istilah yang cocok, dan keputusan tetap
//! di tangan Staf Biro.
//!
//! Dua komponen:
//!  1. minat dan motivasi mahasiswa  <->  judul, kompetensi, dan deskripsi lowongan (maks. 70 poin)
//!  2. CPL prodi mahasiswa           <->  judul, kompetensi, dan deskripsi lowongan (maks. 30 poin)
//!
//! Ditambah bonus kecil bila mahasiswa sendiri memilih lowongan itu sebagai preferensi (10/6/3 untuk urutan 1/2/3).

use std::collections::BTreeSet;

/// Poin komponen 1 yang dianggap "cocok penuh" (skor komponen jenuh di sini).
const JENUH_MINAT: f64 = 12.0;
/// Poin komponen 2 yang dianggap "cocok penuh".
const JENUH_CPL: f64 = 8.0;
const MAKS_ISTILAH: usize = 8;

const KATA_UMUM: &[&str] = &[
    "yang",
    "dan",
    "dengan",
    "untuk",
    "dari",
    "pada",
    "atau",
    "ini",
    "itu",
    "dalam",
    "akan",
    "agar",
    "serta",
    "oleh",
    "saya",
    "ingin",
    "dapat",
    "bisa",
    "juga",
    "sebagai",
    "adalah",
    "karena",
    "para",
    "bagi",
    "kepada",
    "lebih",
    "the",
    "and",
    "for",
    "with",
    "from",
    "that",
    "this",
    "are",
    "will",
    "can",
    "have",
    "has",
    "mampu",
    "melakukan",
    "mahasiswa",
    "lulusan",
];

/// Kata kunci unik dari sebuah teks: huruf kecil, minimal 3 karakter, bukan angka murni, bukan kata umum.
pub fn kata_kunci(teks: &str) -> BTreeSet<String> {
    teks.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|k| k.chars().count() >= 3)
        .filter(|k| !k.chars().all(|c| c.is_ascii_digit()))
        .filter(|k| !KATA_UMUM.contains(k))
        .map(str::to_string)
        .collect()
}

pub struct Mahasiswa<'a> {
    pub minat: &'a str,
    pub motivasi: &'a str,
    /// Deskripsi CPL prodi mahasiswa.
    pub cpl: &'a [String],
}

pub struct Lowongan<'a> {
    pub judul: &'a str,
    pub deskripsi: Option<&'a str>,
    pub kompetensi: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Hasil {
    /// 0 sampai 100.
    pub skor: u8,
    /// Istilah minat/motivasi mahasiswa yang muncul di lowongan.
    pub istilah_minat: Vec<String>,
    /// Istilah CPL prodi yang muncul di lowongan.
    pub istilah_cpl: Vec<String>,
}

fn bonus_pilihan(urutan: Option<i16>) -> f64 {
    match urutan {
        Some(1) => 10.0,
        Some(2) => 6.0,
        Some(3) => 3.0,
        _ => 0.0,
    }
}

pub fn nilai(m: &Mahasiswa<'_>, l: &Lowongan<'_>, urutan_pilihan: Option<i16>) -> Hasil {
    let penting: BTreeSet<String> = kata_kunci(l.judul)
        .into_iter()
        .chain(kata_kunci(l.kompetensi.unwrap_or("")))
        .collect();
    let semua: BTreeSet<String> = penting
        .iter()
        .cloned()
        .chain(kata_kunci(l.deskripsi.unwrap_or("")))
        .collect();
    // Bobot sisi lowongan: istilah di judul atau kompetensi 3, hanya di deskripsi 1.
    let bobot_lowongan = |t: &str| if penting.contains(t) { 3.0 } else { 1.0 };

    let minat = kata_kunci(m.minat);
    let motivasi = kata_kunci(m.motivasi);
    let mut poin_minat = 0.0;
    let mut istilah_minat = Vec::new();
    for t in minat.union(&motivasi) {
        if semua.contains(t) {
            let bobot_mahasiswa = if minat.contains(t) { 2.0 } else { 1.0 };
            poin_minat += bobot_mahasiswa * bobot_lowongan(t);
            istilah_minat.push(t.clone());
        }
    }

    let cpl: BTreeSet<String> = m.cpl.iter().flat_map(|c| kata_kunci(c)).collect();
    let mut poin_cpl = 0.0;
    let mut istilah_cpl = Vec::new();
    for t in &cpl {
        if semua.contains(t) {
            poin_cpl += bobot_lowongan(t);
            istilah_cpl.push(t.clone());
        }
    }

    let skor = 70.0 * (poin_minat / JENUH_MINAT).min(1.0)
        + 30.0 * (poin_cpl / JENUH_CPL).min(1.0)
        + bonus_pilihan(urutan_pilihan);
    istilah_minat.truncate(MAKS_ISTILAH);
    istilah_cpl.truncate(MAKS_ISTILAH);
    Hasil {
        skor: skor.round().min(100.0) as u8,
        istilah_minat,
        istilah_cpl,
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    fn mhs<'a>(minat: &'a str, motivasi: &'a str, cpl: &'a [String]) -> Mahasiswa<'a> {
        Mahasiswa {
            minat,
            motivasi,
            cpl,
        }
    }
    fn low<'a>(judul: &'a str, deskripsi: &'a str, kompetensi: &'a str) -> Lowongan<'a> {
        Lowongan {
            judul,
            deskripsi: Some(deskripsi),
            kompetensi: Some(kompetensi),
        }
    }

    #[test]
    fn kata_kunci_membuang_kata_umum_angka_dan_kata_pendek() {
        let k = kata_kunci("Saya ingin belajar Python, SQL & 2026 untuk data di industri!");
        assert_eq!(
            k.into_iter().collect::<Vec<_>>(),
            vec!["belajar", "data", "industri", "python", "sql"]
        );
    }

    #[test]
    fn cocok_penuh_mendapat_skor_komponen_minat_penuh() {
        let h = nilai(
            &mhs("analisis data python", "", &[]),
            &low("Analis Data", "", "Python, SQL"),
            None,
        );
        // data (2x3) + python (2x3) = 12 poin = jenuh; "analisis" != "analis" (tanpa stemming, sengaja sederhana)
        assert_eq!(h.skor, 70);
        assert_eq!(h.istilah_minat, vec!["data", "python"]);
        assert!(h.istilah_cpl.is_empty());
    }

    #[test]
    fn tanpa_tumpang_tindih_skornya_nol_dan_pilihan_mahasiswa_hanya_bonus() {
        let m = mhs("desain grafis", "", &[]);
        let l = low("Analis Data", "Mengolah data penjualan", "Python");
        assert_eq!(nilai(&m, &l, None).skor, 0);
        assert_eq!(nilai(&m, &l, Some(1)).skor, 10);
        assert_eq!(nilai(&m, &l, Some(2)).skor, 6);
        assert_eq!(nilai(&m, &l, Some(3)).skor, 3);
    }

    #[test]
    fn cpl_prodi_menambah_skor_dan_istilahnya_dilaporkan_terpisah() {
        let cpl = vec!["Mampu menerapkan pemrograman dan basis data".to_string()];
        let h = nilai(
            &mhs("", "", &cpl),
            &low("Pengembang Aplikasi", "Membangun basis data", "pemrograman"),
            None,
        );
        // pemrograman (kompetensi, 3) + basis (deskripsi, 1) + data (deskripsi, 1) = 5 dari 8
        assert_eq!(h.istilah_cpl, vec!["basis", "data", "pemrograman"]);
        assert_eq!(h.skor, 19); // 30 * 5/8 = 18,75
        assert!(h.istilah_minat.is_empty());
    }

    #[test]
    fn skor_dibatasi_100_dan_istilah_dipotong() {
        let teks = "alfa beta gamma delta epsilon zeta theta iota kappa lambda";
        let cpl = vec![teks.to_string()];
        let h = nilai(&mhs(teks, teks, &cpl), &low(teks, teks, teks), Some(1));
        assert_eq!(h.skor, 100);
        assert_eq!(h.istilah_minat.len(), 8);
        assert_eq!(h.istilah_cpl.len(), 8);
    }

    #[test]
    fn minat_lebih_berbobot_daripada_motivasi() {
        let l = low("Analis Data", "", "");
        let dari_minat = nilai(&mhs("data", "", &[]), &l, None).skor;
        let dari_motivasi = nilai(&mhs("", "data", &[]), &l, None).skor;
        assert!(
            dari_minat > dari_motivasi,
            "{dari_minat} vs {dari_motivasi}"
        );
    }
}
