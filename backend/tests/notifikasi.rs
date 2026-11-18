//! Tes pekerja notifikasi (M7, irisan D): satu notifikasi tidak terkirim dua kali walau dua pekerja berjalan, pemecahan
//! penerima menurut cakupan, kanal, coba ulang, tautan, dan nomor WhatsApp. Butuh PostgreSQL.

mod common;

use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::{panggil, pengguna_dengan_sesi, Sesi};
use immersion_backend::{
    auth::email::PengirimEmail,
    integrations::whatsapp::PengirimWhatsapp,
    jobs::notifikasi::{Pekerja, MAKS_PERCOBAAN},
};
use serde_json::json;
use sqlx::{types::Uuid, PgPool};

const BASIS: &str = "https://portal.uji.test";

type Hasil<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Email palsu: mencatat pesan, bisa lambat (memperlebar peluang balapan antar pekerja), dan bisa gagal beberapa kali.
#[derive(Default)]
struct EmailPalsu {
    terkirim: Mutex<Vec<(String, String, String)>>,
    sisa_gagal: Mutex<HashMap<String, u32>>,
    selalu_gagal: bool,
    jeda_ms: u64,
}

impl EmailPalsu {
    fn lambat(jeda_ms: u64) -> Arc<Self> {
        Arc::new(Self {
            jeda_ms,
            ..Default::default()
        })
    }
    fn gagal_dulu(ke: &str, kali: u32) -> Arc<Self> {
        let s = Self::default();
        s.sisa_gagal.lock().unwrap().insert(ke.into(), kali);
        Arc::new(s)
    }
    fn selalu_gagal() -> Arc<Self> {
        Arc::new(Self {
            selalu_gagal: true,
            ..Default::default()
        })
    }
    fn daftar(&self) -> Vec<(String, String, String)> {
        self.terkirim.lock().unwrap().clone()
    }
}

impl PengirimEmail for EmailPalsu {
    fn tersedia(&self) -> bool {
        true
    }
    fn kirim_pesan<'a>(&'a self, ke: &'a str, subjek: &'a str, isi: &'a str) -> Hasil<'a> {
        Box::pin(async move {
            if self.jeda_ms > 0 {
                tokio::time::sleep(Duration::from_millis(self.jeda_ms)).await;
            }
            if self.selalu_gagal {
                return Err("server SMTP menolak\nbaris kedua".into());
            }
            {
                let mut sisa = self.sisa_gagal.lock().unwrap();
                if let Some(n) = sisa.get_mut(ke) {
                    if *n > 0 {
                        *n -= 1;
                        return Err("server SMTP tidak terjangkau".into());
                    }
                }
            }
            self.terkirim
                .lock()
                .unwrap()
                .push((ke.into(), subjek.into(), isi.into()));
            Ok(())
        })
    }
}

#[derive(Default)]
struct WaPalsu {
    terkirim: Mutex<Vec<(String, String)>>,
}

impl PengirimWhatsapp for WaPalsu {
    fn kirim<'a>(&'a self, nomor: &'a str, isi: &'a str) -> Hasil<'a> {
        Box::pin(async move {
            self.terkirim
                .lock()
                .unwrap()
                .push((nomor.into(), isi.into()));
            Ok(())
        })
    }
}

