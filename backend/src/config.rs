use std::{env, fmt, net::SocketAddr, path::PathBuf};

use axum::http::HeaderValue;

use crate::jaringan::Cidr;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lingkungan {
    Development,
    Production,
}

/// Peran sebuah proses backend. Satu image yang sama dijalankan sebagai `api` (HTTP) dan `pekerja` (pekerjaan
/// terjadwal) di production; bawaan `semua` menjalankan keduanya dalam satu proses (development).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proses {
    /// Hanya melayani HTTP.
    Api,
    /// Hanya pekerjaan terjadwal (notifikasi, pengingat, impor, penghapusan foto) dan /api/health, /api/ready.
    Pekerja,
    /// Keduanya.
    Semua,
}

impl Proses {
    pub fn jalankan_api(self) -> bool {
        matches!(self, Self::Api | Self::Semua)
    }

    pub fn jalankan_pekerjaan(self) -> bool {
        matches!(self, Self::Pekerja | Self::Semua)
    }
}

impl std::str::FromStr for Proses {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "api" => Ok(Self::Api),
            "pekerja" => Ok(Self::Pekerja),
            "semua" => Ok(Self::Semua),
            _ => Err(()),
        }
    }
}

/// Pengaturan SSO kampus (OpenID Connect). Rahasia klien tidak pernah tampil di log/Debug.
#[derive(Clone)]
pub struct ConfigOidc {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// URL callback backend, mis. https://portal.upitra.ac.id/api/auth/oidc/callback
    pub redirect_url: String,
    /// Nama klaim ID token yang berisi NIM (`OIDC_KLAIM_NIM`). Kosong = akun mahasiswa hanya dicocokkan lewat email.
    pub klaim_nim: Option<String>,
}

impl fmt::Debug for ConfigOidc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigOidc")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("client_secret", &"***")
            .field("redirect_url", &self.redirect_url)
            .field("klaim_nim", &self.klaim_nim)
            .finish()
    }
}

/// Pengamanan koneksi SMTP (`SMTP_TLS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeTlsSmtp {
    /// TLS dengan sertifikat terverifikasi: langsung di port 465, STARTTLS wajib di port lain. Bawaan.
    Wajib,
    /// Tanpa TLS. Hanya untuk server uji lokal (Mailpit); ditolak di production.
    Tanpa,
}

/// Server SMTP untuk email OTP dan notifikasi. Kata sandi tidak pernah tampil di log/Debug.
#[derive(Clone)]
pub struct ConfigSmtp {
    pub host: String,
    /// 465 = TLS langsung; port lain memakai STARTTLS (bawaan 587).
    pub port: u16,
    pub tls: ModeTlsSmtp,
    pub pengguna: String,
    pub kata_sandi: String,
    /// Alamat pengirim, mis. `Portal Immersion UPITRA <immersion@upitra.ac.id>`.
    pub dari: String,
}

impl fmt::Debug for ConfigSmtp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigSmtp")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls", &self.tls)
            .field("pengguna", &"***")
            .field("kata_sandi", &"***")
            .field("dari", &self.dari)
            .finish()
    }
}

/// Penyimpanan berkas S3-kompatibel (MinIO). Kunci akses tidak pernah tampil di log/Debug.
#[derive(Clone)]
pub struct ConfigS3 {
    /// Alamat S3 yang dijangkau backend, mis. http://127.0.0.1:9000
    pub endpoint: String,
    /// Alamat yang dijangkau BROWSER untuk tautan unduh bertanda tangan. Kosong = sama dengan `endpoint`.
    pub endpoint_publik: Option<String>,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
}

