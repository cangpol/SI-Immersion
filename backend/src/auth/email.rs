use std::{future::Future, pin::Pin, time::Duration};

use lettre::{
    message::{header::ContentType, Mailbox, Message},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
};
use sqlx::types::Uuid;

use crate::config::{ConfigSmtp, ModeTlsSmtp};

pub type HasilKirim<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// SATU pintu email keluar: OTP mitra dan notifikasi memakai pengirim yang sama. Isi pesan tidak pernah ditulis ke log.
pub trait PengirimEmail: Send + Sync {
    fn tersedia(&self) -> bool;

    /// Mengirim satu pesan teks biasa. Galat berupa teks tanpa kredensial.
    fn kirim_pesan<'a>(&'a self, ke: &'a str, subjek: &'a str, isi: &'a str) -> HasilKirim<'a>;

    fn kirim_otp<'a>(&'a self, ke: &'a str, kode: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            let isi = format!(
                "Kode masuk Portal Immersion UPITRA Anda: {kode}\n\nKode berlaku sebentar dan hanya untuk Anda. Jangan berikan kode ini kepada siapa pun, termasuk pihak yang mengaku dari kampus."
            );
            self.kirim_pesan(ke, "Kode masuk Portal Immersion UPITRA", &isi)
                .await
        })
    }

    fn kirim_otp_reset<'a>(&'a self, ke: &'a str, kode: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            let isi = format!(
                "Kode untuk mengatur ulang kata sandi Portal Immersion UPITRA Anda: {kode}\n\nKode berlaku sebentar dan hanya untuk Anda. Jangan berikan kode ini kepada siapa pun, termasuk pihak yang mengaku dari kampus. Bila Anda tidak meminta reset, abaikan email ini; kata sandi Anda tidak berubah."
            );
            self.kirim_pesan(ke, "Reset kata sandi Portal Immersion UPITRA", &isi)
                .await
        })
    }
}

/// HANYA untuk development: kode OTP ditulis ke log. Tidak pernah dipasang saat APP_ENV=production.
pub struct EmailLog;

impl PengirimEmail for EmailLog {
    fn tersedia(&self) -> bool {
        true
    }

    fn kirim_pesan<'a>(&'a self, ke: &'a str, subjek: &'a str, _isi: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            tracing::warn!(penerima = %ke, subjek = %subjek, "[DEV] email tidak dikirim, hanya dicatat");
            Ok(())
        })
    }

    fn kirim_otp<'a>(&'a self, ke: &'a str, kode: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            tracing::warn!(penerima = %ke, kode = %kode, "[DEV] email OTP tidak dikirim, hanya dicatat");
            Ok(())
        })
    }

    fn kirim_otp_reset<'a>(&'a self, ke: &'a str, kode: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            tracing::warn!(penerima = %ke, kode = %kode, "[DEV] email reset kata sandi tidak dikirim, hanya dicatat");
            Ok(())
        })
    }
}

pub struct EmailTidakDikonfigurasi;

impl PengirimEmail for EmailTidakDikonfigurasi {
    fn tersedia(&self) -> bool {
        false
    }

    fn kirim_pesan<'a>(&'a self, _ke: &'a str, _subjek: &'a str, _isi: &'a str) -> HasilKirim<'a> {
        Box::pin(async { Err("pengiriman email belum dikonfigurasi".to_string()) })
    }
}

/// Membangun pesan teks biasa. Dipisah dari pengiriman agar bisa diuji tanpa server SMTP.
pub fn bangun_pesan(dari: &Mailbox, ke: &str, subjek: &str, isi: &str) -> Result<Message, String> {
    let penerima: Mailbox = ke
        .parse()
        .map_err(|_| "alamat email penerima tidak valid".to_string())?;
    // Date ditambahkan otomatis oleh lettre. Message-ID memakai domain pengirim, bukan nama host kontainer.
    let id = format!("<{}@{}>", Uuid::new_v4(), dari.email.domain());
    Message::builder()
        .message_id(Some(id))
        .from(dari.clone())
        .to(penerima)
        .subject(subjek)
        .header(ContentType::TEXT_PLAIN)
        .body(isi.to_string())
        .map_err(|_| "pesan email tidak dapat disusun".to_string())
}

/// Pengirim lewat SMTP. Kredensial dari lingkungan (`ConfigSmtp`), tidak pernah di log.
pub struct EmailSmtp {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    dari: Mailbox,
}

