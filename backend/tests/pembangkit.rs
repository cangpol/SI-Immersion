//! Tes pembangkit pengingat dan eskalasi (M7, irisan E): pengingat logbook Senin 12.00 WIB, eskalasi tugas pemeriksa hari ke-10
//! dan ke-14, peringatan dini dengan tenggat 2 hari kerja, dan kasus tanpa respons. Semuanya idempoten. Butuh PostgreSQL.

mod common;

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use common::pengguna_dengan_sesi;
use immersion_backend::{
    auth::email::PengirimEmail, integrations::whatsapp::PengirimWhatsapp, jobs::notifikasi::Pekerja,
};
use sqlx::{types::Uuid, PgPool};

const BASIS: &str = "https://portal.uji.test";

type Hasil<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Email palsu: mencatat pesan yang dikirim pekerja.
#[derive(Default)]
struct EmailPalsu {
    terkirim: Mutex<Vec<(String, String, String)>>,
}

impl EmailPalsu {
    fn lambat(_jeda_ms: u64) -> Arc<Self> {
        Arc::new(Self::default())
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
            self.terkirim
                .lock()
                .unwrap()
                .push((ke.into(), subjek.into(), isi.into()));
            Ok(())
        })
    }
}

#[derive(Default)]
struct WaPalsu;

impl PengirimWhatsapp for WaPalsu {
    fn kirim<'a>(&'a self, _nomor: &'a str, _isi: &'a str) -> Hasil<'a> {
        Box::pin(async { Ok(()) })
    }
}

struct Dunia {
    pool: PgPool,
    berkas: Uuid,
    mhs_id: Uuid,
    kaprodi_id: Uuid,
    mentor_id: Uuid,
    dosen_id: Uuid,
    kepala_id: Uuid,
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

    let (mhs_id, _) = pengguna_dengan_sesi(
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
    let (_mentor_lain, _) = pengguna_dengan_sesi(
        &pool,
        "mentor2@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (_pic, _) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (_pic_lain, _) = pengguna_dengan_sesi(
        &pool,
        "pic2@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[1]))],
    )
    .await;
    let (_staf, _) = pengguna_dengan_sesi(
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
    let (_kaprodi_lain, _) = pengguna_dengan_sesi(
        &pool,
        "kaprodi2@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[1]), None)],
    )
    .await;
    let (dosen_pengguna, _) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
    )
    .await;
    let dosen_row: Uuid = sqlx::query_scalar("INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('D1', 'Dosen Uji', $1, $2) RETURNING id")
        .bind(prodi[0])
        .bind(dosen_pengguna)
        .fetch_one(&pool)
        .await
        .unwrap();
    let (kepala_id, _) = pengguna_dengan_sesi(
        &pool,
        "kepala@uji.test",
        "kampus",
        &[("kepala_biro_immersion", None, None)],
    )
    .await;

    let berkas: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, dosen_pembimbing_id)
         SELECT m.id, $2, $3, $4 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
    )
    .bind(mhs_id)
    .bind(periode)
    .bind(program)
    .bind(dosen_row)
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
        mhs_id,
        kaprodi_id,
        mentor_id,
        dosen_id: dosen_pengguna,
        kepala_id,
    }
}

fn pekerja(d: &Dunia, email: Arc<EmailPalsu>, wa: Arc<WaPalsu>) -> Pekerja {
    Pekerja::baru(d.pool.clone(), email, wa, BASIS.into())
}

use chrono::{DateTime, Duration as Selang, Utc};
use immersion_backend::jobs::pengingat::{jalankan_semua, HasilPembangkit};

