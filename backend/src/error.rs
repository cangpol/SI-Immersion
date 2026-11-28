use axum::{
    extract::{rejection::JsonRejection, FromRequest, Request},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{de::DeserializeOwned, Serialize};
use utoipa::ToSchema;

/// Isi semua respons galat API: `{ "kode": "...", "pesan": "..." }`.
/// Pesan berbahasa Indonesia dan menjelaskan cara memperbaiki.
#[derive(Debug, Serialize, ToSchema)]
pub struct BodyGalat {
    /// Kode stabil untuk dibaca program, snake_case.
    pub kode: String,
    /// Penjelasan untuk pengguna.
    pub pesan: String,
}

/// Satu-satunya tipe galat yang boleh keluar dari handler.
#[derive(Debug)]
pub enum GalatApi {
    PermintaanTidakValid(String),
    BelumMasuk,
    KredensialSalah,
    OtpSalah,
    /// Jeda bertahap login mitra untuk akun ini dari alamat ini (429, dengan Retry-After).
    PercobaanDitahan {
        detik: u64,
    },
    /// Terlalu banyak kode OTP diterbitkan untuk satu akun dalam satu jam (429, dengan Retry-After).
    OtpTerlaluSering {
        detik: u64,
    },
    /// Batas laju login per akun + IP (429, dengan Retry-After).
    BatasAkun {
        detik: u64,
    },
    CsrfTidakValid,
    /// Akun masih memakai kata sandi sementara; hanya ganti kata sandi dan keluar yang diizinkan.
    WajibGantiSandi,
    Dilarang(String),
    TidakDitemukan(String),
    /// Data pernah ada tetapi sudah dihapus dengan sengaja (mis. foto presensi setelah masa simpan).
    SudahDihapus(String),
    MetodeTidakDiizinkan,
    Konflik(String),
    UrutanTidakSah(String),
    AksiTidakTersedia(String),
    PrasyaratBelumTerpenuhi(Vec<String>),
    /// SKS lulus di bawah batas universitas (`periode.min_sks_lulus`). Kodenya huruf besar sesuai spesifikasi.
    SksBelumCukup(String),
    IsiTerlaluBesar,
    JenisIsiTidakDidukung,
    DataTidakValid(String),
    TerlaluBanyakPermintaan,
    Internal,
    DbTidakSiap,
    LayananTidakTersedia,
    /// Sistem luar (mis. SIAKAD) gagal; pesan menjelaskan apa yang dapat diperbaiki tanpa membocorkan detail teknis.
    LayananLuarGagal(String),
}

impl GalatApi {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::PermintaanTidakValid(_) => StatusCode::BAD_REQUEST,
            Self::BelumMasuk | Self::KredensialSalah | Self::OtpSalah => StatusCode::UNAUTHORIZED,
            Self::Dilarang(_) | Self::CsrfTidakValid | Self::WajibGantiSandi => {
                StatusCode::FORBIDDEN
            }
            Self::TidakDitemukan(_) => StatusCode::NOT_FOUND,
            Self::SudahDihapus(_) => StatusCode::GONE,
            Self::MetodeTidakDiizinkan => StatusCode::METHOD_NOT_ALLOWED,
            Self::Konflik(_)
            | Self::UrutanTidakSah(_)
            | Self::AksiTidakTersedia(_)
            | Self::SksBelumCukup(_) => StatusCode::CONFLICT,
            Self::IsiTerlaluBesar => StatusCode::PAYLOAD_TOO_LARGE,
            Self::JenisIsiTidakDidukung => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::DataTidakValid(_) | Self::PrasyaratBelumTerpenuhi(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::TerlaluBanyakPermintaan
            | Self::PercobaanDitahan { .. }
            | Self::OtpTerlaluSering { .. }
            | Self::BatasAkun { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::DbTidakSiap | Self::LayananTidakTersedia | Self::LayananLuarGagal(_) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
        }
    }

    pub fn kode(&self) -> &'static str {
        match self {
            Self::PermintaanTidakValid(_) => "permintaan_tidak_valid",
            Self::BelumMasuk => "belum_masuk",
            Self::KredensialSalah => "kredensial_salah",
            Self::OtpSalah => "otp_salah",
            Self::PercobaanDitahan { .. } => "percobaan_ditahan",
            Self::OtpTerlaluSering { .. } => "otp_terlalu_sering",
            Self::BatasAkun { .. } => "terlalu_banyak_permintaan",
            Self::CsrfTidakValid => "csrf_tidak_valid",
            Self::WajibGantiSandi => "wajib_ganti_sandi",
            Self::Dilarang(_) => "dilarang",
            Self::TidakDitemukan(_) => "tidak_ditemukan",
            Self::SudahDihapus(_) => "sudah_dihapus",
            Self::MetodeTidakDiizinkan => "metode_tidak_diizinkan",
            Self::Konflik(_) => "konflik",
            Self::UrutanTidakSah(_) => "urutan_tidak_sah",
            Self::AksiTidakTersedia(_) => "aksi_tidak_tersedia",
            Self::SksBelumCukup(_) => "SKS_BELUM_CUKUP",
            Self::PrasyaratBelumTerpenuhi(_) => "prasyarat_belum_terpenuhi",
            Self::IsiTerlaluBesar => "isi_terlalu_besar",
            Self::JenisIsiTidakDidukung => "jenis_isi_tidak_didukung",
            Self::DataTidakValid(_) => "data_tidak_valid",
            Self::TerlaluBanyakPermintaan => "terlalu_banyak_permintaan",
            Self::Internal => "kesalahan_server",
            Self::DbTidakSiap => "db_tidak_siap",
            Self::LayananTidakTersedia => "layanan_tidak_tersedia",
            Self::LayananLuarGagal(_) => "layanan_luar_gagal",
        }
    }

    pub fn pesan(&self) -> String {
        match self {
            Self::PermintaanTidakValid(p) | Self::Dilarang(p) | Self::TidakDitemukan(p) | Self::SudahDihapus(p) | Self::Konflik(p)
            | Self::DataTidakValid(p) | Self::UrutanTidakSah(p) | Self::AksiTidakTersedia(p) | Self::LayananLuarGagal(p)
            | Self::SksBelumCukup(p) => p.clone(),
            Self::PrasyaratBelumTerpenuhi(daftar) => format!(
                "Syarat belum terpenuhi: {}. Lengkapi syarat tersebut lalu ajukan kembali.",
                daftar.join("; ")
            ),
            Self::BelumMasuk => "Sesi tidak ditemukan atau sudah berakhir. Masuk kembali lewat halaman login.".into(),
            Self::KredensialSalah => "Email atau kata sandi salah. Periksa kembali; setelah 5 kali salah, percobaan dari jaringan Anda ditahan sebentar.".into(),
            Self::OtpSalah => "Kode OTP salah atau sudah kedaluwarsa. Periksa kode di email Anda, atau masuk ulang untuk meminta kode baru.".into(),
            Self::PercobaanDitahan { detik } => format!("Terlalu banyak percobaan gagal untuk akun ini dari jaringan Anda. Coba lagi dalam {} menit.", detik.div_ceil(60)),
            Self::OtpTerlaluSering { detik } => format!("Kode untuk akun ini sudah terlalu sering diminta. Pakai kode terakhir di email Anda, atau coba lagi dalam {} menit.", detik.div_ceil(60)),
            Self::BatasAkun { detik } => format!("Terlalu banyak percobaan masuk untuk akun ini. Tunggu {detik} detik lalu coba lagi."),
            Self::CsrfTidakValid => "Token CSRF tidak ada atau tidak cocok. Muat ulang halaman lalu ulangi aksinya.".into(),
            Self::WajibGantiSandi => "Anda masih memakai kata sandi sementara. Ganti dulu kata sandinya sebelum memakai portal.".into(),
            Self::MetodeTidakDiizinkan => {
                "Metode HTTP ini tidak tersedia untuk alamat tersebut. Periksa dokumentasi API di /api/docs/openapi.json.".into()
            }
            Self::IsiTerlaluBesar => {
                "Isi permintaan melebihi batas ukuran. Kecilkan data yang dikirim; untuk berkas, maksimal 5 MB.".into()
            }
            Self::JenisIsiTidakDidukung => {
                "Jenis isi tidak didukung. Kirim data JSON dengan header Content-Type: application/json.".into()
            }
            Self::TerlaluBanyakPermintaan => {
                "Terlalu banyak permintaan dalam waktu singkat. Tunggu beberapa saat lalu coba lagi.".into()
            }
            Self::Internal => {
                "Terjadi kesalahan di server. Coba lagi sebentar lagi; bila berulang, hubungi Biro IT dengan menyebut kode permintaan (header X-Request-Id).".into()
            }
            Self::DbTidakSiap => {
                "Database belum dapat dihubungi. Pastikan PostgreSQL berjalan dan DATABASE_URL benar, lalu coba lagi.".into()
            }
            Self::LayananTidakTersedia => "Layanan sedang tidak tersedia. Coba lagi beberapa saat lagi.".into(),
        }
    }

    /// Galat generik untuk respons berstatus galat yang dibuat komponen lain (mis. pembatas laju, batas body).
    pub fn dari_status(status: StatusCode) -> Self {
        match status {
            StatusCode::BAD_REQUEST => Self::PermintaanTidakValid(
                "Permintaan tidak dapat dibaca. Periksa format data yang dikirim, lalu kirim ulang.".into(),
            ),
            StatusCode::UNAUTHORIZED => Self::BelumMasuk,
            StatusCode::FORBIDDEN => Self::Dilarang("Anda tidak berhak melakukan aksi ini.".into()),
            StatusCode::NOT_FOUND => Self::TidakDitemukan(
                "Alamat atau data tidak ditemukan. Periksa kembali alamatnya atau kembali ke beranda.".into(),
            ),
            StatusCode::METHOD_NOT_ALLOWED => Self::MetodeTidakDiizinkan,
            StatusCode::CONFLICT => Self::Konflik("Permintaan bertabrakan dengan data yang ada.".into()),
            StatusCode::PAYLOAD_TOO_LARGE => Self::IsiTerlaluBesar,
            StatusCode::UNSUPPORTED_MEDIA_TYPE => Self::JenisIsiTidakDidukung,
            StatusCode::UNPROCESSABLE_ENTITY => {
                Self::DataTidakValid("Data yang dikirim tidak memenuhi aturan. Periksa isian lalu kirim ulang.".into())
            }
            StatusCode::TOO_MANY_REQUESTS => Self::TerlaluBanyakPermintaan,
            StatusCode::SERVICE_UNAVAILABLE => Self::LayananTidakTersedia,
            s if s.is_client_error() => Self::PermintaanTidakValid(
                "Permintaan tidak dapat diproses. Periksa data yang dikirim, lalu kirim ulang.".into(),
            ),
            _ => Self::Internal,
        }
    }
}

