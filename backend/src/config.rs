use std::{env, fmt, net::SocketAddr};

use axum::http::HeaderValue;

/// Daftar semua masalah konfigurasi sekaligus, supaya pengembang tidak memperbaikinya satu per satu.
#[derive(Debug)]
pub struct GalatKonfigurasi {
    pub masalah: Vec<String>,
}

impl fmt::Display for GalatKonfigurasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Konfigurasi backend belum benar:")?;
        for m in &self.masalah {
            writeln!(f, "  - {m}")?;
        }
        write!(
            f,
            "Salin backend/.env.example menjadi backend/.env, lengkapi nilainya, lalu jalankan ulang."
        )
    }
}

impl std::error::Error for GalatKonfigurasi {}

#[derive(Debug, Clone)]
pub struct Konfigurasi {
    pub database_url: String,
    pub alamat_bind: SocketAddr,
    /// Satu-satunya origin yang boleh memanggil API dari browser (CORS).
    pub frontend_origin: HeaderValue,
    pub maks_body_byte: usize,
    pub batas_laju_per_menit: u32,
    /// Hanya `true` bila backend berada di belakang proxy tepercaya (Caddy) yang menulis X-Forwarded-For.
    pub percaya_proxy: bool,
    pub hsts_aktif: bool,
}

impl Konfigurasi {
    pub fn dari_lingkungan() -> Result<Self, GalatKonfigurasi> {
        Self::dari_peta(|k| env::var(k).ok())
    }

