use std::{future::Future, pin::Pin};

/// Pengirim email OTP. Implementasi SMTP menyusul setelah server dan kredensial SMTP tersedia;
/// sebelum itu production memakai `EmailTidakDikonfigurasi` (login mitra menjawab 503 dengan pesan jelas).
pub trait PengirimEmail: Send + Sync {
    fn tersedia(&self) -> bool;

    fn kirim_otp<'a>(
        &'a self,
        ke: &'a str,
        kode: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;
}

/// HANYA untuk development: kode OTP ditulis ke log. Tidak pernah dipasang saat APP_ENV=production.
pub struct EmailLog;

impl PengirimEmail for EmailLog {
    fn tersedia(&self) -> bool {
        true
    }

    fn kirim_otp<'a>(
        &'a self,
        ke: &'a str,
        kode: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            tracing::warn!(penerima = %ke, kode = %kode, "[DEV] email OTP tidak dikirim, hanya dicatat");
            Ok(())
        })
    }
}

pub struct EmailTidakDikonfigurasi;

impl PengirimEmail for EmailTidakDikonfigurasi {
    fn tersedia(&self) -> bool {
        false
    }

    fn kirim_otp<'a>(
        &'a self,
        _ke: &'a str,
        _kode: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async { Err("pengiriman email belum dikonfigurasi".to_string()) })
    }
}