struct Dunia {
    pool: PgPool,
    berkas: Uuid,
    mhs: Sesi,
    mhs_id: Uuid,
    staf_id: Uuid,
    kaprodi_id: Uuid,
    kaprodi_lain_id: Uuid,
    pic_id: Uuid,
    pic_lain_id: Uuid,
    mentor_id: Uuid,
    mentor_lain_id: Uuid,
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for kode in ["P1", "P2"] {
        prodi.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, 'Fak 1') RETURNING id",
            )
            .bind(kode)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date - 60, current_date + 300) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(skema)
    .bind(periode)
    .fetch_one(&pool)
    .await
    .unwrap();
    let program: Uuid = sqlx::query_scalar(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 20, 'dibuka') RETURNING id",
    )
    .bind(periode)
    .bind(skema)
    .bind(aturan)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut mitra = Vec::new();
    for nama in ["PT Alfa", "PT Beta"] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
        )
        .bind(nama)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
             VALUES ($1, $2, current_date - 90, current_date + 300, 'berlaku')",
        )
        .bind(id)
        .bind(format!("PKS/{nama}"))
        .execute(&pool)
        .await
        .unwrap();
        mitra.push(id);
    }
    let lowongan: Uuid = sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status)
         VALUES ($1, $2, 'Analis', 'Deskripsi', 'SQL', 5, 'Jakarta', 'dipublikasikan') RETURNING id",
    )
    .bind(mitra[0])
    .bind(program)
    .fetch_one(&pool)
    .await
    .unwrap();

    let (mhs_id, mhs) = pengguna_dengan_sesi(
        &pool,
        "mhs@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ('M1', 'M1', $1, 5, 3.5, 90, true, $2)",
    )
    .bind(prodi[0])
    .bind(mhs_id)
    .execute(&pool)
    .await
    .unwrap();
    let (mentor_id, _) = pengguna_dengan_sesi(
        &pool,
        "mentor@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (mentor_lain_id, _) = pengguna_dengan_sesi(
        &pool,
        "mentor2@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (pic_id, _) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (pic_lain_id, _) = pengguna_dengan_sesi(
        &pool,
        "pic2@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[1]))],
    )
    .await;
    let (staf_id, _) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (kaprodi_id, _) = pengguna_dengan_sesi(
        &pool,
        "kaprodi@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    let (kaprodi_lain_id, _) = pengguna_dengan_sesi(
        &pool,
        "kaprodi2@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[1]), None)],
    )
    .await;

    let berkas: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, $2, $3 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
    )
    .bind(mhs_id)
    .bind(periode)
    .bind(program)
    .fetch_one(&pool)
    .await
    .unwrap();
    for s in [
        "diajukan",
        "terverifikasi",
        "eligible",
        "matching",
        "diterima_mitra",
        "ditempatkan",
        "la_lengkap",
        "berjalan",
    ] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(berkas)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai, tanggal_selesai)
         VALUES ($1, $2, $3, current_date - 35, current_date + 200)",
    )
    .bind(berkas)
    .bind(lowongan)
    .bind(mentor_id)
    .execute(&pool)
    .await
    .unwrap();

    Dunia {
        pool,
        berkas,
        mhs,
        mhs_id,
        staf_id,
        kaprodi_id,
        kaprodi_lain_id,
        pic_id,
        pic_lain_id,
        mentor_id,
        mentor_lain_id,
    }
}

fn pekerja(d: &Dunia, email: Arc<EmailPalsu>, wa: Arc<WaPalsu>) -> Pekerja {
    Pekerja::baru(d.pool.clone(), email, wa, BASIS.into())
}

/// Mengantre satu notifikasi ke satu orang; mengembalikan id-nya.
async fn antre_orang(
    d: &Dunia,
    jenis: &str,
    orang: Uuid,
    pesan: &str,
    tautan: Option<&str>,
) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(jenis)
    .bind(d.berkas)
    .bind(orang)
    .bind(pesan)
    .bind(tautan)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

