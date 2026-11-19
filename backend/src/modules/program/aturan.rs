//! Isi Aturan Skema dan validasinya. Satu bentuk tertulis (bukan JSON bebas) supaya yang tersimpan adalah
//! yang benar-benar diperiksa mesin: kunci syarat eligibilitas di sini sama dengan yang dibaca
//! `workflow::prasyarat`, yang menolak (gagal tertutup) kunci yang tidak dikenalnya.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;

use crate::error::GalatApi;

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SyaratEligibilitas {
    /// 0 sampai 4. Ditulis dengan titik di JSON, ditampilkan dengan koma.
    pub ipk_minimum: Option<f64>,
    pub sks_lulus_minimum: Option<i32>,
    pub semester_minimum: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Frekuensi {
    Mingguan,
    DuaMingguan,
    Bulanan,
    Sekali,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JenisLaporan {
    pub nama: String,
    pub frekuensi: Frekuensi,
}

/// Siapa yang mengisi skor komponen rubrik (M8). Satu komponen, satu penilai.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PenilaiKomponen {
    /// Dosen Pembimbing berkas (bawaan, supaya aturan lama tetap sah).
    #[default]
    Dosen,
    /// Mentor Mitra pada penempatan aktif.
    Mentor,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct KomponenRubrik {
    pub nama: String,
    /// Persen. Seluruh komponen harus berjumlah 100.
    pub bobot: f64,
    /// Pengisi skor komponen ini; bawaan Dosen Pembimbing.
    #[serde(default)]
    pub penilai: PenilaiKomponen,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct IsiAturan {
    #[serde(default)]
    pub syarat_eligibilitas: SyaratEligibilitas,
    /// Jenis dokumen yang wajib diunggah saat mengajukan, mis. `cv`, `portofolio`.
    #[serde(default)]
    pub dokumen_wajib: Vec<String>,
    #[serde(default)]
    pub templat_la: Option<String>,
    #[serde(default)]
    pub jenis_laporan: Vec<JenisLaporan>,
    /// Kosong selama masih disusun; bila diisi, bobotnya harus berjumlah 100.
    #[serde(default)]
    pub rubrik: Vec<KomponenRubrik>,
}

const MAKS_LA: usize = 20_000;

fn nama_sah(n: &str) -> bool {
    let n = n.trim();
    !n.is_empty() && n.chars().count() <= 100
}

fn jenis_dokumen_sah(j: &str) -> bool {
    !j.is_empty()
        && j.len() <= 50
        && j.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Kolom-kolom `aturan_skema` yang menyimpan isi aturan.
pub struct Kolom {
    pub syarat_eligibilitas: Value,
    pub dokumen_wajib: Value,
    pub templat_la: Option<String>,
    pub jenis_laporan: Value,
    pub rubrik: Value,
}

impl IsiAturan {
    /// Memeriksa isi dan mengumpulkan SEMUA masalah sekaligus, agar pengisi tidak memperbaiki satu per satu.
    pub fn periksa(&self) -> Result<(), GalatApi> {
        let mut masalah: Vec<String> = Vec::new();
        let s = &self.syarat_eligibilitas;
        if let Some(i) = s.ipk_minimum {
            if i.is_nan() || !(0.0..=4.0).contains(&i) {
                masalah.push("IPK minimum harus antara 0 dan 4 (contoh 2,75)".into());
            }
        }
        if s.sks_lulus_minimum.is_some_and(|v| v < 0) {
            masalah.push("SKS lulus minimum tidak boleh negatif".into());
        }
        if s.semester_minimum.is_some_and(|v| v < 1) {
            masalah.push("semester minimum minimal 1".into());
        }

        let mut dokumen_terlihat: Vec<&str> = Vec::new();
        for d in &self.dokumen_wajib {
            if !jenis_dokumen_sah(d) {
                masalah.push(format!(
                    "jenis dokumen \"{d}\" tidak sah: pakai huruf kecil, angka, dan garis bawah (contoh: proposal_usaha)"
                ));
            } else if dokumen_terlihat.contains(&d.as_str()) {
                masalah.push(format!("jenis dokumen \"{d}\" tertulis dua kali"));
            } else {
                dokumen_terlihat.push(d);
            }
        }

        if self
            .templat_la
            .as_ref()
            .is_some_and(|t| t.chars().count() > MAKS_LA)
        {
            masalah.push(format!(
                "templat LA terlalu panjang (maksimal {MAKS_LA} karakter)"
            ));
        }

        for l in &self.jenis_laporan {
            if !nama_sah(&l.nama) {
                masalah.push("nama jenis laporan wajib diisi (maksimal 100 karakter)".into());
            }
        }

        if !self.rubrik.is_empty() {
            let mut jumlah = 0.0;
            let mut nama_ada: Vec<String> = Vec::new();
            for k in &self.rubrik {
                if !nama_sah(&k.nama) {
                    masalah.push("nama komponen rubrik wajib diisi (maksimal 100 karakter)".into());
                }
                if k.bobot.is_nan() || !(k.bobot > 0.0 && k.bobot <= 100.0) {
                    masalah.push(format!(
                        "bobot komponen \"{}\" harus lebih dari 0 dan paling banyak 100",
                        k.nama
                    ));
                }
                let kunci = k.nama.trim().to_lowercase();
                if nama_ada.contains(&kunci) {
                    masalah.push(format!(
                        "komponen rubrik \"{}\" muncul lebih dari sekali",
                        k.nama
                    ));
                }
                nama_ada.push(kunci);
                jumlah += k.bobot;
            }
            if (jumlah - 100.0).abs() > 0.01 {
                masalah.push(format!(
                    "bobot rubrik berjumlah {}, harus tepat 100",
                    jumlah.to_string().replace('.', ",")
                ));
            }
        }

        if masalah.is_empty() {
            Ok(())
        } else {
            Err(GalatApi::DataTidakValid(format!(
                "Aturan Skema belum sah: {}. Perbaiki lalu simpan kembali.",
                masalah.join("; ")
            )))
        }
    }

    pub fn ke_kolom(&self) -> Kolom {
        let mut syarat = serde_json::Map::new();
        let s = &self.syarat_eligibilitas;
        if let Some(v) = s.ipk_minimum {
            syarat.insert("ipk_minimum".into(), json!(v));
        }
        if let Some(v) = s.sks_lulus_minimum {
            syarat.insert("sks_lulus_minimum".into(), json!(v));
        }
        if let Some(v) = s.semester_minimum {
            syarat.insert("semester_minimum".into(), json!(v));
        }
        Kolom {
            syarat_eligibilitas: Value::Object(syarat),
            dokumen_wajib: json!(self.dokumen_wajib),
            templat_la: self.templat_la.clone().filter(|t| !t.trim().is_empty()),
            jenis_laporan: json!(self.jenis_laporan),
            rubrik: json!({ "komponen": self.rubrik }),
        }
    }

    /// Membaca kembali dari kolom. Data yang tidak sesuai bentuk (mis. diisi lewat jalur lain) tidak ditebak.
    pub fn dari_kolom(k: &Kolom) -> Result<Self, GalatApi> {
        let syarat: Option<SyaratEligibilitas> =
            serde_json::from_value(k.syarat_eligibilitas.clone()).ok();
        let dokumen: Option<Vec<String>> = serde_json::from_value(k.dokumen_wajib.clone()).ok();
        let laporan: Option<Vec<JenisLaporan>> =
            serde_json::from_value(k.jenis_laporan.clone()).ok();
        let komponen: Option<Vec<KomponenRubrik>> = match &k.rubrik {
            Value::Object(o) if o.is_empty() => Some(Vec::new()),
            v => serde_json::from_value(v.get("komponen").cloned().unwrap_or(Value::Null)).ok(),
        };
        match (syarat, dokumen, laporan, komponen) {
            (Some(s), Some(d), Some(l), Some(r)) => Ok(Self {
                syarat_eligibilitas: s,
                dokumen_wajib: d,
                templat_la: k.templat_la.clone(),
                jenis_laporan: l,
                rubrik: r,
            }),
            _ => {
                tracing::error!("isi aturan_skema tidak sesuai bentuk yang dikenal");
                Err(GalatApi::Internal)
            }
        }
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    fn isi(rubrik: &[(&str, f64)]) -> IsiAturan {
        IsiAturan {
            rubrik: rubrik
                .iter()
                .map(|(n, b)| KomponenRubrik {
                    nama: (*n).into(),
                    bobot: *b,
                    penilai: PenilaiKomponen::Dosen,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn rubrik_kosong_boleh_selama_disusun() {
        assert!(isi(&[]).periksa().is_ok());
    }

    #[test]
    fn bobot_harus_berjumlah_100() {
        assert!(isi(&[("Mitra", 60.0), ("Dosen", 40.0)]).periksa().is_ok());
        let e = isi(&[("Mitra", 60.0), ("Dosen", 30.0)])
            .periksa()
            .unwrap_err();
        assert!(
            e.pesan().contains("berjumlah 90, harus tepat 100"),
            "{}",
            e.pesan()
        );
    }

    #[test]
    fn semua_masalah_dilaporkan_sekaligus() {
        let mut a = isi(&[("A", 10.0)]);
        a.syarat_eligibilitas.ipk_minimum = Some(5.0);
        a.dokumen_wajib = vec!["CV Saya".into(), "cv".into(), "cv".into()];
        let p = a.periksa().unwrap_err().pesan();
        assert!(p.contains("IPK minimum"), "{p}");
        assert!(p.contains("\"CV Saya\" tidak sah"), "{p}");
        assert!(p.contains("tertulis dua kali"), "{p}");
        assert!(p.contains("bobot rubrik"), "{p}");
    }

    #[test]
    fn bolak_balik_kolom_menjaga_isi() {
        let mut a = isi(&[("Mitra", 100.0)]);
        a.syarat_eligibilitas.ipk_minimum = Some(2.75);
        a.dokumen_wajib = vec!["cv".into()];
        a.jenis_laporan = vec![JenisLaporan {
            nama: "Logbook".into(),
            frekuensi: Frekuensi::Mingguan,
        }];
        let b = IsiAturan::dari_kolom(&a.ke_kolom()).unwrap();
        assert_eq!(b.syarat_eligibilitas.ipk_minimum, Some(2.75));
        assert_eq!(b.rubrik.len(), 1);
        assert_eq!(b.jenis_laporan[0].frekuensi, Frekuensi::Mingguan);
    }

    #[test]
    fn kolom_bawaan_basis_data_terbaca_sebagai_kosong() {
        let k = Kolom {
            syarat_eligibilitas: json!({}),
            dokumen_wajib: json!([]),
            templat_la: None,
            jenis_laporan: json!([]),
            rubrik: json!({}),
        };
        assert!(IsiAturan::dari_kolom(&k).unwrap().rubrik.is_empty());
    }

    #[test]
    fn kunci_syarat_tak_dikenal_ditolak() {
        let r: Result<IsiAturan, _> =
            serde_json::from_value(json!({ "syarat_eligibilitas": { "tinggi_badan": 170 } }));
        assert!(r.is_err());
    }
}
