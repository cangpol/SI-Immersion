//! Jadwal kerja: hari dan rentang jam (WIB) tempat mahasiswa boleh absen. PIC Mitra mengisinya di lowongan; nilainya
//! disalin beku ke Learning Agreement saat LA dibuat, dan perubahan sesudahnya hanya lewat amandemen LA. Murni, tanpa
//! jam sistem: waktu selalu diberikan pemanggil (dari server).

use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

const MAKS_SLOT: usize = 14;

/// Satu rentang kerja pada satu hari. Satu hari boleh punya beberapa rentang (mis. dipisah istirahat).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SlotJadwal {
    /// 1 = Senin sampai 7 = Minggu.
    pub hari: u8,
    /// Jam mulai WIB, `HH:MM` 24 jam.
    pub mulai: String,
    /// Jam selesai WIB, `HH:MM` 24 jam; harus sesudah jam mulai pada hari yang sama.
    pub selesai: String,
}

fn menit(teks: &str) -> Option<u32> {
    let (j, m) = teks.split_once(':')?;
    if j.len() != 2 || m.len() != 2 {
        return None;
    }
    let (j, m): (u32, u32) = (j.parse().ok()?, m.parse().ok()?);
    (j < 24 && m < 60).then_some(j * 60 + m)
}

/// Memeriksa jadwal dari PIC. Pesan galat menjelaskan cara memperbaikinya.
pub fn validasi(slot: &[SlotJadwal]) -> Result<(), String> {
    if slot.is_empty() {
        return Err("Jadwal kerja tidak boleh kosong. Isi minimal satu hari, atau kosongkan jadwal seluruhnya bila belum ditetapkan.".into());
    }
    if slot.len() > MAKS_SLOT {
        return Err(format!(
            "Jadwal kerja maksimal {MAKS_SLOT} rentang. Gabungkan rentang yang berdekatan."
        ));
    }
    let mut rentang: Vec<(u8, u32, u32)> = Vec::new();
    for s in slot {
        if !(1..=7).contains(&s.hari) {
            return Err("Hari pada jadwal kerja harus 1 (Senin) sampai 7 (Minggu).".into());
        }
        let (Some(m), Some(a)) = (menit(&s.mulai), menit(&s.selesai)) else {
            return Err(
                "Jam pada jadwal kerja ditulis HH:MM, 24 jam, misalnya 08:00 dan 17:00.".into(),
            );
        };
        if m >= a {
            return Err("Jam selesai harus sesudah jam mulai pada hari yang sama. Bila kerja melewati tengah malam, pecah menjadi dua hari.".into());
        }
        rentang.push((s.hari, m, a));
    }
    rentang.sort_unstable();
    for dua in rentang.windows(2) {
        if dua[0].0 == dua[1].0 && dua[1].1 < dua[0].2 {
            return Err("Ada dua rentang jam yang saling tumpang tindih pada hari yang sama. Perbaiki atau gabungkan.".into());
        }
    }
    Ok(())
}

/// Membaca jadwal yang tersimpan (jsonb). Nilai rusak dianggap tidak ada jadwal.
pub fn dari_json(nilai: &Value) -> Option<Vec<SlotJadwal>> {
    let slot: Vec<SlotJadwal> = serde_json::from_value(nilai.clone()).ok()?;
    validasi(&slot).ok().map(|()| slot)
}

/// Waktu dinding WIB (UTC+7, tanpa waktu musim panas): tanggal, nomor hari ISO (1 = Senin), menit sejak tengah malam.
pub fn waktu_wib(waktu: DateTime<Utc>) -> (NaiveDate, u8, u32) {
    let w = (waktu + Duration::hours(7)).naive_utc();
    let hari = u8::try_from(w.weekday().number_from_monday()).unwrap_or(1);
    (w.date(), hari, w.hour() * 60 + w.minute())
}

/// Apakah `waktu` jatuh pada salah satu rentang. Jam mulai inklusif, jam selesai eksklusif.
pub fn dalam_jam_kerja(jadwal: &[SlotJadwal], waktu: DateTime<Utc>) -> bool {
    let (_, hari, menit_ini) = waktu_wib(waktu);
    jadwal.iter().any(|s| {
        s.hari == hari
            && matches!((menit(&s.mulai), menit(&s.selesai)), (Some(m), Some(a)) if (m..a).contains(&menit_ini))
    })
}