impl fmt::Debug for ConfigS3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigS3")
            .field("endpoint", &self.endpoint)
            .field("endpoint_publik", &self.endpoint_publik)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("access_key", &"***")
            .field("secret_key", &"***")
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct Konfigurasi {
    pub lingkungan: Lingkungan,
    /// Atribut Secure pada cookie sesi. Selalu true di production.
    pub cookie_secure: bool,
    /// Batas per IP untuk rute masuk /api/auth/*.
    pub batas_laju_auth_per_menit: u32,
    /// Batas per IP untuk rute masuk, bagi IP di `jaringan_kampus`.
    pub batas_laju_auth_kampus_per_menit: u32,
    /// Batas login mitra per akun + IP.
    pub batas_laju_auth_akun_per_menit: u32,
    /// Batas per IP untuk semua API, bagi IP di `jaringan_kampus`.
    pub batas_laju_kampus_per_menit: u32,
    /// IP publik kampus (CIDR) yang memakai batas per IP lebih tinggi; kosong = tidak ada.
    pub jaringan_kampus: Vec<Cidr>,
    pub oidc: Option<ConfigOidc>,
    pub database_url: String,
    pub alamat_bind: SocketAddr,
    /// `api`, `pekerja`, atau `semua` (bawaan). Lihat [`Proses`].
    pub proses: Proses,
    /// Satu-satunya origin yang boleh memanggil API dari browser (CORS).
    pub frontend_origin: HeaderValue,
    pub maks_body_byte: usize,
    pub batas_laju_per_menit: u32,
    /// Hanya `true` bila backend berada di belakang proxy tepercaya (Caddy) yang menulis X-Forwarded-For.
    pub percaya_proxy: bool,
    pub hsts_aktif: bool,
    /// Folder berkas CSV dari SIAKAD. Kosong = job impor tidak berjalan.
    pub siakad_csv_dir: Option<PathBuf>,
    /// Folder CSV status pembayaran dari sistem keuangan; kosong = impor tidak berjalan.
    pub keuangan_csv_dir: Option<PathBuf>,
    /// Folder tujuan berkas rekognisi untuk BAA; kosong = posting dijawab 503.
    pub siakad_ekspor_dir: Option<PathBuf>,
    /// Koneksi role `immersion_sinkron` (satu-satunya yang boleh menulis cermin SIAKAD). Wajib bila folder diisi.
    pub database_url_sinkron: Option<String>,
    /// Penyimpanan berkas. Wajib di production; di development boleh kosong (unggah dijawab 503).
    pub s3: Option<ConfigS3>,
    /// Kosong = email tidak terkirim (development mencatat ke log; production menjawab 503 pada OTP mitra).
    pub smtp: Option<ConfigSmtp>,
    /// Masa simpan foto presensi dan bukti izin (hari) sejak berkas direkognisi atau ditutup; sesudahnya dihapus
    /// otomatis (UU 27/2022).
    pub presensi_masa_simpan_hari: u32,
    /// Persen absen yang lolos otomatis tetapi dipilih acak supaya Mentor mengecek fotonya (0 sampai 100).
    pub presensi_cek_acak_persen: u32,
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
        let proses: Proses = pilihan(
            &nilai,
            "PROSES",
            "semua",
            "api, pekerja, atau semua",
            &mut masalah,
        )
        .unwrap_or(Proses::Semua);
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
            "600",
            "angka antara 1 dan 100000",
            &mut masalah,
        );
        let mut batas = |nama: &str, bawaan: &str| -> u32 {
            match pilihan::<u32>(
                &nilai,
                nama,
                bawaan,
                "angka antara 1 dan 100000",
                &mut masalah,
            ) {
                Some(n) if (1..=100_000).contains(&n) => n,
                Some(n) => {
                    masalah.push(format!("{nama}={n} di luar rentang 1 sampai 100000."));
                    1
                }
                None => 1,
            }
        };
        let batas_laju_kampus_per_menit = batas("RATE_LIMIT_KAMPUS_PER_MENIT", "3000");
        let batas_laju_auth_kampus_per_menit = batas("AUTH_RATE_LIMIT_KAMPUS_PER_MENIT", "600");
        let batas_laju_auth_akun_per_menit = batas("AUTH_RATE_LIMIT_AKUN_PER_MENIT", "10");
        let mut jaringan_kampus: Vec<Cidr> = Vec::new();
        for butir in nilai("JARINGAN_KAMPUS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|b| !b.is_empty())
        {
            match butir.parse() {
                Ok(c) => jaringan_kampus.push(c),
                Err(sebab) => masalah.push(format!(
                    "JARINGAN_KAMPUS tidak valid: {sebab}. Isi dengan daftar CIDR dipisah koma, mis. 203.0.113.0/24."
                )),
            }
        }
        let presensi_masa_simpan_hari = pilihan(
            &nilai,
            "PRESENSI_MASA_SIMPAN_HARI",
            "365",
            "jumlah hari antara 30 dan 3650",
            &mut masalah,
        );
        let presensi_cek_acak_persen = pilihan(
            &nilai,
            "PRESENSI_CEK_ACAK_PERSEN",
            "10",
            "persentase antara 0 dan 100",
            &mut masalah,
        );
        let percaya_proxy = pilihan_bool(&nilai, "TRUST_PROXY", false, &mut masalah);
        let hsts_aktif = pilihan_bool(&nilai, "HSTS_AKTIF", true, &mut masalah);

        let siakad_csv_dir = nilai("SIAKAD_CSV_DIR").map(PathBuf::from);
        let keuangan_csv_dir = nilai("KEUANGAN_CSV_DIR").map(PathBuf::from);
        let siakad_ekspor_dir = nilai("SIAKAD_EKSPOR_DIR").map(PathBuf::from);
        let database_url_sinkron = nilai("DATABASE_URL_SINKRON");
        if siakad_csv_dir.is_some() && database_url_sinkron.is_none() {
            masalah.push(
                "SIAKAD_CSV_DIR diisi tetapi DATABASE_URL_SINKRON belum. Isi dengan URL role immersion_sinkron, contoh: postgres://immersion_sinkron:<kata sandi>@127.0.0.1:5432/immersion".into(),
            );
        }

        // Penyimpanan S3: semua variabel wajib terisi bersama; wajib ada di production.
        let nama_s3 = ["S3_ENDPOINT", "S3_BUCKET", "S3_ACCESS_KEY", "S3_SECRET_KEY"];
        let nilai_s3: Vec<Option<String>> = nama_s3.iter().map(|k| nilai(k)).collect();
        let terisi_s3 = nilai_s3.iter().filter(|v| v.is_some()).count();
        let endpoint_publik = nilai("S3_ENDPOINT_PUBLIK");
        let region_s3 = nilai("S3_REGION").unwrap_or_else(|| "us-east-1".into());
        let s3 = if terisi_s3 == nama_s3.len() {
            let mut v = nilai_s3.into_iter().map(Option::unwrap);
            Some(ConfigS3 {
                endpoint: v.next().unwrap(),
                bucket: v.next().unwrap(),
                access_key: v.next().unwrap(),
                secret_key: v.next().unwrap(),
                endpoint_publik,
                region: region_s3,
            })
        } else {
            let kurang: Vec<&str> = nama_s3
                .iter()
                .zip(&nilai_s3)
                .filter(|(_, v)| v.is_none())
                .map(|(k, _)| *k)
                .collect();
            if terisi_s3 > 0 || nilai("APP_ENV").as_deref() == Some("production") {
                masalah.push(format!(
                    "Konfigurasi penyimpanan berkas tidak lengkap: isi {}.",
                    kurang.join(", ")
                ));
            }
            None
        };

        let lingkungan = match nilai("APP_ENV").as_deref() {
            Some("development") => Some(Lingkungan::Development),
            Some("production") => Some(Lingkungan::Production),
            Some(lain) => {
                masalah.push(format!(
                    "APP_ENV=\"{lain}\" tidak valid. Isi dengan development atau production."
                ));
                None
            }
            None => {
                masalah.push(
                    "APP_ENV belum diisi. Isi dengan development (lokal) atau production.".into(),
                );
                None
            }
        };
        let produksi = lingkungan == Some(Lingkungan::Production);

        let cookie_secure = pilihan_bool(&nilai, "COOKIE_SECURE", true, &mut masalah);
        if produksi && !cookie_secure {
            masalah.push("COOKIE_SECURE=false tidak boleh dipakai di production.".into());
        }
        let batas_laju_auth_per_menit = pilihan(
            &nilai,
            "AUTH_RATE_LIMIT_PER_MENIT",
            "120",
            "angka antara 1 dan 100000",
            &mut masalah,
        );
        if let Some(n) = batas_laju_auth_per_menit {
            if !(1..=100_000u32).contains(&n) {
                masalah.push(format!(
                    "AUTH_RATE_LIMIT_PER_MENIT={n} di luar rentang 1 sampai 100000."
                ));
            }
        }

        // SMTP: semua variabel wajib terisi bersama (kecuali port); kosong seluruhnya berarti email tidak dikirim.
        let nama_smtp = ["SMTP_HOST", "SMTP_USER", "SMTP_PASSWORD", "SMTP_DARI"];
        let nilai_smtp: Vec<Option<String>> = nama_smtp.iter().map(|k| nilai(k)).collect();
        let terisi_smtp = nilai_smtp.iter().filter(|v| v.is_some()).count();
        let port_smtp: Option<u16> = pilihan(
            &nilai,
            "SMTP_PORT",
            "587",
            "angka port antara 1 dan 65535",
            &mut masalah,
        );
        let tls_smtp = match nilai("SMTP_TLS").as_deref() {
            None | Some("wajib") => ModeTlsSmtp::Wajib,
            Some("tanpa") => {
                if produksi {
                    masalah.push(
                        "SMTP_TLS=tanpa tidak boleh dipakai di production: OTP dan kata sandi SMTP akan terkirim tanpa enkripsi. Hapus atau isi wajib."
                            .into(),
                    );
                }
                ModeTlsSmtp::Tanpa
            }
            Some(lain) => {
                masalah.push(format!(
                    "SMTP_TLS=\"{lain}\" tidak valid. Isi dengan wajib atau tanpa."
                ));
                ModeTlsSmtp::Wajib
            }
        };
        let smtp = if terisi_smtp == nama_smtp.len() {
            let mut v = nilai_smtp.into_iter().map(Option::unwrap);
            port_smtp.filter(|p| *p > 0).map(|port| ConfigSmtp {
                host: v.next().unwrap(),
                port,
                tls: tls_smtp,
                pengguna: v.next().unwrap(),
                kata_sandi: v.next().unwrap(),
                dari: v.next().unwrap(),
            })
        } else {
            if terisi_smtp > 0 {
                let kurang: Vec<&str> = nama_smtp
                    .iter()
                    .zip(&nilai_smtp)
                    .filter(|(_, v)| v.is_none())
                    .map(|(k, _)| *k)
                    .collect();
                masalah.push(format!(
                    "Konfigurasi SMTP tidak lengkap: isi {}.",
                    kurang.join(", ")
                ));
            }
            None
        };
        if port_smtp == Some(0) {
            masalah.push("SMTP_PORT harus antara 1 dan 65535.".into());
        }

        // SSO: wajib lengkap di production; di development boleh kosong (pakai login pengembangan).
        let nama_oidc = [
            "OIDC_ISSUER",
            "OIDC_CLIENT_ID",
            "OIDC_CLIENT_SECRET",
            "OIDC_REDIRECT_URL",
        ];
        let nilai_oidc: Vec<Option<String>> = nama_oidc.iter().map(|k| nilai(k)).collect();
        let terisi = nilai_oidc.iter().filter(|v| v.is_some()).count();
        let oidc = if terisi == nama_oidc.len() {
            let mut v = nilai_oidc.into_iter().map(Option::unwrap);
            Some(ConfigOidc {
                issuer: v.next().unwrap(),
                client_id: v.next().unwrap(),
                client_secret: v.next().unwrap(),
                redirect_url: v.next().unwrap(),
                klaim_nim: nilai("OIDC_KLAIM_NIM"),
            })
        } else {
            if produksi || terisi > 0 {
                let kurang: Vec<&str> = nama_oidc
                    .iter()
                    .zip(&nilai_oidc)
                    .filter(|(_, v)| v.is_none())
                    .map(|(k, _)| *k)
                    .collect();
                masalah.push(format!(
                    "Konfigurasi SSO tidak lengkap: isi {}.",
                    kurang.join(", ")
                ));
            }
            None
        };

        if let Some(n) = maks_body_byte {
            if !(1024..=52_428_800usize).contains(&n) {
                masalah.push(format!(
                    "MAX_BODY_BYTES={n} di luar rentang 1024 sampai 52428800."
                ));
            }
        }
        if let Some(n) = presensi_masa_simpan_hari {
            if !(30..=3650u32).contains(&n) {
                masalah.push(format!(
                    "PRESENSI_MASA_SIMPAN_HARI={n} di luar rentang 30 sampai 3650."
                ));
            }
        }
        if let Some(n) = presensi_cek_acak_persen {
            if n > 100u32 {
                masalah.push(format!(
                    "PRESENSI_CEK_ACAK_PERSEN={n} di luar rentang 0 sampai 100."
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
            lingkungan,
            batas_laju_auth_per_menit,
            presensi_masa_simpan_hari,
            presensi_cek_acak_persen,
        ) {
            (
                true,
                Some(alamat_bind),
                Some(frontend_origin),
                Some(maks_body_byte),
                Some(batas_laju_per_menit),
                Some(lingkungan),
                Some(batas_laju_auth_per_menit),
                Some(presensi_masa_simpan_hari),
                Some(presensi_cek_acak_persen),
            ) => Ok(Self {
                lingkungan,
                cookie_secure,
                batas_laju_auth_per_menit,
                batas_laju_auth_kampus_per_menit,
                batas_laju_auth_akun_per_menit,
                batas_laju_kampus_per_menit,
                jaringan_kampus,
                oidc,
                database_url,
                alamat_bind,
                proses,
                frontend_origin,
                maks_body_byte,
                batas_laju_per_menit,
                percaya_proxy,
                hsts_aktif,
                siakad_csv_dir,
                keuangan_csv_dir,
                siakad_ekspor_dir,
                database_url_sinkron,
                s3,
                smtp,
                presensi_masa_simpan_hari,
                presensi_cek_acak_persen,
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

    const DASAR: [(&str, &str); 3] = [
        ("DATABASE_URL", "postgres://x"),
        ("FRONTEND_ORIGIN", "http://localhost:5173"),
        ("APP_ENV", "development"),
    ];

    const OIDC: [(&str, &str); 4] = [
        ("OIDC_ISSUER", "https://sso.contoh.test"),
        ("OIDC_CLIENT_ID", "portal"),
        ("OIDC_CLIENT_SECRET", "rahasia-uji"),
        (
            "OIDC_REDIRECT_URL",
            "https://portal.contoh.test/api/auth/oidc/callback",
        ),
    ];

    const S3: [(&str, &str); 4] = [
        ("S3_ENDPOINT", "http://127.0.0.1:9000"),
        ("S3_BUCKET", "immersion"),
        ("S3_ACCESS_KEY", "kunci-uji"),
        ("S3_SECRET_KEY", "rahasia-s3-uji"),
    ];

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

    fn gabung<'a>(a: &[(&'a str, &'a str)], b: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut v: Vec<_> = a.to_vec();
        for (k, n) in b {
            v.retain(|(x, _)| x != k);
            v.push((k, n));
        }
        v
    }

    #[test]
    fn lengkap_memakai_nilai_bawaan() {
        let k = dari(&DASAR).unwrap();
        assert_eq!(k.alamat_bind.to_string(), "127.0.0.1:8080");
        assert_eq!(k.maks_body_byte, 1_048_576);
        assert!(!k.percaya_proxy);
        assert!(k.hsts_aktif);
        assert!(k.cookie_secure);
        assert_eq!(k.batas_laju_auth_per_menit, 120);
        assert_eq!(k.batas_laju_auth_akun_per_menit, 10);
        assert_eq!(k.batas_laju_auth_kampus_per_menit, 600);
        assert_eq!(k.batas_laju_per_menit, 600);
        assert_eq!(k.batas_laju_kampus_per_menit, 3000);
        assert!(k.jaringan_kampus.is_empty());
        assert_eq!(k.lingkungan, Lingkungan::Development);
        assert!(k.oidc.is_none());
    }

    #[test]
    fn jaringan_kampus_dibaca_sebagai_daftar_cidr_dan_yang_rusak_dilaporkan() {
        let k = dari(&gabung(
            &DASAR,
            &[("JARINGAN_KAMPUS", " 203.0.113.0/24, 2001:db8::/48 ,")],
        ))
        .unwrap();
        assert_eq!(k.jaringan_kampus.len(), 2);
        let teks = dari(&gabung(
            &DASAR,
            &[
                ("JARINGAN_KAMPUS", "0.0.0.0/0"),
                ("AUTH_RATE_LIMIT_AKUN_PER_MENIT", "0"),
            ],
        ))
        .unwrap_err()
        .to_string();
        assert!(
            teks.contains("JARINGAN_KAMPUS") && teks.contains("AUTH_RATE_LIMIT_AKUN_PER_MENIT"),
            "{teks}"
        );
    }

    #[test]
    fn proses_bawaan_semua_dan_hanya_tiga_nilai_sah() {
        assert_eq!(dari(&DASAR).unwrap().proses, Proses::Semua);
        for (nilai, harapan) in [
            ("api", Proses::Api),
            ("pekerja", Proses::Pekerja),
            ("semua", Proses::Semua),
        ] {
            let k = dari(&gabung(&DASAR, &[("PROSES", nilai)])).unwrap();
            assert_eq!(k.proses, harapan);
        }
        let galat = dari(&gabung(&DASAR, &[("PROSES", "worker")])).unwrap_err();
        assert!(
            galat.to_string().contains("api, pekerja, atau semua"),
            "{galat}"
        );
        // Api tidak menjalankan pekerjaan, pekerja tidak melayani API, semua melakukan keduanya.
        assert!(Proses::Api.jalankan_api() && !Proses::Api.jalankan_pekerjaan());
        assert!(!Proses::Pekerja.jalankan_api() && Proses::Pekerja.jalankan_pekerjaan());
        assert!(Proses::Semua.jalankan_api() && Proses::Semua.jalankan_pekerjaan());
    }
    #[test]
    fn semua_masalah_dilaporkan_sekaligus() {
        let galat = dari(&[("RATE_LIMIT_PER_MENIT", "0"), ("TRUST_PROXY", "mungkin")]).unwrap_err();
        let teks = galat.to_string();
        for nama in [
            "DATABASE_URL",
            "FRONTEND_ORIGIN",
            "APP_ENV",
            "RATE_LIMIT_PER_MENIT",
            "TRUST_PROXY",
            ".env.example",
        ] {
            assert!(teks.contains(nama), "{nama} tidak disebut: {teks}");
        }
    }

    #[test]
    fn nilai_kosong_dianggap_belum_diisi() {
        let galat = dari(&gabung(&DASAR, &[("DATABASE_URL", "   ")])).unwrap_err();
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
            let galat = dari(&gabung(&DASAR, &[("FRONTEND_ORIGIN", buruk)])).unwrap_err();
            assert!(galat.to_string().contains("FRONTEND_ORIGIN"), "{buruk}");
        }
    }

    #[test]
    fn app_env_wajib_dan_hanya_dua_nilai() {
        let tanpa: Vec<_> = DASAR
            .iter()
            .filter(|(k, _)| *k != "APP_ENV")
            .copied()
            .collect();
        assert!(dari(&tanpa)
            .unwrap_err()
            .to_string()
            .contains("APP_ENV belum diisi"));
        let galat = dari(&gabung(&DASAR, &[("APP_ENV", "staging")])).unwrap_err();
        assert!(galat.to_string().contains("APP_ENV=\"staging\""));
    }

    #[test]
    fn production_mewajibkan_sso_lengkap() {
        let galat = dari(&gabung(&DASAR, &[("APP_ENV", "production")])).unwrap_err();
        assert!(galat.to_string().contains("OIDC_ISSUER"), "{galat}");

        let lengkap = gabung(
            &gabung(&gabung(&DASAR, &[("APP_ENV", "production")]), &OIDC),
            &S3,
        );
        let k = dari(&lengkap).unwrap();
        assert_eq!(k.lingkungan, Lingkungan::Production);
        assert_eq!(k.oidc.as_ref().unwrap().client_id, "portal");
    }

    #[test]
    fn sso_setengah_terisi_dilaporkan_walau_development() {
        let galat = dari(&gabung(
            &DASAR,
            &[("OIDC_ISSUER", "https://sso.contoh.test")],
        ))
        .unwrap_err();
        let teks = galat.to_string();
        assert!(
            teks.contains("OIDC_CLIENT_ID") && teks.contains("OIDC_CLIENT_SECRET"),
            "{teks}"
        );
    }

    #[test]
    fn cookie_tidak_secure_dilarang_di_production() {
        let prod = gabung(
            &gabung(&gabung(&DASAR, &[("APP_ENV", "production")]), &OIDC),
            &S3,
        );
        let galat = dari(&gabung(&prod, &[("COOKIE_SECURE", "false")])).unwrap_err();
        assert!(galat.to_string().contains("COOKIE_SECURE"));
        assert!(dari(&gabung(&DASAR, &[("COOKIE_SECURE", "false")])).is_ok());
    }

    #[test]
    fn folder_siakad_mewajibkan_url_role_sinkron() {
        let galat = dari(&gabung(&DASAR, &[("SIAKAD_CSV_DIR", "/data/siakad")])).unwrap_err();
        assert!(galat.to_string().contains("DATABASE_URL_SINKRON"));
        let ok = dari(&gabung(
            &DASAR,
            &[
                ("SIAKAD_CSV_DIR", "/data/siakad"),
                ("DATABASE_URL_SINKRON", "postgres://s"),
            ],
        ))
        .unwrap();
        assert!(ok.siakad_csv_dir.is_some() && ok.database_url_sinkron.is_some());
        assert!(dari(&DASAR).unwrap().siakad_csv_dir.is_none());
    }

    #[test]
    fn penyimpanan_wajib_di_production_dan_lengkap_bila_diisi() {
        let prod = gabung(&gabung(&DASAR, &[("APP_ENV", "production")]), &OIDC);
        let galat = dari(&prod).unwrap_err();
        assert!(galat.to_string().contains("S3_ENDPOINT"), "{galat}");

        let setengah =
            dari(&gabung(&DASAR, &[("S3_ENDPOINT", "http://127.0.0.1:9000")])).unwrap_err();
        let teks = setengah.to_string();
        assert!(
            teks.contains("S3_BUCKET") && teks.contains("S3_SECRET_KEY"),
            "{teks}"
        );

        assert!(dari(&DASAR).unwrap().s3.is_none());
        let k = dari(&gabung(&DASAR, &S3)).unwrap();
        assert_eq!(k.s3.as_ref().unwrap().region, "us-east-1");
        assert!(!format!("{k:?}").contains("rahasia-s3-uji"));
    }

    #[test]
    fn smtp_harus_lengkap_atau_kosong_dan_rahasianya_tidak_tampil() {
        assert!(dari(&DASAR).unwrap().smtp.is_none());
        let setengah = dari(&gabung(&DASAR, &[("SMTP_HOST", "smtp.uji.test")]))
            .unwrap_err()
            .to_string();
        assert!(
            setengah.contains("SMTP_USER")
                && setengah.contains("SMTP_PASSWORD")
                && setengah.contains("SMTP_DARI"),
            "{setengah}"
        );
        let lengkap = [
            ("SMTP_HOST", "smtp.uji.test"),
            ("SMTP_USER", "pengguna-smtp-uji"),
            ("SMTP_PASSWORD", "rahasia-smtp-uji"),
            ("SMTP_DARI", "Portal <portal@uji.test>"),
        ];
        let k = dari(&gabung(&DASAR, &lengkap)).unwrap();
        assert_eq!(k.smtp.as_ref().unwrap().port, 587);
        let teks = format!("{k:?}");
        assert!(
            !teks.contains("rahasia-smtp-uji") && !teks.contains("pengguna-smtp-uji"),
            "{teks}"
        );
        let galat = dari(&gabung(
            &DASAR,
            &[
                lengkap[0],
                lengkap[1],
                lengkap[2],
                lengkap[3],
                ("SMTP_PORT", "0"),
            ],
        ))
        .unwrap_err()
        .to_string();
        assert!(galat.contains("SMTP_PORT"), "{galat}");
    }

    #[test]
    fn smtp_tanpa_tls_hanya_boleh_di_development() {
        let lengkap = [
            ("SMTP_HOST", "smtp.uji.test"),
            ("SMTP_USER", "u"),
            ("SMTP_PASSWORD", "p"),
            ("SMTP_DARI", "Portal <portal@uji.test>"),
        ];
        let dev = gabung(&DASAR, &lengkap);
        assert_eq!(dari(&dev).unwrap().smtp.unwrap().tls, ModeTlsSmtp::Wajib);
        let k = dari(&gabung(&dev, &[("SMTP_TLS", "tanpa")])).unwrap();
        assert_eq!(k.smtp.unwrap().tls, ModeTlsSmtp::Tanpa);
        assert!(dari(&gabung(&dev, &[("SMTP_TLS", "mungkin")])).is_err());

        let produksi = gabung(
            &gabung(&gabung(&DASAR, &[("APP_ENV", "production")]), &OIDC),
            &S3,
        );
        // Di production, port apa pun hanya diterima dengan TLS; juga bila SMTP belum diisi.
        for dasar in [gabung(&produksi, &lengkap), produksi.clone()] {
            for port in ["25", "587", "1025", "2525"] {
                let galat = dari(&gabung(
                    &dasar,
                    &[("SMTP_PORT", port), ("SMTP_TLS", "tanpa")],
                ))
                .unwrap_err()
                .to_string();
                assert!(galat.contains("SMTP_TLS"), "{galat}");
            }
        }
        assert!(dari(&gabung(&produksi, &lengkap)).is_ok());
    }

    #[test]
    fn rahasia_klien_tidak_muncul_di_debug() {
        let k = dari(&gabung(&DASAR, &OIDC)).unwrap();
        assert!(!format!("{k:?}").contains("rahasia-uji"));
    }
}
