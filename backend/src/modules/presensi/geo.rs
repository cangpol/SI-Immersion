//! Perhitungan jarak dan penentuan hasil presensi. Murni (tanpa basis data dan tanpa jam), supaya aturannya bisa
//! dites tuntas. Aturan dari spesifikasi: "Sesuai titik" bila di dalam radius DAN akurasi GPS cukup; selain itu "Di luar
//! titik". Absen tetap tercatat, tidak pernah ditolak karena lokasi.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

const RADIUS_BUMI_M: f64 = 6_371_000.0;

/// Akurasi GPS terburuk (meter) yang masih dianggap cukup. Di atas ini hasilnya "Di luar titik" walau koordinatnya
/// di dalam radius, karena posisi sebenarnya bisa meleset lebih dari ambang itu.
pub const AMBANG_AKURASI_M: f64 = 50.0;

/// Titik absen (atau lokasi dari Izin Lokasi Lain) yang dipakai sebagai pembanding.
#[derive(Clone, Debug, PartialEq)]
pub struct TitikBanding {
    pub id: Uuid,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HasilPresensi {
    SesuaiTitik,
    DiLuarTitik,
}

impl HasilPresensi {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::SesuaiTitik => "sesuai_titik",
            Self::DiLuarTitik => "di_luar_titik",
        }
    }
}

/// Mengapa sebuah absen perlu diperiksa Mentor. Dipakai untuk menjelaskan kepada mahasiswa dan Mentor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sebab {
    /// Tidak ada titik terverifikasi untuk dibandingkan.
    TanpaTitik,
    /// Akurasi GPS lebih buruk dari ambang.
    GpsLemah,
    /// Titik terdekat lebih jauh dari radiusnya.
    DiLuarRadius,
    /// Lokasinya sesuai, tetapi kode di layar tempat magang tidak disertakan.
    TanpaKode,
    /// Lokasi dan kodenya sesuai; dipilih acak supaya Mentor mengecek fotonya.
    CekAcak,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Penilaian {
    pub hasil: HasilPresensi,
    /// Titik terdekat, kosong bila tidak ada pembanding.
    pub titik_id: Option<Uuid>,
    /// Jarak ke titik terdekat (meter), kosong bila tidak ada pembanding.
    pub jarak_m: Option<f64>,
    /// Kosong bila hasilnya "Sesuai titik".
    pub sebab: Option<Sebab>,
}

pub fn koordinat_sah(latitude: f64, longitude: f64) -> bool {
    latitude.is_finite()
        && longitude.is_finite()
        && (-90.0..=90.0).contains(&latitude)
        && (-180.0..=180.0).contains(&longitude)
}

pub fn akurasi_sah(akurasi_m: f64) -> bool {
    akurasi_m.is_finite() && (0.0..=100_000.0).contains(&akurasi_m)
}

/// Jarak lingkaran besar antara dua koordinat, dalam meter (rumus haversine).
pub fn jarak_haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * RADIUS_BUMI_M * a.sqrt().min(1.0).asin()
}

/// Sebab "Di luar titik" dari data yang tersimpan. `None` berarti sesuai titik. Radius dibaca dari titik atau lokasi
/// izin yang dipakai; kosong bila tidak ada pembanding. Dipakai saat menilai dan saat menampilkan riwayat.
pub fn sebab_dari(jarak_m: Option<f64>, radius_m: Option<i32>, akurasi_m: f64) -> Option<Sebab> {
    match (jarak_m, radius_m) {
        (Some(j), Some(r)) if j > f64::from(r) => Some(Sebab::DiLuarRadius),
        (Some(_), Some(_)) if akurasi_m > AMBANG_AKURASI_M => Some(Sebab::GpsLemah),
        (Some(_), Some(_)) => None,
        _ => Some(Sebab::TanpaTitik),
    }
}