impl EmailSmtp {
    pub fn baru(c: &ConfigSmtp) -> Result<Self, String> {
        let dari: Mailbox = c
            .dari
            .parse()
            .map_err(|_| "SMTP_DARI bukan alamat pengirim yang valid".to_string())?;
        let builder = match c.tls {
            // Hanya untuk server uji lokal; konfigurasi menolaknya di production.
            ModeTlsSmtp::Tanpa => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
                &c.host,
            )),
            ModeTlsSmtp::Wajib if c.port == 465 => {
                AsyncSmtpTransport::<Tokio1Executor>::relay(&c.host)
            }
            ModeTlsSmtp::Wajib => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&c.host),
        }
        .map_err(|_| "SMTP_HOST tidak valid".to_string())?;
        let transport = builder
            .port(c.port)
            .credentials(Credentials::new(c.pengguna.clone(), c.kata_sandi.clone()))
            .timeout(Some(Duration::from_secs(20)))
            .build();
        Ok(Self { transport, dari })
    }
}

impl PengirimEmail for EmailSmtp {
    fn tersedia(&self) -> bool {
        true
    }

    fn kirim_pesan<'a>(&'a self, ke: &'a str, subjek: &'a str, isi: &'a str) -> HasilKirim<'a> {
        Box::pin(async move {
            let pesan = bangun_pesan(&self.dari, ke, subjek, isi)?;
            self.transport
                .send(pesan)
                .await
                .map(|_| ())
                .map_err(|e| format!("server SMTP menolak atau tidak terjangkau: {e}"))
        })
    }
}

/// Satu email uji lewat pengirim dan konfigurasi yang sama dengan aplikasi (`immersion-backend --uji-email`). Tanpa
/// SMTP lengkap tidak ada jalan pintas ke log: itu bukan uji kirim.
pub async fn uji_kirim(smtp: Option<&ConfigSmtp>, ke: &str) -> Result<(), String> {
    let c = smtp.ok_or_else(|| {
        "SMTP belum dikonfigurasi: isi SMTP_HOST, SMTP_USER, SMTP_PASSWORD, dan SMTP_DARI."
            .to_string()
    })?;
    EmailSmtp::baru(c)?
        .kirim_pesan(
            ke,
            "Uji kirim Portal Immersion UPITRA",
            "Ini email uji dari Portal Immersion UPITRA. Bila Anda menerimanya, pengiriman SMTP berfungsi.\n\nPeriksa header Authentication-Results untuk hasil SPF, DKIM, dan DMARC.",
        )
        .await
}

#[cfg(test)]
mod tes {
    use super::*;

    fn dari() -> Mailbox {
        "Portal Immersion <portal@uji.test>".parse().unwrap()
    }

    #[test]
    fn pesan_berisi_penerima_subjek_dan_isi_teks_biasa() {
        let m = bangun_pesan(
            &dari(),
            "mahasiswa@uji.test",
            "Pengingat logbook",
            "Isi logbook minggu ini.\nhttps://portal.uji.test/",
        )
        .unwrap();
        let teks = String::from_utf8(m.formatted()).unwrap();
        assert!(teks.contains("To: mahasiswa@uji.test"), "{teks}");
        assert!(teks.contains("Subject: Pengingat logbook"), "{teks}");
        assert!(teks.contains("text/plain"), "{teks}");
        assert!(teks.contains("https://portal.uji.test/"), "{teks}");
    }

    #[test]
    fn alamat_penerima_rusak_ditolak_tanpa_membocorkan_isinya() {
        let galat = bangun_pesan(&dari(), "bukan-alamat", "S", "I").unwrap_err();
        assert!(!galat.contains("bukan-alamat"));
    }

    #[test]
    fn pengirim_smtp_menolak_pengirim_atau_host_rusak() {
        let dasar = ConfigSmtp {
            host: "smtp.uji.test".into(),
            port: 587,
            tls: ModeTlsSmtp::Wajib,
            pengguna: "u".into(),
            kata_sandi: "rahasia-smtp-uji".into(),
            dari: "bukan alamat".into(),
        };
        let galat = EmailSmtp::baru(&dasar).err().unwrap();
        assert!(!galat.contains("rahasia-smtp-uji"));
    }
}