/// Senin pukul 12.00 WIB minggu ini, dihitung dari jam server (basis data), sebagai instan UTC. Tes tidak bergantung
/// pada tanggal sebenarnya: penempatan uji dimulai 35 hari lalu, jadi minggu lalu selalu masuk masa penempatan.
async fn senin_siang(d: &Dunia) -> DateTime<Utc> {
    sqlx::query_scalar(
        "SELECT (date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta') + interval '12 hours') AT TIME ZONE 'Asia/Jakarta'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn sekarang(d: &Dunia) -> DateTime<Utc> {
    sqlx::query_scalar("SELECT now()")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn jumlah(d: &Dunia, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&d.pool).await.unwrap()
}

async fn notif(d: &Dunia, jenis: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM antrean_notifikasi WHERE jenis = $1")
        .bind(jenis)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

/// Logbook minggu `minggu` (hari Senin) milik berkas uji, diajukan, dengan status_sejak `hari_lalu` hari yang lalu.
async fn logbook_menunggu(d: &Dunia, minggu: &str, hari_lalu: i32, giliran_dosen: bool) -> Uuid {
    let pen: Uuid =
        sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'")
            .bind(d.berkas)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai) VALUES ($1, $2, $3::date) RETURNING id",
    )
    .bind(d.berkas)
    .bind(pen)
    .bind(minggu)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    sqlx::query("UPDATE logbook SET status = 'diajukan', diajukan_pada = now(), pertama_diajukan_pada = now() WHERE id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .unwrap();
    if giliran_dosen {
        sqlx::query(
            "UPDATE logbook SET status = 'dikonfirmasi_mentor', dikonfirmasi_pada = now(), dikonfirmasi_oleh = $2 WHERE id = $1",
        )
        .bind(id)
        .bind(d.mentor_id)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    umurkan_logbook(d, id, hari_lalu).await;
    id
}

async fn umurkan_logbook(d: &Dunia, id: Uuid, hari_lalu: i32) {
    sqlx::query(
        "UPDATE logbook SET status_sejak = now() - ($2::int || ' days')::interval WHERE id = $1",
    )
    .bind(id)
    .bind(hari_lalu)
    .execute(&d.pool)
    .await
    .unwrap();
}

/// Mengubah `sejak` catatan peringatan. Kolom itu dilindungi trigger (tidak boleh diubah aplikasi), jadi tes memundurkan
/// waktunya sebagai pemilik skema dengan menonaktifkan trigger sebentar.
async fn ubah_sejak(d: &Dunia, ekspresi: &str) {
    sqlx::query("ALTER TABLE peringatan_tercatat DISABLE TRIGGER peringatan_tercatat_jaga")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query(&format!(
        "UPDATE peringatan_tercatat SET sejak = {ekspresi}"
    ))
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query("ALTER TABLE peringatan_tercatat ENABLE TRIGGER peringatan_tercatat_jaga")
        .execute(&d.pool)
        .await
        .unwrap();
}

async fn minggu_lalu(d: &Dunia, selisih_minggu: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char(date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date - ($1::int * 7), 'YYYY-MM-DD')",
    )
    .bind(selisih_minggu)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

// ---------------------------------------------------------------------------------------------------------------
// 1. Pengingat logbook Senin 12.00 WIB

#[sqlx::test(migrations = "./migrations")]
async fn pengingat_logbook_hanya_senin_siang_sekali_per_minggu(pool: PgPool) {
    let d = dunia(pool).await;
    let siang = senin_siang(&d).await;
    // 11.59: belum waktunya.
    let h = jalankan_semua(&d.pool, siang - Selang::minutes(1))
        .await
        .unwrap();
    assert_eq!(h.pengingat_logbook, 0);
    assert_eq!(notif(&d, "pengingat_logbook").await, 0);
    // 12.00: tepat satu pengingat untuk mahasiswa, tanpa kanal selain yang ditetapkan (WhatsApp, lewat pekerja).
    let h = jalankan_semua(&d.pool, siang).await.unwrap();
    assert_eq!(h.pengingat_logbook, 1);
    let (penerima, berkas, kunci): (Uuid, Uuid, String) = sqlx::query_as(
        "SELECT penerima_pengguna_id, berkas_id, kunci_dedup FROM antrean_notifikasi WHERE jenis = 'pengingat_logbook'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((penerima, berkas), (d.mhs_id, d.berkas));
    assert!(kunci.contains(&d.berkas.to_string()));
    // Dijalankan lagi (juga lebih sore, juga instance lain): tidak ganda.
    assert_eq!(
        jalankan_semua(&d.pool, siang)
            .await
            .unwrap()
            .pengingat_logbook,
        0
    );
    assert_eq!(
        jalankan_semua(&d.pool, siang + Selang::hours(8))
            .await
            .unwrap()
            .pengingat_logbook,
        0
    );
    assert_eq!(notif(&d, "pengingat_logbook").await, 1);
    // Selasa sampai Minggu tidak mengejar.
    for hari in 1..=6 {
        let h = jalankan_semua(&d.pool, siang + Selang::days(hari))
            .await
            .unwrap();
        assert_eq!(h.pengingat_logbook, 0, "hari ke-{hari}");
    }
    // Senin berikutnya: minggu lalu yang baru, satu pengingat lagi.
    assert_eq!(
        jalankan_semua(&d.pool, siang + Selang::days(7))
            .await
            .unwrap()
            .pengingat_logbook,
        1
    );
    assert_eq!(notif(&d, "pengingat_logbook").await, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn pengingat_logbook_dilewati_bila_sudah_diajukan_dan_dikirim_bila_masih_draf(pool: PgPool) {
    let d = dunia(pool).await;
    let siang = senin_siang(&d).await;
    let senin_lalu = minggu_lalu(&d, 1).await;
    let pen: Uuid = sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    // Masih draf: belum diajukan, jadi tetap diingatkan.
    sqlx::query(
        "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai) VALUES ($1, $2, $3::date)",
    )
    .bind(d.berkas)
    .bind(pen)
    .bind(&senin_lalu)
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        jalankan_semua(&d.pool, siang)
            .await
            .unwrap()
            .pengingat_logbook,
        1
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn pengingat_logbook_tidak_untuk_logbook_yang_sudah_diajukan(pool: PgPool) {
    let d = dunia(pool).await;
    let siang = senin_siang(&d).await;
    logbook_menunggu(&d, &minggu_lalu(&d, 1).await, 0, false).await;
    assert_eq!(
        jalankan_semua(&d.pool, siang)
            .await
            .unwrap()
            .pengingat_logbook,
        0
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn pengingat_logbook_tidak_untuk_berkas_yang_sudah_selesai(pool: PgPool) {
    let d = dunia(pool).await;
    let siang = senin_siang(&d).await;
    sqlx::query("UPDATE berkas_immersion SET status = 'selesai' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        jalankan_semua(&d.pool, siang)
            .await
            .unwrap()
            .pengingat_logbook,
        0
    );
}

// ---------------------------------------------------------------------------------------------------------------
// 2. Eskalasi tugas pemeriksa

#[sqlx::test(migrations = "./migrations")]
async fn eskalasi_hari_ke_sepuluh_ke_pic_mitra_untuk_giliran_mentor_tepat_sekali(pool: PgPool) {
    let d = dunia(pool).await;
    let lb = logbook_menunggu(&d, &minggu_lalu(&d, 2).await, 9, false).await;
    // Hari ke-9: belum.
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        (h.eskalasi_pic, h.eskalasi_kaprodi, h.kasus_otomatis),
        (0, 0, 0)
    );
    // Hari ke-11: satu notifikasi ke PIC Mitra (peran, dengan berkas agar cakupan disaring pekerja).
    umurkan_logbook(&d, lb, 11).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        (h.eskalasi_pic, h.eskalasi_kaprodi, h.kasus_otomatis),
        (1, 0, 0)
    );
    let (peran, berkas): (String, Uuid) = sqlx::query_as(
        "SELECT penerima_peran::text, berkas_id FROM antrean_notifikasi WHERE jenis = 'eskalasi_tenggat'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((peran.as_str(), berkas), ("pic_mitra", d.berkas));
    // Diulang: tidak ganda, dan belum ada kasus.
    jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(notif(&d, "eskalasi_tenggat").await, 1);
    assert_eq!(jumlah(&d, "SELECT count(*) FROM kasus").await, 0);

    // Pekerja mengirimnya hanya ke PIC mitra penempatan itu, bukan PIC mitra lain.
    let email = EmailPalsu::lambat(0);
    pekerja(&d, email.clone(), Arc::new(WaPalsu))
        .putaran()
        .await
        .unwrap();
    let ke: Vec<String> = email
        .daftar()
        .into_iter()
        .map(|(ke, _, _)| ke)
        .filter(|k| k.starts_with("pic"))
        .collect();
    assert_eq!(ke, ["pic@uji.test"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn eskalasi_giliran_dosen_ke_kaprodi_dan_kasus_akademik_pada_hari_ke_empat_belas(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let lb = logbook_menunggu(&d, &minggu_lalu(&d, 3).await, 11, true).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        (h.eskalasi_pic, h.eskalasi_kaprodi, h.kasus_otomatis),
        (0, 1, 0)
    );
    let peran: String = sqlx::query_scalar(
        "SELECT penerima_peran::text FROM antrean_notifikasi WHERE jenis = 'eskalasi_tenggat'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(peran, "kaprodi");

    // Hari ke-14: kasus otomatis jenis akademik; sistem pembukanya, tanpa penanggung jawab.
    umurkan_logbook(&d, lb, 15).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(h.kasus_otomatis, 1);
    let (jenis, status, pj, pembuka, kunci): (String, String, Option<Uuid>, Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT jenis::text, status::text, penanggung_jawab_id, dibuka_oleh, kunci_otomatis FROM kasus",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        (jenis.as_str(), status.as_str(), pj, pembuka),
        ("akademik", "dibuka", None, None)
    );
    assert!(kunci.unwrap().starts_with("kasus:logbook:"));
    // Riwayat dan audit memakai pelaku sistem; Staf diberi tahu untuk triase.
    let (pelaku, aksi): (Option<Uuid>, String) =
        sqlx::query_as("SELECT pelaku_id, aksi FROM riwayat_status WHERE entitas = 'kasus'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!((pelaku, aksi.as_str()), (None, "buka"));
    assert_eq!(jumlah(&d, "SELECT count(*) FROM jejak_audit WHERE aksi = 'buka_kasus_otomatis' AND pelaku_id IS NULL").await, 1);
    assert_eq!(notif(&d, "kasus_dibuka").await, 1);
    let tautan: String =
        sqlx::query_scalar("SELECT tautan FROM antrean_notifikasi WHERE jenis = 'kasus_dibuka'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let kasus_id: Uuid = sqlx::query_scalar("SELECT id FROM kasus")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(tautan, format!("/modul/monitoring/kasus/{kasus_id}"));
    // Diulang dan dijalankan serentak: tetap satu kasus.
    for _ in 0..2 {
        jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    }
    assert_eq!(jumlah(&d, "SELECT count(*) FROM kasus").await, 1);
    // Kasus yang dibuka sistem lalu ditangani lewat alur biasa (triase Staf, penanggung jawab Kaprodi).
    let kasus: Uuid = sqlx::query_scalar("SELECT id FROM kasus")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE kasus SET status = 'ditriase', penanggung_jawab_id = $2, status_sejak = now() WHERE id = $1")
        .bind(kasus)
        .bind(d.kaprodi_id)
        .execute(&d.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn kasus_otomatis_tidak_dibuat_ganda_bila_kasus_sejenis_sudah_berjalan(pool: PgPool) {
    let d = dunia(pool).await;
    // Kasus mitra sudah berjalan untuk berkas ini (dibuka manual).
    sqlx::query("INSERT INTO kasus (berkas_id, jenis, judul, uraian) VALUES ($1, 'mitra', 'Manual', 'Dibuka manual')")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    logbook_menunggu(&d, &minggu_lalu(&d, 3).await, 15, false).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(h.kasus_otomatis, 0, "kasus sejenis sudah ada");
    assert_eq!(jumlah(&d, "SELECT count(*) FROM kasus").await, 1);
    assert_eq!(h.eskalasi_pic, 1, "pemberitahuan ke PIC tetap dikirim");
}

#[sqlx::test(migrations = "./migrations")]
async fn absen_dan_izin_tidak_pernah_dieskalasi_lewat_jalur_tenggat_pemeriksa(pool: PgPool) {
    let d = dunia(pool).await;
    let pen: Uuid = sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, waktu, kunci_foto, latitude, longitude, akurasi_m,
                               jarak_m, hasil, konfirmasi)
         VALUES ($1, $2, current_date - 20, 'masuk', now() - interval '20 days', 'presensi/acak', -6.1, 106.8, 12, 900,
                 'di_luar_titik', 'menunggu')",
    )
    .bind(d.berkas)
    .bind(pen)
    .execute(&d.pool)
    .await
    .unwrap();
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        (h.eskalasi_pic, h.eskalasi_kaprodi, h.kasus_otomatis),
        (0, 0, 0)
    );
    assert_eq!(notif(&d, "eskalasi_tenggat").await, 0);
}

// ---------------------------------------------------------------------------------------------------------------
// 3. Peringatan dini

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_dicatat_diberitahukan_sekali_dan_hanya_di_aplikasi(pool: PgPool) {
    let d = dunia(pool).await;
    // Penempatan 35 hari lalu tanpa logbook: peringatan logbook telat (satu-satunya yang berlaku di dunia uji).
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        (
            h.peringatan_baru,
            h.peringatan_ditutup,
            h.peringatan_dieskalasi
        ),
        (1, 0, 0)
    );
    assert_eq!(
        jumlah(
            &d,
            "SELECT count(*) FROM peringatan_tercatat WHERE selesai_pada IS NULL"
        )
        .await,
        1
    );
    // Staf (peran) dan Dosen berkas (orang), masing-masing satu.
    assert_eq!(notif(&d, "peringatan_dini").await, 2);
    let dosen: i64 = jumlah(
        &d,
        &format!("SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'peringatan_dini' AND penerima_pengguna_id = '{}'", d.dosen_id),
    )
    .await;
    assert_eq!(dosen, 1);
    // Diulang: tidak diberitahukan lagi.
    for _ in 0..3 {
        let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
        assert_eq!((h.peringatan_baru, h.peringatan_dieskalasi), (0, 0));
    }
    assert_eq!(notif(&d, "peringatan_dini").await, 2);
    // Hanya di aplikasi: pekerja tidak mengirimnya lewat email atau WhatsApp.
    let email = EmailPalsu::lambat(0);
    pekerja(&d, email.clone(), Arc::new(WaPalsu))
        .putaran()
        .await
        .unwrap();
    assert!(email.daftar().is_empty(), "{:?}", email.daftar());
    assert_eq!(
        jumlah(&d, "SELECT count(*) FROM pengiriman_notifikasi").await,
        0
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_dieskalasi_ke_kepala_biro_sekali_setelah_dua_hari_kerja(pool: PgPool) {
    let d = dunia(pool).await;
    jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    // Baru terdeteksi: belum dieskalasi.
    assert_eq!(notif(&d, "peringatan_dini_eskalasi").await, 0);
    // Seminggu kemudian masih berlaku: satu eskalasi ke Kepala Biro, dan hanya satu.
    ubah_sejak(&d, "now() - interval '7 days'").await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(h.peringatan_dieskalasi, 1);
    let peran: String = sqlx::query_scalar("SELECT penerima_peran::text FROM antrean_notifikasi WHERE jenis = 'peringatan_dini_eskalasi'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(peran, "kepala_biro_immersion");
    for _ in 0..3 {
        assert_eq!(
            jalankan_semua(&d.pool, sekarang(&d).await)
                .await
                .unwrap()
                .peringatan_dieskalasi,
            0
        );
    }
    assert_eq!(notif(&d, "peringatan_dini_eskalasi").await, 1);
    // Penanda eskalasi hanya sekali (dijaga basis data).
    assert!(sqlx::query(
        "UPDATE peringatan_tercatat SET dieskalasi_pada = now() + interval '1 minute'"
    )
    .execute(&d.pool)
    .await
    .is_err());
    let kepala: i64 = jumlah(
        &d,
        "SELECT count(*) FROM antrean_notifikasi WHERE penerima_peran = 'kepala_biro_immersion'",
    )
    .await;
    assert_eq!(kepala, 1);
    let _ = d.kepala_id;
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_yang_baru_satu_hari_kerja_belum_dieskalasi(pool: PgPool) {
    let d = dunia(pool).await;
    jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    // Dimundurkan ke hari kerja terakhir sebelum hari ini: tepat satu hari kerja yang lewat.
    ubah_sejak(
        &d,
        "(
            SELECT d::timestamp AT TIME ZONE 'Asia/Jakarta' + interval '10 hours'
            FROM generate_series((now() AT TIME ZONE 'Asia/Jakarta')::date - 1, (now() AT TIME ZONE 'Asia/Jakarta')::date - 5, interval '-1 day') d
            WHERE extract(isodow FROM d) <= 5 LIMIT 1)",
    )
    .await;
    let hasil = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    // Satu hari kerja terakhir: tidak (kecuali hari ini jatuh dua hari kerja sesudahnya, mis. Selasa setelah Jumat).
    let (sejak, hari_ini): (chrono::NaiveDate, chrono::NaiveDate) = sqlx::query_as(
        "SELECT (sejak AT TIME ZONE 'Asia/Jakarta')::date, (now() AT TIME ZONE 'Asia/Jakarta')::date FROM peringatan_tercatat",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let diharapkan = u64::from(
        immersion_backend::modules::presensi::jadwal::hari_kerja_sesudah(sejak, hari_ini) >= 2,
    );
    assert_eq!(hasil.peringatan_dieskalasi, diharapkan);
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_yang_membaik_ditutup_dan_yang_kembali_menjadi_catatan_baru(pool: PgPool) {
    let d = dunia(pool).await;
    jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    // Ambang logbook dinaikkan sehingga peringatan tidak berlaku lagi: ditutup, tidak dihapus.
    let periode: Uuid = sqlx::query_scalar("SELECT periode_id FROM berkas_immersion WHERE id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ambang_peringatan (periode_id, logbook_telat_maks, nilai_formatif_min, kehadiran_min_persen, diubah_oleh) VALUES ($1, 10, 60, 75, $2)")
        .bind(periode)
        .bind(d.kepala_id)
        .execute(&d.pool)
        .await
        .unwrap();
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!((h.peringatan_baru, h.peringatan_ditutup), (0, 1));
    assert_eq!(
        jumlah(
            &d,
            "SELECT count(*) FROM peringatan_tercatat WHERE selesai_pada IS NOT NULL"
        )
        .await,
        1
    );
    // Yang sudah ditutup tidak bisa diubah atau dihapus.
    assert!(
        sqlx::query("UPDATE peringatan_tercatat SET dieskalasi_pada = now()")
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("DELETE FROM peringatan_tercatat")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(sqlx::query("TRUNCATE peringatan_tercatat")
        .execute(&d.pool)
        .await
        .is_err());
    // Ambang diturunkan lagi sehingga peringatan kembali: catatan BARU dan pemberitahuan baru (sejak yang baru).
    sqlx::query("UPDATE ambang_peringatan SET logbook_telat_maks = 2")
        .execute(&d.pool)
        .await
        .unwrap();
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(h.peringatan_baru, 1);
    assert_eq!(
        jumlah(&d, "SELECT count(*) FROM peringatan_tercatat").await,
        2
    );
    assert_eq!(
        jumlah(
            &d,
            "SELECT count(*) FROM peringatan_tercatat WHERE selesai_pada IS NULL"
        )
        .await,
        1
    );
    assert_eq!(notif(&d, "peringatan_dini").await, 4);
}

// ---------------------------------------------------------------------------------------------------------------
// 4. Kasus tanpa respons

async fn kasus_umur(d: &Dunia, jenis: &str, status: &str, hari_lalu: i32) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO kasus (berkas_id, jenis, judul, uraian) VALUES ($1, $2::jenis_kasus, 'Kasus uji', 'Uraian') RETURNING id",
    )
    .bind(d.berkas)
    .bind(jenis)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    for s in ["ditriase", "ditangani", "ditutup"] {
        if status == "dibuka" {
            break;
        }
        let langkah = match s {
            "ditriase" => {
                "UPDATE kasus SET status = 'ditriase', penanggung_jawab_id = $2 WHERE id = $1"
            }
            "ditangani" => "UPDATE kasus SET status = 'ditangani' WHERE id = $1",
            _ => "UPDATE kasus SET status = 'ditutup', tindakan = 'Selesai' WHERE id = $1",
        };
        sqlx::query(langkah)
            .bind(id)
            .bind(d.kaprodi_id)
            .execute(&d.pool)
            .await
            .unwrap();
        if s == status {
            break;
        }
    }
    sqlx::query(
        "UPDATE kasus SET status_sejak = now() - ($2::int || ' days')::interval WHERE id = $1",
    )
    .bind(id)
    .bind(hari_lalu)
    .execute(&d.pool)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrations = "./migrations")]
async fn kasus_tanpa_respons_naik_ke_tingkat_dua_sekali_tanpa_mengganti_penanggung_jawab(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    // 7 hari kalender selalu mencakup sedikitnya 2 hari kerja; baru 1 jam tidak.
    let lama = kasus_umur(&d, "akademik", "ditriase", 7).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(h.kasus_dieskalasi, 1);
    let (tingkat, status, pj): (i16, String, Option<Uuid>) = sqlx::query_as(
        "SELECT tingkat, status::text, penanggung_jawab_id FROM kasus WHERE id = $1",
    )
    .bind(lama)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        (tingkat, status.as_str(), pj),
        (2, "ditriase", Some(d.kaprodi_id)),
        "kasus tetap satu, penanggung jawab tetap"
    );
    let (pelaku, aksi, dari, ke): (Option<Uuid>, String, Option<String>, String) = sqlx::query_as(
        "SELECT pelaku_id, aksi, dari_status, ke_status FROM riwayat_status WHERE entitas = 'kasus' AND aksi = 'eskalasi'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        (pelaku, aksi.as_str(), dari.as_deref(), ke.as_str()),
        (None, "eskalasi", Some("ditriase"), "ditriase")
    );
    assert_eq!(
        jumlah(
            &d,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'eskalasi_kasus' AND pelaku_id IS NULL"
        )
        .await,
        1
    );
    assert_eq!(notif(&d, "kasus_eskalasi").await, 1);
    // Sekali saja, juga bila diulang atau dijalankan serentak.
    for _ in 0..3 {
        assert_eq!(
            jalankan_semua(&d.pool, sekarang(&d).await)
                .await
                .unwrap()
                .kasus_dieskalasi,
            0
        );
    }
    assert_eq!(notif(&d, "kasus_eskalasi").await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_kasus_dibuka_atau_ditriase_yang_cukup_lama_dieskalasi(pool: PgPool) {
    let d = dunia(pool).await;
    // Terlalu baru (1 jam), sudah ditangani, dan sudah ditutup: tidak dieskalasi.
    let baru = kasus_umur(&d, "akademik", "dibuka", 0).await;
    sqlx::query("UPDATE kasus SET status_sejak = now() - interval '1 hour' WHERE id = $1")
        .bind(baru)
        .execute(&d.pool)
        .await
        .unwrap();
    let ditangani = kasus_umur(&d, "nonakademik", "ditangani", 20).await;
    kasus_umur(&d, "mitra", "ditutup", 20).await;
    let h = jalankan_semua(&d.pool, sekarang(&d).await).await.unwrap();
    assert_eq!(
        h.kasus_dieskalasi, 0,
        "ditangani dan yang baru tidak dieskalasi"
    );
    let tingkat: i64 = jumlah(
        &d,
        &format!("SELECT tingkat::bigint FROM kasus WHERE id = '{ditangani}'"),
    )
    .await;
    assert_eq!(tingkat, 1);
    assert_eq!(
        jumlah(&d, "SELECT count(*) FROM kasus WHERE tingkat = 2").await,
        0
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Serentak

#[sqlx::test(migrations = "./migrations")]
async fn dua_instance_pembangkit_serentak_tidak_menggandakan_apa_pun(pool: PgPool) {
    let d = dunia(pool).await;
    logbook_menunggu(&d, &minggu_lalu(&d, 3).await, 15, false).await; // eskalasi PIC + kasus otomatis
    kasus_umur(&d, "akademik", "ditriase", 7).await; // kasus tanpa respons (jenis akademik; kasus otomatis jenis mitra)
    let siang = senin_siang(&d).await;
    let (a, b) = (d.pool.clone(), d.pool.clone());
    let (ha, hb) = tokio::join!(
        tokio::spawn(async move { jalankan_semua(&a, siang).await }),
        tokio::spawn(async move { jalankan_semua(&b, siang).await })
    );
    let (ha, hb) = (ha.unwrap().unwrap(), hb.unwrap().unwrap());
    let jumlah_hasil = |f: fn(&HasilPembangkit) -> u64| f(&ha) + f(&hb);
    assert_eq!(jumlah_hasil(|h| h.eskalasi_pic), 1);
    assert_eq!(jumlah_hasil(|h| h.kasus_otomatis), 1);
    assert_eq!(jumlah_hasil(|h| h.peringatan_baru), 1);
    assert_eq!(jumlah_hasil(|h| h.kasus_dieskalasi), 1);
    assert_eq!(jumlah_hasil(|h| h.pengingat_logbook), 1);
    assert_eq!(notif(&d, "eskalasi_tenggat").await, 1);
    assert_eq!(notif(&d, "peringatan_dini").await, 2);
    assert_eq!(notif(&d, "pengingat_logbook").await, 1);
    assert_eq!(
        jumlah(
            &d,
            "SELECT count(*) FROM kasus WHERE kunci_otomatis IS NOT NULL"
        )
        .await,
        1
    );
    assert_eq!(
        jumlah(&d, "SELECT count(*) FROM peringatan_tercatat").await,
        1
    );
}