impl IntoResponse for GalatApi {
    fn into_response(self) -> Response {
        let body = BodyGalat {
            kode: self.kode().into(),
            pesan: self.pesan(),
        };
        let mut res = (self.status(), Json(body)).into_response();
        if let Self::PercobaanDitahan { detik }
        | Self::OtpTerlaluSering { detik }
        | Self::BatasAkun { detik } = self
        {
            res.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(detik.max(1)));
        }
        res
    }
}

impl From<sqlx::Error> for GalatApi {
    fn from(e: sqlx::Error) -> Self {
        // Detail teknis hanya ke log, tidak ke klien.
        if let sqlx::Error::RowNotFound = e {
            return Self::TidakDitemukan("Data yang dicari tidak ditemukan.".into());
        }
        if matches!(
            e,
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_)
        ) {
            tracing::error!(error = %e, "database tidak terjangkau");
            return Self::DbTidakSiap;
        }
        if let Some(db) = e.as_database_error() {
            let kode = db.code().map(|c| c.to_string()).unwrap_or_default();
            tracing::warn!(kode = %kode, constraint = ?db.constraint(), pesan = %db.message(), "galat database");
            match kode.as_str() {
                "23505" => {
                    return Self::Konflik(
                        "Data dengan nilai yang sama sudah ada. Periksa kembali isian, atau buka data yang sudah ada.".into(),
                    )
                }
                "23503" | "23502" | "23514" | "23000" => {
                    return Self::DataTidakValid(
                        "Data melanggar aturan integritas. Periksa isian dan keterkaitannya dengan data lain, lalu coba lagi.".into(),
                    )
                }
                _ => {}
            }
        }
        tracing::error!(error = %e, "galat database tak terduga");
        Self::Internal
    }
}