/// Menilai satu absen terhadap kumpulan titik. Titik terdekat (bukan titik pertama) yang dibandingkan. Batas radius
/// dan batas akurasi bersifat inklusif: tepat di radius atau tepat di 50 m masih sesuai.
pub fn nilai(titik: &[TitikBanding], latitude: f64, longitude: f64, akurasi_m: f64) -> Penilaian {
    let terdekat = titik
        .iter()
        .map(|t| {
            (
                t,
                jarak_haversine_m(latitude, longitude, t.latitude, t.longitude),
            )
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((t, jarak)) = terdekat else {
        return Penilaian {
            hasil: HasilPresensi::DiLuarTitik,
            titik_id: None,
            jarak_m: None,
            sebab: Some(Sebab::TanpaTitik),
        };
    };
    let sebab = sebab_dari(Some(jarak), Some(t.radius_m), akurasi_m);
    Penilaian {
        hasil: if sebab.is_none() {
            HasilPresensi::SesuaiTitik
        } else {
            HasilPresensi::DiLuarTitik
        },
        titik_id: Some(t.id),
        jarak_m: Some(jarak),
        sebab,
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    // Monas, Jakarta: titik acuan untuk semua tes.
    const LAT: f64 = -6.175392;
    const LON: f64 = 106.827153;

    fn titik(id: u128, lat: f64, lon: f64, radius_m: i32) -> TitikBanding {
        TitikBanding {
            id: Uuid::from_u128(id),
            latitude: lat,
            longitude: lon,
            radius_m,
        }
    }

    /// Satu derajat lintang = 111,195 km pada jari-jari bumi rata-rata.
    fn lintang_ke_utara(meter: f64) -> f64 {
        LAT + meter / 111_194.93
    }

    #[test]
    fn jarak_titik_yang_sama_nol() {
        assert!(jarak_haversine_m(LAT, LON, LAT, LON) < 1e-6);
    }

    #[test]
    fn jarak_diketahui_cocok_dengan_nilai_acuan() {
        // Satu derajat lintang di ekuator, dan Jakarta ke Bandung (hitung manual: akar(82,5^2 + 87,4^2) = sekitar 120,2 km).
        let satu_derajat = jarak_haversine_m(0.0, 0.0, 1.0, 0.0);
        assert!((satu_derajat - 111_194.93).abs() < 1.0, "{satu_derajat}");
        let jkt_bdg = jarak_haversine_m(-6.1754, 106.8272, -6.9175, 107.6191);
        assert!((119_500.0..121_000.0).contains(&jkt_bdg), "{jkt_bdg}");
    }

    #[test]
    fn jarak_simetris_dan_melewati_garis_bujur_180() {
        let a = jarak_haversine_m(LAT, LON, -7.25, 112.75);
        let b = jarak_haversine_m(-7.25, 112.75, LAT, LON);
        assert!((a - b).abs() < 1e-6);
        let seberang = jarak_haversine_m(0.0, 179.9, 0.0, -179.9);
        assert!((seberang - 22_239.0).abs() < 5.0, "{seberang}");
    }

    #[test]
    fn di_dalam_radius_dan_akurasi_baik_sesuai_titik() {
        let p = nilai(
            &[titik(1, LAT, LON, 100)],
            lintang_ke_utara(60.0),
            LON,
            12.0,
        );
        assert_eq!(p.hasil, HasilPresensi::SesuaiTitik);
        assert_eq!(p.sebab, None);
        assert_eq!(p.titik_id, Some(Uuid::from_u128(1)));
        let jarak = p.jarak_m.unwrap();
        assert!((jarak - 60.0).abs() < 0.5, "{jarak}");
    }

    #[test]
    fn di_luar_radius_tetap_tercatat_sebagai_di_luar_titik() {
        let p = nilai(
            &[titik(1, LAT, LON, 100)],
            lintang_ke_utara(250.0),
            LON,
            8.0,
        );
        assert_eq!(p.hasil, HasilPresensi::DiLuarTitik);
        assert_eq!(p.sebab, Some(Sebab::DiLuarRadius));
        assert!(p.titik_id.is_some() && p.jarak_m.is_some());
    }

    #[test]
    fn gps_lemah_di_luar_titik_walau_koordinat_di_dalam_radius() {
        let p = nilai(&[titik(1, LAT, LON, 100)], LAT, LON, 80.0);
        assert_eq!(p.hasil, HasilPresensi::DiLuarTitik);
        assert_eq!(p.sebab, Some(Sebab::GpsLemah));
    }

    #[test]
    fn batas_akurasi_dan_radius_bersifat_inklusif() {
        let tepat_akurasi = nilai(&[titik(1, LAT, LON, 100)], LAT, LON, AMBANG_AKURASI_M);
        assert_eq!(tepat_akurasi.hasil, HasilPresensi::SesuaiTitik);
        let sedikit_lewat = nilai(
            &[titik(1, LAT, LON, 100)],
            LAT,
            LON,
            AMBANG_AKURASI_M + 0.01,
        );
        assert_eq!(sedikit_lewat.hasil, HasilPresensi::DiLuarTitik);
        // Radius 100 m dan posisi 99,5 m dari titik: sesuai; 100,5 m: di luar.
        assert_eq!(
            nilai(&[titik(1, LAT, LON, 100)], lintang_ke_utara(99.5), LON, 5.0).hasil,
            HasilPresensi::SesuaiTitik
        );
        assert_eq!(
            nilai(
                &[titik(1, LAT, LON, 100)],
                lintang_ke_utara(100.5),
                LON,
                5.0
            )
            .hasil,
            HasilPresensi::DiLuarTitik
        );
    }

    #[test]
    fn yang_dibandingkan_titik_terdekat_dan_radiusnya_sendiri() {
        // Titik 1 jauh (radius besar), titik 2 dekat (radius kecil). Posisi 30 m dari titik 2: sesuai titik 2.
        let titik_banyak = [
            titik(1, lintang_ke_utara(5_000.0), LON, 5_000),
            titik(2, LAT, LON, 50),
        ];
        let p = nilai(&titik_banyak, lintang_ke_utara(30.0), LON, 10.0);
        assert_eq!(p.hasil, HasilPresensi::SesuaiTitik);
        assert_eq!(p.titik_id, Some(Uuid::from_u128(2)));
        // Posisi 80 m dari titik 2 (radius 50): titik 2 tetap yang terdekat, jadi di luar radius.
        let jauh = nilai(&titik_banyak, lintang_ke_utara(80.0), LON, 10.0);
        assert_eq!(jauh.hasil, HasilPresensi::DiLuarTitik);
        assert_eq!(jauh.titik_id, Some(Uuid::from_u128(2)));
    }

    #[test]
    fn tanpa_titik_selalu_di_luar_titik() {
        let p = nilai(&[], LAT, LON, 3.0);
        assert_eq!(p.hasil, HasilPresensi::DiLuarTitik);
        assert_eq!(p.sebab, Some(Sebab::TanpaTitik));
        assert_eq!((p.titik_id, p.jarak_m), (None, None));
    }

    #[test]
    fn pemeriksaan_koordinat_dan_akurasi() {
        assert!(koordinat_sah(LAT, LON));
        assert!(koordinat_sah(90.0, -180.0));
        assert!(!koordinat_sah(90.1, 0.0));
        assert!(!koordinat_sah(0.0, 180.1));
        assert!(!koordinat_sah(f64::NAN, 0.0));
        assert!(!koordinat_sah(0.0, f64::INFINITY));
        assert!(akurasi_sah(0.0) && akurasi_sah(35.5));
        assert!(!akurasi_sah(-1.0) && !akurasi_sah(f64::NAN) && !akurasi_sah(f64::INFINITY));
    }
}