/// Mengantre satu notifikasi beralamat peran, dengan atau tanpa berkas.
async fn antre_peran(d: &Dunia, jenis: &str, peran: &str, dengan_berkas: bool, pesan: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan)
         VALUES ($1, $2, $3::peran, $4) RETURNING id",
    )
    .bind(jenis)
    .bind(dengan_berkas.then_some(d.berkas))
    .bind(peran)
    .bind(pesan)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn email_penerima(d: &Dunia, notifikasi: i64, kanal: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT u.email FROM pengiriman_notifikasi p JOIN pengguna u ON u.id = p.penerima_id
         WHERE p.notifikasi_id = $1 AND p.kanal = $2::kanal_notifikasi ORDER BY u.email",
    )
    .bind(notifikasi)
    .bind(kanal)
    .fetch_all(&d.pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn dua_pekerja_serentak_mengirim_setiap_pesan_tepat_sekali(pool: PgPool) {
    let d = dunia(pool).await;
    // 30 notifikasi ke Staf (via peran) dan 10 ke orang tertentu: 40 pengiriman, tiap pesan berbeda.
    for i in 0..30 {
        antre_peran(
            &d,
            "kasus_dibuka",
            "staf_biro_immersion",
            false,
            &format!("Pesan staf {i}"),
        )
        .await;
    }
    for i in 0..10 {
        antre_orang(
            &d,
            "kunjungan_dijadwalkan",
            d.mhs_id,
            &format!("Pesan mahasiswa {i}"),
            None,
        )
        .await;
    }
    let email = EmailPalsu::lambat(15);
    let wa = Arc::new(WaPalsu::default());
    let (a, b) = (
        pekerja(&d, email.clone(), wa.clone()),
        pekerja(&d, email.clone(), wa.clone()),
    );
    let (ha, hb) = tokio::join!(
        tokio::spawn(async move { a.putaran().await }),
        tokio::spawn(async move { b.putaran().await })
    );
    let (ha, hb) = (ha.unwrap().unwrap(), hb.unwrap().unwrap());

    let terkirim = email.daftar();
    assert_eq!(terkirim.len(), 40, "tiap pengiriman tepat sekali");
    let mut unik: Vec<(String, String)> = terkirim
        .iter()
        .map(|(ke, _, isi)| (ke.clone(), isi.clone()))
        .collect();
    unik.sort();
    unik.dedup();
    assert_eq!(unik.len(), 40, "tidak ada pesan ganda ke orang yang sama");
    assert_eq!(ha.terkirim + hb.terkirim, 40);
    assert_eq!(
        ha.dipecah + hb.dipecah,
        40,
        "tiap notifikasi dipecah oleh tepat satu pekerja"
    );
    assert!(
        ha.terkirim > 0 && hb.terkirim > 0,
        "kedua pekerja ikut bekerja: {ha:?} {hb:?}"
    );

    let (baris, terkirim_db, percobaan_maks): (i64, i64, i16) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE status = 'terkirim'), max(percobaan) FROM pengiriman_notifikasi",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((baris, terkirim_db, percobaan_maks), (40, 40, 1));

    // Putaran ulang oleh pekerja mana pun tidak mengirim apa pun lagi.
    let lagi = pekerja(&d, email.clone(), wa.clone())
        .putaran()
        .await
        .unwrap();
    assert_eq!(lagi.terkirim + lagi.dipecah, 0);
    assert_eq!(email.daftar().len(), 40);
}