impl From<JsonRejection> for GalatApi {
    fn from(r: JsonRejection) -> Self {
        match r {
            JsonRejection::JsonDataError(e) => Self::DataTidakValid(format!(
                "Isi permintaan tidak sesuai format yang diharapkan. Periksa nama dan tipe tiap field, lalu kirim ulang. Detail: {}",
                e.body_text()
            )),
            JsonRejection::JsonSyntaxError(_) => Self::PermintaanTidakValid(
                "JSON yang dikirim rusak. Periksa tanda kurung, koma, dan tanda kutipnya, lalu kirim ulang.".into(),
            ),
            JsonRejection::MissingJsonContentType(_) => Self::JenisIsiTidakDidukung,
            other if other.status() == StatusCode::PAYLOAD_TOO_LARGE => Self::IsiTerlaluBesar,
            _ => Self::PermintaanTidakValid("Isi permintaan tidak dapat dibaca. Kirim ulang datanya.".into()),
        }
    }
}

/// Pengganti `axum::Json` untuk masukan: galat parsing keluar dalam format `{kode, pesan}`.
pub struct JsonAman<T>(pub T);

impl<S, T> FromRequest<S> for JsonAman<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = GalatApi;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(v)) => Ok(Self(v)),
            Err(r) => Err(r.into()),
        }
    }
}
