//! Antarmuka pengiriman WhatsApp. Penyedia (WhatsApp Business API atau gerbang pihak ketiga) belum dipilih, jadi
//! implementasi awal hanya mencatat ke log: nomor disamarkan dan isi pesan TIDAK ditulis (bisa memuat data pribadi).
//! Mengganti penyedia berarti menulis satu implementasi `PengirimWhatsapp` baru, tanpa mengubah pekerja notifikasi.

use std::{future::Future, pin::Pin};

pub type HasilKirim<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait PengirimWhatsapp: Send + Sync {
    /// Mengirim satu pesan ke nomor format internasional (`+62...`). Galat berupa teks tanpa kredensial.
    fn kirim<'a>(&'a self, nomor: &'a str, isi: &'a str) -> HasilKirim<'a>;
}

/// Implementasi awal: hanya mencatat bahwa pesan "terkirim".
pub struct WhatsappLog;

impl PengirimWhatsapp for WhatsappLog {
    fn kirim<'a>(&'a self, nomor: &'a str, isi: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            tracing::info!(
                nomor = %samarkan(nomor),
                panjang_pesan = isi.chars().count(),
                "[WhatsApp] pesan dicatat, belum ada penyedia pengiriman"
            );
            Ok(())
        })
    }
}

/// Format internasional E.164: `+` lalu 8 sampai 15 digit, tidak diawali 0.
pub fn nomor_sah(nomor: &str) -> bool {
    let Some(digit) = nomor.strip_prefix('+') else {
        return false;
    };
    (8..=15).contains(&digit.len())
        && digit.chars().all(|c| c.is_ascii_digit())
        && !digit.starts_with('0')
}

/// `+6281234567890` menjadi `+62*******7890`.
pub fn samarkan(nomor: &str) -> String {
    let n = nomor.chars().count();
    if n <= 7 {
        return "*".repeat(n);
    }
    let awal: String = nomor.chars().take(3).collect();
    let akhir: String = nomor.chars().skip(n - 4).collect();
    format!("{awal}{}{akhir}", "*".repeat(n - 7))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn nomor_harus_format_internasional() {
        assert!(nomor_sah("+6281234567890"));
        assert!(nomor_sah("+14155550123"));
        for salah in [
            "081234567890",
            "+0812345678",
            "+62 812 3456",
            "+62812-345",
            "+123",
            "+1234567890123456",
            "62812345678",
            "+62abc4567890",
            "",
        ] {
            assert!(!nomor_sah(salah), "{salah}");
        }
    }

    #[test]
    fn nomor_disamarkan_kecuali_awal_dan_empat_digit_terakhir() {
        assert_eq!(samarkan("+6281234567890"), "+62*******7890");
        assert!(!samarkan("+6281234567890").contains("1234567"));
        assert_eq!(samarkan("+123"), "****");
    }
}
