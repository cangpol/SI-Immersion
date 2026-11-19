//! Pekerja notifikasi (M7). Kejadian dicatat sekali di `antrean_notifikasi`; pekerja ini membaca antrean itu dalam dua
//! tahap, keduanya `FOR UPDATE SKIP LOCKED` sehingga beberapa pekerja (atau beberapa instance) boleh berjalan serentak
//! tanpa saling menimpa:
//!
//! 1. Memecah penerima: penerima beralamat PERAN dipecah menjadi orang dengan menyaring cakupan memakai aturan yang
//!    sama dengan `peran_boleh_lihat_berkas`, jadi Kaprodi prodi lain atau PIC mitra lain tidak ikut menerima. Satu baris
//!    `pengiriman_notifikasi` dibuat per orang dan kanal (unik).
//! 2. Mengirim: satu baris per transaksi. Kunci baris ditahan selama pengiriman dan dilepas saat commit, jadi pekerja
//!    lain melewatinya. Gagal: dicoba lagi dengan jeda 2, 4, 8, 16 menit, lalu gagal permanen pada percobaan kelima.
//!
//! Batas yang tidak bisa dihilangkan tanpa kunci idempotensi di penyedia: bila proses mati SESUDAH pesan keluar tetapi
//! SEBELUM commit, pesan itu dikirim ulang. Jaminan "tidak dua kali" berlaku untuk pekerja serentak, bukan kegagalan di
//! tengah kirim.
//!
//! Notifikasi hanya memberi tahu: setiap pesan berisi tautan ke aplikasi dan tidak pernah memuat token atau aksi.

use std::{sync::Arc, time::Duration};

use sqlx::{types::Uuid, PgPool};

use crate::{
    auth::email::PengirimEmail,
    auth::{
        cakupan::{muat_objek_berkas, peran_boleh_lihat_berkas},
        peran::{Cakupan, PeranBerlaku},
        Peran,
    },
    integrations::whatsapp::PengirimWhatsapp,
};

/// Percobaan kirim paling banyak sebelum pengiriman dianggap gagal permanen.
pub const MAKS_PERCOBAAN: i16 = 5;
const BATAS_PER_PUTARAN: usize = 200;
const WAKTU_HABIS_KIRIM: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kanal {
    Email,
    Whatsapp,
}

impl Kanal {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Whatsapp => "whatsapp",
        }
    }
}

/// Kanal luar menurut jenis kejadian (tabel "Notifikasi dan SLA" di spesifikasi). Kanal "aplikasi" tidak butuh
/// pengiriman: Inbox dan layar peringatan diturunkan dari data. Jenis yang tidak terdaftar memakai email.
pub fn kanal_untuk(jenis: &str) -> &'static [Kanal] {
    match jenis {
        "pengingat_logbook" => &[Kanal::Whatsapp],
        "dikembalikan" | "survei" => &[Kanal::Email, Kanal::Whatsapp],
        "peringatan_dini" | "peringatan_dini_eskalasi" => &[],
        _ => &[Kanal::Email],
    }
}

fn subjek_untuk(jenis: &str) -> &'static str {
    if jenis.starts_with("kasus_") {
        "Kasus Immersion yang perlu perhatian Anda"
    } else if jenis.starts_with("kunjungan_") {
        "Kunjungan Immersion"
    } else {
        "Pemberitahuan Portal Immersion UPITRA"
    }
}

/// Jeda sebelum percobaan berikutnya, dalam menit, sesudah percobaan ke-`gagal_ke` yang gagal: 2, 4, 8, 16.
pub fn jeda_menit(gagal_ke: i16) -> i32 {
    1_i32 << gagal_ke.clamp(1, 10)
}

fn tautan_lengkap(basis: &str, tautan: Option<&str>) -> String {
    format!("{}{}", basis.trim_end_matches('/'), tautan.unwrap_or("/"))
}

fn isi_email(nama: &str, pesan: &str, url: &str) -> String {
    format!(
        "Yth. {nama},\n\n{pesan}\n\nBuka aplikasi: {url}\n\nPesan ini hanya pemberitahuan. Semua tindakan dilakukan di dalam aplikasi; portal tidak pernah meminta kata sandi atau kode lewat email."
    )
}

fn isi_whatsapp(pesan: &str, url: &str) -> String {
    format!("{pesan}\n{url}")
}