#[sqlx::test(migrations = "./migrations")]
async fn pengiriman_yang_sudah_selesai_tidak_bisa_diubah_atau_dihapus(pool: PgPool) {
    let d = dunia(pool).await;
    antre_orang(&d, "kasus_dibuka", d.mhs_id, "Halo", None).await;
    pekerja(&d, EmailPalsu::lambat(0), Arc::new(WaPalsu::default()))
        .putaran()
        .await
        .unwrap();
    for sql in [
        "UPDATE pengiriman_notifikasi SET galat = 'diubah'",
        "UPDATE pengiriman_notifikasi SET status = 'menunggu', dikirim_pada = NULL",
        "UPDATE pengiriman_notifikasi SET penerima_id = (SELECT id FROM pengguna LIMIT 1 OFFSET 2)",
        "DELETE FROM pengiriman_notifikasi",
        "TRUNCATE pengiriman_notifikasi",
    ] {
        assert!(sqlx::query(sql).execute(&d.pool).await.is_err(), "{sql}");
    }
    // Satu pesan per orang per kanal dijaga constraint, bukan hanya pekerja.
    let r = sqlx::query(
        "INSERT INTO pengiriman_notifikasi (notifikasi_id, penerima_id, kanal)
         SELECT notifikasi_id, penerima_id, kanal FROM pengiriman_notifikasi",
    )
    .execute(&d.pool)
    .await;
    assert!(
        r.is_err(),
        "pengiriman ganda ke orang dan kanal yang sama ditolak basis data"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn gagal_dicoba_lagi_dengan_jeda_dan_akhirnya_terkirim(pool: PgPool) {
    let d = dunia(pool).await;
    let id = antre_orang(&d, "kasus_dibuka", d.mhs_id, "Halo", None).await;
    let email = EmailPalsu::gagal_dulu("mhs@uji.test", 2);
    let p = pekerja(&d, email.clone(), Arc::new(WaPalsu::default()));

    let h = p.putaran().await.unwrap();
    assert_eq!((h.terkirim, h.dicoba_lagi, h.gagal_permanen), (0, 1, 0));
    // Jeda 2 menit: belum jatuh tempo, putaran berikutnya tidak mencoba lagi.
    let (percobaan, jeda, galat): (i16, f64, Option<String>) = sqlx::query_as(
        "SELECT percobaan, extract(epoch FROM coba_lagi_pada - now())::float8, galat FROM pengiriman_notifikasi WHERE notifikasi_id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(percobaan, 1);
    assert!(
        (90.0..=125.0).contains(&jeda),
        "jeda pertama ~2 menit, bukan {jeda} detik"
    );
    assert!(galat.unwrap().contains("tidak terjangkau"));
    assert_eq!(p.putaran().await.unwrap().dicoba_lagi, 0);
    assert!(email.daftar().is_empty());

    // Waktu dimajukan: gagal lagi (jeda 4 menit), lalu berhasil.
    sqlx::query("UPDATE pengiriman_notifikasi SET coba_lagi_pada = now() WHERE notifikasi_id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(p.putaran().await.unwrap().dicoba_lagi, 1);
    let jeda: f64 = sqlx::query_scalar("SELECT extract(epoch FROM coba_lagi_pada - now())::float8 FROM pengiriman_notifikasi WHERE notifikasi_id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert!(
        (200.0..=245.0).contains(&jeda),
        "jeda kedua ~4 menit, bukan {jeda} detik"
    );
    sqlx::query("UPDATE pengiriman_notifikasi SET coba_lagi_pada = now() WHERE notifikasi_id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .unwrap();
    let h = p.putaran().await.unwrap();
    assert_eq!(h.terkirim, 1);
    assert_eq!(
        email.daftar().len(),
        1,
        "terkirim satu kali walau dicoba tiga kali"
    );
    let (status, percobaan, galat): (String, i16, Option<String>) = sqlx::query_as(
        "SELECT status::text, percobaan, galat FROM pengiriman_notifikasi WHERE notifikasi_id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), percobaan, galat), ("terkirim", 3, None));
}

#[sqlx::test(migrations = "./migrations")]
async fn gagal_permanen_setelah_lima_percobaan_dan_tidak_dicoba_lagi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = antre_orang(&d, "kasus_dibuka", d.mhs_id, "Halo", None).await;
    let p = pekerja(&d, EmailPalsu::selalu_gagal(), Arc::new(WaPalsu::default()));
    for _ in 0..MAKS_PERCOBAAN {
        p.putaran().await.unwrap();
        sqlx::query("UPDATE pengiriman_notifikasi SET coba_lagi_pada = now() WHERE notifikasi_id = $1 AND status = 'menunggu'")
            .bind(id)
            .execute(&d.pool)
            .await
            .unwrap();
    }
    let (status, percobaan, galat): (String, i16, String) = sqlx::query_as(
        "SELECT status::text, percobaan, galat FROM pengiriman_notifikasi WHERE notifikasi_id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), percobaan), ("gagal", MAKS_PERCOBAAN));
    assert!(!galat.contains('\n'), "galat satu baris");
    let h = p.putaran().await.unwrap();
    assert_eq!((h.terkirim, h.dicoba_lagi, h.gagal_permanen), (0, 0, 0));
}

#[sqlx::test(migrations = "./migrations")]
async fn penerima_beralamat_peran_disaring_menurut_cakupan_berkas(pool: PgPool) {
    let d = dunia(pool).await;
    let kaprodi = antre_peran(&d, "kasus_dibuka", "kaprodi", true, "Untuk Kaprodi").await;
    let pic = antre_peran(&d, "kasus_dibuka", "pic_mitra", true, "Untuk PIC").await;
    let mentor = antre_peran(&d, "kasus_dibuka", "mentor_mitra", true, "Untuk Mentor").await;
    let staf = antre_peran(
        &d,
        "kasus_dibuka",
        "staf_biro_immersion",
        true,
        "Untuk Staf",
    )
    .await;
    // Peran bercakupan tanpa berkas: tidak jelas cakupannya, jadi tidak ada penerima.
    let tanpa_berkas = antre_peran(&d, "kasus_dibuka", "kaprodi", false, "Tanpa berkas").await;
    pekerja(&d, EmailPalsu::lambat(0), Arc::new(WaPalsu::default()))
        .putaran()
        .await
        .unwrap();

    assert_eq!(
        email_penerima(&d, kaprodi, "email").await,
        ["kaprodi@uji.test"],
        "Kaprodi prodi lain tidak ikut"
    );
    assert_eq!(
        email_penerima(&d, pic, "email").await,
        ["pic@uji.test"],
        "PIC mitra lain tidak ikut"
    );
    assert_eq!(
        email_penerima(&d, mentor, "email").await,
        ["mentor@uji.test"],
        "Mentor lain di mitra yang sama tidak ikut"
    );
    assert_eq!(email_penerima(&d, staf, "email").await, ["staf@uji.test"]);
    assert!(email_penerima(&d, tanpa_berkas, "email").await.is_empty());
    let diproses: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE diproses_pada IS NOT NULL",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        diproses, 5,
        "yang tanpa penerima pun tetap ditandai selesai, tidak diulang selamanya"
    );
    let _ = (
        d.kaprodi_id,
        d.kaprodi_lain_id,
        d.pic_id,
        d.pic_lain_id,
        d.mentor_id,
        d.mentor_lain_id,
        d.staf_id,
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn whatsapp_hanya_untuk_yang_punya_nomor_dan_peringatan_dini_hanya_di_aplikasi(pool: PgPool) {
    let d = dunia(pool).await;
    let email = EmailPalsu::lambat(0);
    let wa = Arc::new(WaPalsu::default());
    let p = pekerja(&d, email.clone(), wa.clone());

    // Tanpa nomor: pengingat logbook (WhatsApp saja) tidak menghasilkan pengiriman apa pun.
    let a = antre_orang(
        &d,
        "pengingat_logbook",
        d.mhs_id,
        "Isi logbook minggu ini.",
        None,
    )
    .await;
    // Peringatan dini: hanya di aplikasi, tidak keluar lewat kanal apa pun.
    let b = antre_orang(&d, "peringatan_dini", d.mhs_id, "Peringatan.", None).await;
    p.putaran().await.unwrap();
    for n in [a, b] {
        let jumlah: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pengiriman_notifikasi WHERE notifikasi_id = $1",
        )
        .bind(n)
        .fetch_one(&d.pool)
        .await
        .unwrap();
        assert_eq!(jumlah, 0);
    }
    assert!(wa.terkirim.lock().unwrap().is_empty() && email.daftar().is_empty());

    // Setelah mahasiswa mengisi nomor dengan persetujuan, pengingat berikutnya sampai lewat WhatsApp.
    let r = panggil(
        &d.pool,
        "PUT",
        "/api/saya/whatsapp",
        &d.mhs,
        Some(json!({ "nomor": "+6281234567890", "setuju": true })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let c = antre_orang(
        &d,
        "pengingat_logbook",
        d.mhs_id,
        "Isi logbook minggu ini.",
        None,
    )
    .await;
    // 'dikembalikan' lewat email dan WhatsApp sekaligus.
    let e = antre_orang(&d, "dikembalikan", d.mhs_id, "Berkas dikembalikan.", None).await;
    p.putaran().await.unwrap();
    assert_eq!(email_penerima(&d, c, "whatsapp").await, ["mhs@uji.test"]);
    assert!(
        email_penerima(&d, c, "email").await.is_empty(),
        "pengingat logbook bukan lewat email"
    );
    assert_eq!(email_penerima(&d, e, "email").await, ["mhs@uji.test"]);
    assert_eq!(email_penerima(&d, e, "whatsapp").await, ["mhs@uji.test"]);
    let wa_terkirim = wa.terkirim.lock().unwrap().clone();
    assert_eq!(wa_terkirim.len(), 2);
    assert!(wa_terkirim
        .iter()
        .all(|(nomor, isi)| nomor == "+6281234567890" && isi.contains(BASIS)));
}

#[sqlx::test(migrations = "./migrations")]
async fn pesan_memuat_tautan_aplikasi_dan_tidak_memuat_rahasia_atau_aksi(pool: PgPool) {
    let d = dunia(pool).await;
    antre_orang(
        &d,
        "kasus_ditugaskan",
        d.mhs_id,
        "Anda ditetapkan sebagai penanggung jawab.",
        Some("/modul/monitoring/kasus/abc"),
    )
    .await;
    antre_orang(
        &d,
        "kunjungan_dijadwalkan",
        d.mhs_id,
        "Kunjungan dijadwalkan.",
        None,
    )
    .await;
    let email = EmailPalsu::lambat(0);
    pekerja(&d, email.clone(), Arc::new(WaPalsu::default()))
        .putaran()
        .await
        .unwrap();
    let kirim = email.daftar();
    assert_eq!(kirim.len(), 2);
    let kasus = kirim.iter().find(|(_, s, _)| s.contains("Kasus")).unwrap();
    assert!(
        kasus
            .2
            .contains(&format!("{BASIS}/modul/monitoring/kasus/abc")),
        "{}",
        kasus.2
    );
    let kunjungan = kirim
        .iter()
        .find(|(_, s, _)| s.contains("Kunjungan"))
        .unwrap();
    assert!(
        kunjungan.2.contains(&format!("{BASIS}/")),
        "tanpa tautan khusus: beranda dan Inbox"
    );
    for (_, _, isi) in &kirim {
        let kecil = isi.to_lowercase();
        assert!(
            !kecil.contains("token") && !kecil.contains("kode otp") && !kecil.contains("setujui"),
            "{isi}"
        );
        assert!(isi.contains("hanya pemberitahuan"));
        assert!(isi.contains("Yth. mhs@uji.test"));
    }
    // Tautan di basis data hanya jalur di dalam aplikasi: URL luar dan protokol-relatif ditolak.
    for salah in [
        "https://jahat.test/x",
        "//jahat.test",
        "javascript:alert(1)",
        "modul/tanpa-garis",
    ] {
        let r = sqlx::query("INSERT INTO antrean_notifikasi (jenis, pesan, penerima_pengguna_id, tautan) VALUES ('x', 'y', $1, $2)")
            .bind(d.mhs_id)
            .bind(salah)
            .execute(&d.pool)
            .await;
        assert!(r.is_err(), "{salah}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn penerima_yang_dinonaktifkan_sebelum_dikirim_gagal_tanpa_dicoba_lagi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = antre_orang(&d, "kasus_dibuka", d.mhs_id, "Halo", None).await;
    let email = EmailPalsu::lambat(0);
    let p = pekerja(&d, email.clone(), Arc::new(WaPalsu::default()));
    p.pecah_penerima().await.unwrap();
    sqlx::query("UPDATE pengguna SET aktif = false WHERE id = $1")
        .bind(d.mhs_id)
        .execute(&d.pool)
        .await
        .unwrap();
    let h = p.kirim_tertunda().await.unwrap();
    assert_eq!((h.terkirim, h.gagal_permanen), (0, 1));
    assert!(email.daftar().is_empty());
    let status: String = sqlx::query_scalar(
        "SELECT status::text FROM pengiriman_notifikasi WHERE notifikasi_id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(status, "gagal");
}

#[sqlx::test(migrations = "./migrations")]
async fn kunci_dedup_mencegah_notifikasi_yang_sama_diantre_dua_kali(pool: PgPool) {
    let d = dunia(pool).await;
    let sisip = || {
        sqlx::query(
            "INSERT INTO antrean_notifikasi (jenis, pesan, penerima_pengguna_id, kunci_dedup)
             VALUES ('pengingat_logbook', 'x', $1, 'logbook:abc:2026-11-09') ON CONFLICT (kunci_dedup) DO NOTHING",
        )
        .bind(d.mhs_id)
        .execute(&d.pool)
    };
    assert_eq!(sisip().await.unwrap().rows_affected(), 1);
    assert_eq!(sisip().await.unwrap().rows_affected(), 0);
    let r = sqlx::query("INSERT INTO antrean_notifikasi (jenis, pesan, penerima_pengguna_id, kunci_dedup) VALUES ('x', 'y', $1, 'logbook:abc:2026-11-09')")
        .bind(d.mhs_id)
        .execute(&d.pool)
        .await;
    assert!(r.is_err(), "kunci yang sama ditolak basis data");
}

#[sqlx::test(migrations = "./migrations")]
async fn nomor_whatsapp_milik_sendiri_dengan_persetujuan_dan_tanpa_nomor_di_audit(pool: PgPool) {
    let d = dunia(pool).await;
    let ubah = |isi| panggil(&d.pool, "PUT", "/api/saya/whatsapp", &d.mhs, Some(isi));
    // Tanpa persetujuan, nomor salah format, atau berisi spasi: 422.
    for isi in [
        json!({ "nomor": "+6281234567890" }),
        json!({ "nomor": "+6281234567890", "setuju": false }),
        json!({ "nomor": "081234567890", "setuju": true }),
        json!({ "nomor": "+62 812 3456 7890", "setuju": true }),
    ] {
        let r = ubah(isi).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    let r = ubah(json!({ "nomor": "+6281234567890", "setuju": true })).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["nomor_tersamar"], "+62*******7890");
    let r = panggil(&d.pool, "GET", "/api/saya/whatsapp", &d.mhs, None).await;
    assert_eq!(r.json()["nomor_tersamar"], "+62*******7890");
    // Persetujuan tercatat bersama nomor; nomor tidak pernah masuk audit.
    let tersimpan: (String, bool) = sqlx::query_as(
        "SELECT nomor_whatsapp, persetujuan_whatsapp_pada IS NOT NULL FROM pengguna WHERE id = $1",
    )
    .bind(d.mhs_id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(tersimpan, ("+6281234567890".to_string(), true));
    let audit: Vec<String> =
        sqlx::query_scalar("SELECT nilai_baru::text FROM jejak_audit WHERE aksi = 'isi_whatsapp'")
            .fetch_all(&d.pool)
            .await
            .unwrap();
    assert_eq!(audit.len(), 1);
    assert!(!audit[0].contains("6281234567890"));
    // Menghapus nomor juga menghapus persetujuannya.
    let r = ubah(json!({ "nomor": null })).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["nomor_tersamar"], serde_json::Value::Null);
    let sisa: (Option<String>, bool) = sqlx::query_as(
        "SELECT nomor_whatsapp, persetujuan_whatsapp_pada IS NULL FROM pengguna WHERE id = $1",
    )
    .bind(d.mhs_id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(sisa, (None, true));
    // Basis data menolak nomor tanpa persetujuan dan format rusak; tanpa sesi: 401.
    assert!(
        sqlx::query("UPDATE pengguna SET nomor_whatsapp = '+6281234567890' WHERE id = $1")
            .bind(d.mhs_id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("UPDATE pengguna SET nomor_whatsapp = '0812', persetujuan_whatsapp_pada = now() WHERE id = $1").bind(d.mhs_id).execute(&d.pool).await.is_err());
    let r = common::kirim(
        &immersion_backend::app::bangun_router(common::status(&d.pool, &[])),
        common::http::minta("GET", "/api/saya/whatsapp", None, None),
    )
    .await;
    assert_eq!(r.status, 401);
}