/// Ringkasan jam kerja satu hari untuk pesan galat, mis. `08:00-12:00, 13:00-17:00`; kosong bila bukan hari kerja.
pub fn ringkas_hari(jadwal: &[SlotJadwal], hari: u8) -> String {
    let mut rentang: Vec<&SlotJadwal> = jadwal.iter().filter(|s| s.hari == hari).collect();
    rentang.sort_by(|a, b| a.mulai.cmp(&b.mulai));
    rentang
        .iter()
        .map(|s| format!("{}-{}", s.mulai, s.selesai))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Jumlah hari kerja (Senin sampai Jumat) sesudah `dari` sampai dengan `sampai`; hari `dari` sendiri tidak dihitung.
/// Hari libur nasional tidak dikenali (tidak ada datanya). Dipakai untuk tenggat Mentor (3 hari kerja).
pub fn hari_kerja_sesudah(dari: NaiveDate, sampai: NaiveDate) -> i32 {
    let mut jumlah = 0;
    let mut hari = dari;
    while hari < sampai {
        hari += Duration::days(1);
        if hari.weekday().number_from_monday() <= 5 {
            jumlah += 1;
        }
    }
    jumlah
}

/// Tanggal hari kerja ke-`n` sesudah `dari` (hari `dari` tidak dihitung). Tenggat "n hari kerja" berakhir pada tanggal
/// ini pukul 23.59 WIB. Hari libur nasional tidak dikenali.
pub fn tambah_hari_kerja(dari: NaiveDate, n: i32) -> NaiveDate {
    let mut sisa = n;
    let mut hari = dari;
    while sisa > 0 {
        hari += Duration::days(1);
        if hari.weekday().number_from_monday() <= 5 {
            sisa -= 1;
        }
    }
    hari
}

/// Apakah hari WIB tersebut hari kerja menurut jadwal.
pub fn hari_kerja(jadwal: &[SlotJadwal], tanggal: NaiveDate) -> bool {
    let hari = u8::try_from(tanggal.weekday().number_from_monday()).unwrap_or(1);
    jadwal.iter().any(|s| s.hari == hari)
}

#[cfg(test)]
mod tes {
    use super::*;
    use chrono::TimeZone;

    fn slot(hari: u8, mulai: &str, selesai: &str) -> SlotJadwal {
        SlotJadwal {
            hari,
            mulai: mulai.into(),
            selesai: selesai.into(),
        }
    }

    fn senin_sampai_jumat() -> Vec<SlotJadwal> {
        (1..=5).map(|h| slot(h, "08:00", "17:00")).collect()
    }

    // Senin 2 November 2026, UTC: jam WIB = jam UTC + 7.
    fn utc(hari: u32, jam: u32, menit: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, hari, jam, menit, 0).unwrap()
    }

    #[test]
    fn jadwal_sah_diterima_dan_yang_rusak_ditolak_dengan_pesan() {
        assert!(validasi(&senin_sampai_jumat()).is_ok());
        assert!(validasi(&[slot(1, "08:00", "12:00"), slot(1, "13:00", "17:00")]).is_ok());
        assert!(validasi(&[]).is_err());
        assert!(validasi(&[slot(0, "08:00", "17:00")])
            .unwrap_err()
            .contains("1 (Senin)"));
        assert!(validasi(&[slot(8, "08:00", "17:00")]).is_err());
        assert!(validasi(&[slot(1, "8:00", "17:00")])
            .unwrap_err()
            .contains("HH:MM"));
        assert!(validasi(&[slot(1, "24:00", "25:00")]).is_err());
        assert!(validasi(&[slot(1, "17:00", "08:00")])
            .unwrap_err()
            .contains("sesudah"));
        assert!(validasi(&[slot(1, "08:00", "08:00")]).is_err());
        assert!(
            validasi(&[slot(2, "08:00", "12:00"), slot(2, "11:59", "17:00")])
                .unwrap_err()
                .contains("tumpang tindih")
        );
        // Berdempetan persis bukan tumpang tindih.
        assert!(validasi(&[slot(2, "08:00", "12:00"), slot(2, "12:00", "17:00")]).is_ok());
        let terlalu_banyak: Vec<_> = (0..15).map(|_| slot(1, "08:00", "09:00")).collect();
        assert!(validasi(&terlalu_banyak).is_err());
    }

    #[test]
    fn waktu_dibaca_sebagai_wib_dan_melewati_pergantian_hari() {
        // 2026-11-02 (Senin) 01:30 UTC = 08:30 WIB Senin.
        let (tgl, hari, m) = waktu_wib(utc(2, 1, 30));
        assert_eq!(
            (tgl.to_string(), hari, m),
            ("2026-11-02".into(), 1, 8 * 60 + 30)
        );
        // Minggu 1 Nov 20:00 UTC = Senin 2 Nov 03:00 WIB.
        let (tgl, hari, m) = waktu_wib(Utc.with_ymd_and_hms(2026, 11, 1, 20, 0, 0).unwrap());
        assert_eq!((tgl.to_string(), hari, m), ("2026-11-02".into(), 1, 3 * 60));
    }

    #[test]
    fn jam_mulai_inklusif_jam_selesai_eksklusif() {
        let j = senin_sampai_jumat();
        assert!(!dalam_jam_kerja(&j, utc(2, 0, 59))); // 07:59 WIB
        assert!(dalam_jam_kerja(&j, utc(2, 1, 0))); // 08:00 WIB
        assert!(dalam_jam_kerja(&j, utc(2, 9, 59))); // 16:59 WIB
        assert!(!dalam_jam_kerja(&j, utc(2, 10, 0))); // 17:00 WIB
    }

    #[test]
    fn hari_di_luar_jadwal_dan_istirahat_tidak_aktif() {
        let j = senin_sampai_jumat();
        assert!(!dalam_jam_kerja(&j, utc(7, 3, 0))); // Sabtu 10:00 WIB
        assert!(!dalam_jam_kerja(&j, utc(8, 3, 0))); // Minggu
        let dengan_istirahat = [slot(1, "08:00", "12:00"), slot(1, "13:00", "17:00")];
        assert!(!dalam_jam_kerja(&dengan_istirahat, utc(2, 5, 30))); // 12:30 WIB
        assert!(dalam_jam_kerja(&dengan_istirahat, utc(2, 6, 0))); // 13:00 WIB
    }

    #[test]
    fn jadwal_tersimpan_dibaca_dan_yang_rusak_dianggap_tidak_ada() {
        let sah = serde_json::json!([{ "hari": 1, "mulai": "08:00", "selesai": "17:00" }]);
        assert_eq!(dari_json(&sah), Some(vec![slot(1, "08:00", "17:00")]));
        assert_eq!(dari_json(&serde_json::json!([])), None);
        assert_eq!(dari_json(&serde_json::json!({ "hari": 1 })), None);
        assert_eq!(dari_json(&Value::Null), None);
    }

    #[test]
    fn tambah_hari_kerja_melompati_akhir_pekan() {
        let tgl = |h: u32| NaiveDate::from_ymd_opt(2026, 11, h).unwrap();
        // 2 Nov 2026 Senin; 6 Jumat; 7 Sabtu.
        assert_eq!(tambah_hari_kerja(tgl(2), 3), tgl(5));
        assert_eq!(tambah_hari_kerja(tgl(5), 2), tgl(9));
        assert_eq!(tambah_hari_kerja(tgl(6), 5), tgl(13));
        assert_eq!(tambah_hari_kerja(tgl(7), 1), tgl(9));
        assert_eq!(tambah_hari_kerja(tgl(2), 0), tgl(2));
    }

    #[test]
    fn hari_kerja_sesudah_menghitung_senin_sampai_jumat_tanpa_hari_awal() {
        let tgl = |h: u32| NaiveDate::from_ymd_opt(2026, 11, h).unwrap();
        // Senin 2 Nov: Selasa, Rabu, Kamis = 3; Jumat = 4.
        assert_eq!(hari_kerja_sesudah(tgl(2), tgl(2)), 0);
        assert_eq!(hari_kerja_sesudah(tgl(2), tgl(5)), 3);
        assert_eq!(hari_kerja_sesudah(tgl(2), tgl(6)), 4);
        // Jumat 6 Nov ke Senin 9 Nov: Sabtu dan Minggu tidak dihitung.
        assert_eq!(hari_kerja_sesudah(tgl(6), tgl(8)), 0);
        assert_eq!(hari_kerja_sesudah(tgl(6), tgl(9)), 1);
        assert_eq!(hari_kerja_sesudah(tgl(6), tgl(12)), 4);
        // Diajukan hari Sabtu: hitungan mulai Senin.
        assert_eq!(hari_kerja_sesudah(tgl(7), tgl(10)), 2);
        // Mundur tidak negatif.
        assert_eq!(hari_kerja_sesudah(tgl(9), tgl(2)), 0);
    }

    #[test]
    fn hari_kerja_mengikuti_nomor_hari_iso() {
        let j = senin_sampai_jumat();
        assert!(hari_kerja(
            &j,
            NaiveDate::from_ymd_opt(2026, 11, 6).unwrap()
        )); // Jumat
        assert!(!hari_kerja(
            &j,
            NaiveDate::from_ymd_opt(2026, 11, 7).unwrap()
        )); // Sabtu
    }
}
