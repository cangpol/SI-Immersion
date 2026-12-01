//! Kata sandi yang terlalu umum atau mudah ditebak. Diperiksa seluruhnya di server dari daftar yang ditanam di biner
//! (asal dan lisensinya: `backend/data/sandi_umum.LISENSI.txt`); kata sandi tidak pernah dikirim ke layanan luar.

use std::{collections::HashSet, sync::OnceLock};

const DAFTAR: &str = include_str!("../../data/sandi_umum.txt");
/// Potongan sependek ini yang diulang-ulang dianggap pola, mis. "abcabcabcabc".
const MAKS_POTONGAN_DIULANG: usize = 4;
/// Deretan yang berputar: sesudah karakter terakhir kembali ke yang pertama ("...7890123...").
const DERETAN: [&str; 6] = [
    "1234567890",
    "0123456789",
    "abcdefghijklmnopqrstuvwxyz",
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm",
];
/// Kata yang pasti dicoba lebih dulu terhadap portal ini.
const KATA_PORTAL: [&str; 3] = ["immersion", "upitra", "portal"];

fn daftar() -> &'static HashSet<&'static str> {
    static D: OnceLock<HashSet<&str>> = OnceLock::new();
    D.get_or_init(|| DAFTAR.lines().collect())
}

fn potongan_diulang(s: &[char]) -> bool {
    (1..=MAKS_POTONGAN_DIULANG).any(|p| s.len() > p && (p..s.len()).all(|i| s[i] == s[i - p]))
}

/// Seluruh isian mengikuti satu deretan, maju atau mundur.
fn deretan_berurutan(s: &[char]) -> bool {
    DERETAN.iter().any(|d| {
        let d: Vec<char> = d.chars().collect();
        let n = d.len();
        [1, n - 1].into_iter().any(|langkah| {
            let Some(mulai) = s.first().and_then(|c| d.iter().position(|x| x == c)) else {
                return false;
            };
            s.iter()
                .enumerate()
                .all(|(i, c)| *c == d[(mulai + i * langkah) % n])
        })
    })
}

/// Huruf-hurufnya hanya kata portal ini; sisanya angka, spasi, atau tanda baca ("Immersion-2026!").
fn hanya_kata_portal(s: &str) -> bool {
    let mut huruf: String = s.chars().filter(|c| c.is_alphabetic()).collect();
    if huruf.is_empty() {
        return false;
    }
    for kata in KATA_PORTAL {
        huruf = huruf.replace(kata, " ");
    }
    huruf.trim().is_empty()
}

/// Tidak membedakan huruf besar dan kecil, dan mengabaikan spasi di tepi.
pub fn terlalu_umum(kata_sandi: &str) -> bool {
    let s = kata_sandi.trim().to_lowercase();
    let karakter: Vec<char> = s.chars().collect();
    daftar().contains(s.as_str())
        || potongan_diulang(&karakter)
        || deretan_berurutan(&karakter)
        || hanya_kata_portal(&s)
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn daftar_termuat_dan_memenuhi_syarat_penyaringan() {
        assert!(daftar().len() > 40_000, "{}", daftar().len());
        for b in daftar() {
            assert!(b.chars().count() >= 12 && !b.contains('@'));
            assert_eq!(*b, b.trim().to_lowercase());
        }
    }

    #[test]
    fn isi_daftar_ditolak_tanpa_membedakan_huruf_besar() {
        for umum in [
            "123456789012",
            "password1234",
            "PassWord1234",
            " iloveyou1234 ",
        ] {
            assert!(terlalu_umum(umum), "{umum}");
        }
    }

    #[test]
    fn pola_yang_mudah_ditebak_ditolak() {
        // Diperiksa lewat fungsi polanya, supaya tidak lulus hanya karena kebetulan ada di daftar.
        let k = |s: &str| s.chars().collect::<Vec<_>>();
        for s in [
            "kkkkkkkkkkkk",
            "xqxqxqxqxqxq",
            "jv7jv7jv7jv7",
            "m#4wm#4wm#4wm",
            "éééééééééééé",
        ] {
            assert!(potongan_diulang(&k(s)), "{s}");
        }
        for s in [
            "345678901234",
            "987654321098",
            "mnopqrstuvwxyzab",
            "lkjhgfdsalkj",
            "ertyuiopqwer",
        ] {
            assert!(deretan_berurutan(&k(s)), "{s}");
        }
        for s in ["immersion2026!", "upitra-immersion-1", "portal upitra 99"] {
            assert!(hanya_kata_portal(s), "{s}");
        }
    }

    #[test]
    fn frasa_dan_kata_sandi_acak_diterima() {
        for baik in [
            "beberapa kata yang panjang",
            "kopi pagi di teras kantor",
            "magang immersion tahun depan",
            "T7m!qz2Lp9#vRa",
            "480193751206",
            "duabelas-krk",
        ] {
            assert!(!terlalu_umum(baik), "{baik}");
        }
    }
}