fn ringkas_galat(g: &str) -> String {
    g.replace(['\n', '\r'], " ").chars().take(300).collect()
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HasilPutaran {
    pub dipecah: usize,
    pub terkirim: usize,
    pub dicoba_lagi: usize,
    pub gagal_permanen: usize,
}

#[derive(Clone)]
pub struct Pekerja {
    db: PgPool,
    email: Arc<dyn PengirimEmail>,
    whatsapp: Arc<dyn PengirimWhatsapp>,
    /// Alamat dasar aplikasi (FRONTEND_ORIGIN), tanpa garis miring di akhir.
    basis_url: String,
}

impl Pekerja {
    pub fn baru(
        db: PgPool,
        email: Arc<dyn PengirimEmail>,
        whatsapp: Arc<dyn PengirimWhatsapp>,
        basis_url: String,
    ) -> Self {
        Self {
            db,
            email,
            whatsapp,
            basis_url,
        }
    }

    /// Satu putaran penuh: pecah semua notifikasi baru, lalu kirim yang jatuh tempo (dibatasi per putaran).
    pub async fn putaran(&self) -> Result<HasilPutaran, sqlx::Error> {
        let dipecah = self.pecah_penerima().await?;
        let mut hasil = self.kirim_tertunda().await?;
        hasil.dipecah = dipecah;
        Ok(hasil)
    }

    /// Tahap 1. Mengembalikan jumlah notifikasi yang dipecah oleh pekerja ini.
    pub async fn pecah_penerima(&self) -> Result<usize, sqlx::Error> {
        let mut jumlah = 0;
        for _ in 0..BATAS_PER_PUTARAN {
            let mut tx = self.db.begin().await?;
            let Some(n) = sqlx::query!(
                "SELECT id, jenis, berkas_id, penerima_peran::text AS penerima_peran, penerima_pengguna_id
                 FROM antrean_notifikasi WHERE diproses_pada IS NULL
                 ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED"
            )
            .fetch_optional(&mut *tx)
            .await?
            else {
                break;
            };

            let mut penerima: Vec<Uuid> = Vec::new();
            if let Some(orang) = n.penerima_pengguna_id {
                penerima.push(orang);
            }
            if let Some(peran) = &n.penerima_peran {
                penerima.extend(penerima_peran(&mut tx, peran, n.berkas_id).await?);
            }
            penerima.sort();
            penerima.dedup();

            for kanal in kanal_untuk(&n.jenis) {
                for orang in &penerima {
                    // Email: semua akun punya alamat. WhatsApp: hanya yang punya nomor (dan karenanya persetujuan).
                    sqlx::query!(
                        "INSERT INTO pengiriman_notifikasi (notifikasi_id, penerima_id, kanal)
                         SELECT $1, u.id, $3::text::kanal_notifikasi FROM pengguna u
                         WHERE u.id = $2 AND u.aktif AND ($3 = 'email' OR u.nomor_whatsapp IS NOT NULL)
                         ON CONFLICT (notifikasi_id, penerima_id, kanal) DO NOTHING",
                        n.id,
                        orang,
                        kanal.sebagai_str()
                    )
                    .execute(&mut *tx)
                    .await?;
                }
            }
            sqlx::query!(
                "UPDATE antrean_notifikasi SET diproses_pada = now() WHERE id = $1",
                n.id
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            jumlah += 1;
        }
        Ok(jumlah)
    }

    /// Tahap 2. Mengirim pengiriman yang jatuh tempo, satu per transaksi, sampai habis atau batas putaran.
    pub async fn kirim_tertunda(&self) -> Result<HasilPutaran, sqlx::Error> {
        let mut hasil = HasilPutaran::default();
        for _ in 0..BATAS_PER_PUTARAN {
            let mut tx = self.db.begin().await?;
            let Some(p) = sqlx::query!(
                r#"SELECT p.id, p.kanal::text AS "kanal!", p.percobaan, n.jenis, n.pesan, n.tautan,
                          u.nama, u.email, u.aktif, u.nomor_whatsapp
                   FROM pengiriman_notifikasi p
                   JOIN antrean_notifikasi n ON n.id = p.notifikasi_id
                   JOIN pengguna u ON u.id = p.penerima_id
                   WHERE p.status = 'menunggu' AND p.coba_lagi_pada <= now()
                   ORDER BY p.id LIMIT 1
                   FOR UPDATE OF p SKIP LOCKED"#
            )
            .fetch_optional(&mut *tx)
            .await?
            else {
                break;
            };

            let url = tautan_lengkap(&self.basis_url, p.tautan.as_deref());
            let hasil_kirim: Result<(), String> = if !p.aktif {
                Err("penerima sudah tidak aktif".into())
            } else if p.kanal == "whatsapp" {
                match &p.nomor_whatsapp {
                    Some(nomor) => {
                        let isi = isi_whatsapp(&p.pesan, &url);
                        match tokio::time::timeout(
                            WAKTU_HABIS_KIRIM,
                            self.whatsapp.kirim(nomor, &isi),
                        )
                        .await
                        {
                            Ok(r) => r,
                            Err(_) => Err("waktu habis saat mengirim WhatsApp".into()),
                        }
                    }
                    None => Err("penerima tidak punya nomor WhatsApp lagi".into()),
                }
            } else {
                let isi = isi_email(&p.nama, &p.pesan, &url);
                match tokio::time::timeout(
                    WAKTU_HABIS_KIRIM,
                    self.email
                        .kirim_pesan(&p.email, subjek_untuk(&p.jenis), &isi),
                )
                .await
                {
                    Ok(r) => r,
                    Err(_) => Err("waktu habis saat mengirim email".into()),
                }
            };

            match hasil_kirim {
                Ok(()) => {
                    sqlx::query!(
                        "UPDATE pengiriman_notifikasi SET status = 'terkirim', dikirim_pada = now(),
                                percobaan = percobaan + 1, galat = NULL WHERE id = $1",
                        p.id
                    )
                    .execute(&mut *tx)
                    .await?;
                    hasil.terkirim += 1;
                }
                Err(galat) => {
                    let galat = ringkas_galat(&galat);
                    let ke = p.percobaan + 1;
                    // Penerima yang sudah tidak aktif atau tanpa nomor tidak akan membaik dengan mencoba lagi.
                    let permanen = ke >= MAKS_PERCOBAAN
                        || !p.aktif
                        || p.nomor_whatsapp.is_none() && p.kanal == "whatsapp";
                    if permanen {
                        sqlx::query!(
                            "UPDATE pengiriman_notifikasi SET status = 'gagal', percobaan = $2, galat = $3 WHERE id = $1",
                            p.id,
                            ke,
                            galat
                        )
                        .execute(&mut *tx)
                        .await?;
                        hasil.gagal_permanen += 1;
                        tracing::error!(pengiriman = p.id, kanal = %p.kanal, "notifikasi gagal dikirim permanen");
                    } else {
                        sqlx::query!(
                            "UPDATE pengiriman_notifikasi SET percobaan = $2, galat = $3,
                                    coba_lagi_pada = now() + make_interval(mins => $4) WHERE id = $1",
                            p.id,
                            ke,
                            galat,
                            jeda_menit(ke)
                        )
                        .execute(&mut *tx)
                        .await?;
                        hasil.dicoba_lagi += 1;
                        tracing::warn!(pengiriman = p.id, kanal = %p.kanal, percobaan = ke, "notifikasi gagal dikirim, akan dicoba lagi");
                    }
                }
            }
            tx.commit().await?;
        }
        Ok(hasil)
    }
}

/// Orang pemegang `peran` yang boleh melihat berkasnya. Tanpa berkas hanya peran tingkat universitas (tanpa cakupan)
/// yang menerima; peran bercakupan tanpa berkas dilewati karena tidak jelas cakupannya.
async fn penerima_peran(
    tx: &mut sqlx::PgConnection,
    peran: &str,
    berkas_id: Option<Uuid>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let baris = sqlx::query!(
        r#"SELECT pp.pengguna_id, pp.prodi_id, pp.fakultas, pp.mitra_id
           FROM peran_pengguna pp JOIN pengguna u ON u.id = pp.pengguna_id
           WHERE pp.peran = $1::text::peran AND u.aktif
             AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())"#,
        peran
    )
    .fetch_all(&mut *tx)
    .await?;
    let objek = match berkas_id {
        Some(b) => muat_objek_berkas(&mut *tx, b).await.ok(),
        None => None,
    };
    let mut hasil = Vec::new();
    for b in baris {
        let cakupan = match (b.prodi_id, b.fakultas, b.mitra_id) {
            (Some(p), _, _) => Cakupan::Prodi(p),
            (_, Some(f), _) => Cakupan::Fakultas(f),
            (_, _, Some(m)) => Cakupan::Mitra(m),
            _ => Cakupan::Global,
        };
        let boleh = match (&objek, &cakupan) {
            (Some(o), _) => {
                let nama = peran_dari_str(peran);
                nama.is_some_and(|nama| {
                    peran_boleh_lihat_berkas(
                        b.pengguna_id,
                        &PeranBerlaku {
                            peran: nama,
                            cakupan: cakupan.clone(),
                        },
                        o,
                    )
                })
            }
            // Tanpa berkas: hanya peran tanpa cakupan.
            (None, Cakupan::Global) => berkas_id.is_none(),
            (None, _) => false,
        };
        if boleh {
            hasil.push(b.pengguna_id);
        }
    }
    Ok(hasil)
}

fn peran_dari_str(s: &str) -> Option<Peran> {
    [
        Peran::Mahasiswa,
        Peran::DosenPembimbing,
        Peran::Kaprodi,
        Peran::Dekan,
        Peran::PicMitra,
        Peran::MentorMitra,
        Peran::StafBiroImmersion,
        Peran::KepalaBiroImmersion,
        Peran::BiroKerjaSama,
        Peran::WrAkademik,
        Peran::Rektor,
        Peran::Baa,
        Peran::BiroKeuangan,
        Peran::BiroKemahasiswaan,
        Peran::Lpm,
        Peran::BiroIt,
    ]
    .into_iter()
    .find(|p| p.sebagai_str() == s)
}

/// Menjalankan pekerja tiap `jeda`. Galat satu putaran dicatat dan putaran berikutnya tetap berjalan.
pub fn jalankan_berkala(pekerja: Pekerja, jeda: Duration) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(jeda);
        loop {
            tick.tick().await;
            match pekerja.putaran().await {
                Ok(h) if h != HasilPutaran::default() => {
                    tracing::info!(
                        dipecah = h.dipecah,
                        terkirim = h.terkirim,
                        dicoba_lagi = h.dicoba_lagi,
                        gagal_permanen = h.gagal_permanen,
                        "putaran pekerja notifikasi"
                    );
                }
                Ok(_) => {}
                Err(e) => tracing::error!(error = %e, "putaran pekerja notifikasi gagal"),
            }
        }
    });
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn kanal_mengikuti_tabel_notifikasi() {
        assert_eq!(kanal_untuk("pengingat_logbook"), &[Kanal::Whatsapp]);
        assert_eq!(
            kanal_untuk("dikembalikan"),
            &[Kanal::Email, Kanal::Whatsapp]
        );
        assert_eq!(kanal_untuk("survei"), &[Kanal::Email, Kanal::Whatsapp]);
        assert_eq!(kanal_untuk("kasus_dibuka"), &[Kanal::Email]);
        assert_eq!(kanal_untuk("kunjungan_dijadwalkan"), &[Kanal::Email]);
        assert_eq!(kanal_untuk("jenis_belum_terdaftar"), &[Kanal::Email]);
        // Peringatan dini hanya di aplikasi.
        assert!(kanal_untuk("peringatan_dini").is_empty());
        assert!(kanal_untuk("peringatan_dini_eskalasi").is_empty());
    }

    #[test]
    fn jeda_berlipat_dua_per_percobaan() {
        assert_eq!((1..=4).map(jeda_menit).collect::<Vec<_>>(), [2, 4, 8, 16]);
    }

    #[test]
    fn tautan_selalu_ada_dan_tidak_menggandakan_garis_miring() {
        assert_eq!(
            tautan_lengkap("https://portal.uji.test", None),
            "https://portal.uji.test/"
        );
        assert_eq!(
            tautan_lengkap(
                "https://portal.uji.test/",
                Some("/modul/monitoring/kasus/1")
            ),
            "https://portal.uji.test/modul/monitoring/kasus/1"
        );
    }

    #[test]
    fn isi_pesan_memuat_tautan_dan_tidak_meminta_tindakan_lewat_email() {
        let e = isi_email("Budi", "Ada kasus baru.", "https://portal.uji.test/");
        assert!(
            e.contains("https://portal.uji.test/")
                && e.contains("Ada kasus baru.")
                && e.contains("Yth. Budi")
        );
        assert!(e.contains("tidak pernah meminta kata sandi"));
        assert!(isi_whatsapp("Isi logbook.", "https://portal.uji.test/")
            .contains("https://portal.uji.test/"));
    }

    #[test]
    fn galat_dipotong_dan_satu_baris() {
        let g = ringkas_galat(&format!("baris1\nbaris2 {}", "x".repeat(500)));
        assert!(!g.contains('\n') && g.chars().count() == 300);
    }

    #[test]
    fn semua_peran_dikenali_dari_namanya() {
        for p in [
            Peran::Kaprodi,
            Peran::PicMitra,
            Peran::KepalaBiroImmersion,
            Peran::BiroIt,
        ] {
            assert_eq!(peran_dari_str(p.sebagai_str()), Some(p));
        }
        assert_eq!(peran_dari_str("tidak_ada"), None);
    }
}