    /// Membaca konfigurasi dari fungsi pencari nilai (mudah dites tanpa menyentuh lingkungan proses).
    pub fn dari_peta(ambil: impl Fn(&str) -> Option<String>) -> Result<Self, GalatKonfigurasi> {
        let mut masalah = Vec::new();
        let nilai = |k: &str| {
            ambil(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let database_url = nilai("DATABASE_URL").unwrap_or_else(|| {
            masalah.push(
                "DATABASE_URL belum diisi. Contoh: postgres://immersion_app:<kata sandi>@localhost:5432/immersion"
                    .into(),
            );
            String::new()
        });

        let frontend_origin = match nilai("FRONTEND_ORIGIN") {
            None => {
                masalah.push(
                    "FRONTEND_ORIGIN belum diisi. Isi dengan origin frontend, contoh: http://localhost:5173".into(),
                );
                None
            }
            Some(v) => match periksa_origin(&v) {
                Ok(h) => Some(h),
                Err(sebab) => {
                    masalah.push(format!("FRONTEND_ORIGIN \"{v}\" tidak valid: {sebab}"));
                    None
                }
            },
        };

        let alamat_bind = pilihan(
            &nilai,
            "BIND_ADDR",
            "127.0.0.1:8080",
            "alamat:port, contoh 127.0.0.1:8080",
            &mut masalah,
        );
        let maks_body_byte = pilihan(
            &nilai,
            "MAX_BODY_BYTES",
            "1048576",
            "angka byte antara 1024 dan 52428800",
            &mut masalah,
        );
        let batas_laju_per_menit = pilihan(
            &nilai,
            "RATE_LIMIT_PER_MENIT",
            "120",
            "angka antara 1 dan 100000",
            &mut masalah,
        );
        let percaya_proxy = pilihan_bool(&nilai, "TRUST_PROXY", false, &mut masalah);
        let hsts_aktif = pilihan_bool(&nilai, "HSTS_AKTIF", true, &mut masalah);

        if let Some(n) = maks_body_byte {
            if !(1024..=52_428_800usize).contains(&n) {
                masalah.push(format!(
                    "MAX_BODY_BYTES={n} di luar rentang 1024 sampai 52428800."
                ));
            }
        }
        if let Some(n) = batas_laju_per_menit {
            if !(1..=100_000u32).contains(&n) {
                masalah.push(format!(
                    "RATE_LIMIT_PER_MENIT={n} di luar rentang 1 sampai 100000."
                ));
            }
        }

        match (
            masalah.is_empty(),
            alamat_bind,
            frontend_origin,
            maks_body_byte,
            batas_laju_per_menit,
        ) {
            (
                true,
                Some(alamat_bind),
                Some(frontend_origin),
                Some(maks_body_byte),
                Some(batas_laju_per_menit),
            ) => Ok(Self {
                database_url,
                alamat_bind,
                frontend_origin,
                maks_body_byte,
                batas_laju_per_menit,
                percaya_proxy,
                hsts_aktif,
            }),
            _ => Err(GalatKonfigurasi { masalah }),
        }
    }
}

fn pilihan<T: std::str::FromStr>(
    nilai: &impl Fn(&str) -> Option<String>,
    nama: &str,
    bawaan: &str,
    format: &str,
    masalah: &mut Vec<String>,
) -> Option<T> {
    let mentah = nilai(nama).unwrap_or_else(|| bawaan.to_string());
    match mentah.parse::<T>() {
        Ok(v) => Some(v),
        Err(_) => {
            masalah.push(format!(
                "{nama}=\"{mentah}\" tidak valid. Isi dengan {format}."
            ));
            None
        }
    }
}

fn pilihan_bool(
    nilai: &impl Fn(&str) -> Option<String>,
    nama: &str,
    bawaan: bool,
    masalah: &mut Vec<String>,
) -> bool {
    match nilai(nama).as_deref() {
        None => bawaan,
        Some("true" | "1") => true,
        Some("false" | "0") => false,
        Some(lain) => {
            masalah.push(format!(
                "{nama}=\"{lain}\" tidak valid. Isi dengan true atau false."
            ));
            bawaan
        }
    }
}

/// Origin = skema + host (+ port), tanpa path, tanpa garis miring di akhir, tanpa wildcard.
fn periksa_origin(v: &str) -> Result<HeaderValue, &'static str> {
    let sisa = v
        .strip_prefix("https://")
        .or_else(|| v.strip_prefix("http://"))
        .ok_or("harus diawali http:// atau https://")?;
    if sisa.is_empty() || sisa.contains(['/', '?', '#', '*', ' ']) {
        return Err("tulis hanya skema, host, dan port (tanpa path, tanpa garis miring di akhir, tanpa wildcard)");
    }
    HeaderValue::from_str(v).map_err(|_| "mengandung karakter yang tidak diizinkan")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dari(pasangan: &[(&str, &str)]) -> Result<Konfigurasi, GalatKonfigurasi> {
        let peta: Vec<(String, String)> = pasangan
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Konfigurasi::dari_peta(|k| {
            peta.iter()
                .find(|(nama, _)| nama == k)
                .map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn lengkap_memakai_nilai_bawaan() {
        let k = dari(&[
            ("DATABASE_URL", "postgres://x"),
            ("FRONTEND_ORIGIN", "http://localhost:5173"),
        ])
        .unwrap();
        assert_eq!(k.alamat_bind.to_string(), "127.0.0.1:8080");
        assert_eq!(k.maks_body_byte, 1_048_576);
        assert!(!k.percaya_proxy);
        assert!(k.hsts_aktif);
    }

    #[test]
    fn semua_masalah_dilaporkan_sekaligus() {
        let galat = dari(&[("RATE_LIMIT_PER_MENIT", "0"), ("TRUST_PROXY", "mungkin")]).unwrap_err();
        let teks = galat.to_string();
        assert!(teks.contains("DATABASE_URL"), "{teks}");
        assert!(teks.contains("FRONTEND_ORIGIN"), "{teks}");
        assert!(teks.contains("RATE_LIMIT_PER_MENIT"), "{teks}");
        assert!(teks.contains("TRUST_PROXY"), "{teks}");
        assert!(teks.contains(".env.example"), "{teks}");
    }

    #[test]
    fn nilai_kosong_dianggap_belum_diisi() {
        let galat = dari(&[
            ("DATABASE_URL", "   "),
            ("FRONTEND_ORIGIN", "http://localhost:5173"),
        ])
        .unwrap_err();
        assert!(galat.to_string().contains("DATABASE_URL belum diisi"));
    }

    #[test]
    fn origin_harus_polos() {
        for buruk in [
            "localhost:5173",
            "http://localhost:5173/",
            "*",
            "http://*.upitra.ac.id",
            "ftp://x",
        ] {
            let galat =
                dari(&[("DATABASE_URL", "postgres://x"), ("FRONTEND_ORIGIN", buruk)]).unwrap_err();
            assert!(galat.to_string().contains("FRONTEND_ORIGIN"), "{buruk}");
        }
    }
}
