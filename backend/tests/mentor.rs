//! Tes kelola Mentor oleh PIC Mitra (Prompt R2): undangan dan login, PIC merangkap Mentor, nonaktifkan dan aktifkan
//! kembali, tautkan ke lowongan, tunjuk dan ganti pada penempatan, serta pagar 403. Penolakan penetapan tanpa Mentor
//! diuji di tests/matching.rs, dan perpindahan antrean di tests/pelaksanaan.rs. Butuh PostgreSQL.

mod common;

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use common::{kirim, kirim_json, panggil, pengguna_dengan_sesi, status, Respons, Sesi};
use immersion_backend::{app::bangun_router, auth::email::PengirimEmail};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

#[derive(Default, Clone)]
struct EmailTangkap(Arc<Mutex<Vec<(String, String)>>>);

impl PengirimEmail for EmailTangkap {
    fn tersedia(&self) -> bool {
        true
    }
    fn kirim_pesan<'a>(
        &'a self,
        _ke: &'a str,
        _subjek: &'a str,
        _isi: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }
    fn kirim_otp<'a>(
        &'a self,
        ke: &'a str,
        kode: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            self.0.lock().unwrap().push((ke.into(), kode.into()));
            Ok(())
        })
    }
}

struct Dunia {
    pool: PgPool,
    mitra_a: Uuid,
    mitra_b: Uuid,
    program: Uuid,
    periode: Uuid,
    prodi: Uuid,
    /// Lowongan terbit mitra A tanpa Mentor.
    lowongan: Uuid,
    lowongan_b: Uuid,
    pic: Sesi,
    pic_id: Uuid,
    pic_lain: Sesi,
    mentor: Sesi,
    mentor_id: Uuid,
    mentor_lain_id: Uuid,
}

async fn mitra(pool: &PgPool, nama: &str) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
    )
    .bind(nama)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, $2, current_date - 90, current_date + 300, 'berlaku')",
    )
    .bind(id)
    .bind(format!("PKS/{nama}"))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn lowongan(pool: &PgPool, mitra: Uuid, program: Uuid, judul: &str, status: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, kuota, status)
         VALUES ($1, $2, $3, 9, $4::status_lowongan) RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .bind(judul)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'F1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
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
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 40, 'dibuka') RETURNING id",
    )
    .bind(periode)
    .bind(skema)
    .bind(aturan)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mitra_a = mitra(&pool, "PT Alfa").await;
    let mitra_b = mitra(&pool, "PT Beta").await;
    let l = lowongan(&pool, mitra_a, program, "Analis", "dipublikasikan").await;
    let lowongan_b = lowongan(&pool, mitra_b, program, "Desainer", "dipublikasikan").await;
    let (pic_id, pic) = pengguna_dengan_sesi(
        &pool,
        "pic@alfa.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_a))],
    )
    .await;
    let (_, pic_lain) = pengguna_dengan_sesi(
        &pool,
        "pic@beta.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_b))],
    )
    .await;
    let (mentor_id, mentor) = pengguna_dengan_sesi(
        &pool,
        "mentor@alfa.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra_a))],
    )
    .await;
    let (mentor_lain_id, _) = pengguna_dengan_sesi(
        &pool,
        "mentor@beta.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra_b))],
    )
    .await;
    Dunia {
        pool,
        mitra_a,
        mitra_b,
        program,
        periode,
        prodi,
        lowongan: l,
        lowongan_b,
        pic,
        pic_id,
        pic_lain,
        mentor,
        mentor_id,
        mentor_lain_id,
    }
}

/// Penempatan aktif milik mahasiswa baru yang berkasnya Berjalan, pada `lowongan` dengan `mentor`.
async fn penempatan(d: &Dunia, nim: &str, lowongan: Uuid, mentor: Option<Uuid>) -> Uuid {
    let (pengguna, _) = pengguna_dengan_sesi(
        &d.pool,
        &format!("{nim}@mhs.test"),
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let mahasiswa: Uuid = sqlx::query_scalar(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, 'Mahasiswa ' || $1, $2, 5, 3.5, 90, true, $3) RETURNING id",
    )
    .bind(nim)
    .bind(d.prodi)
    .bind(pengguna)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let berkas: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(mahasiswa)
    .bind(d.periode)
    .bind(d.program)
    .fetch_one(&d.pool)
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
        .execute(&d.pool)
        .await
        .unwrap();
    }
    sqlx::query_scalar(
        "INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai) VALUES ($1, $2, $3, current_date) RETURNING id",
    )
    .bind(berkas)
    .bind(lowongan)
    .bind(mentor)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn post(d: &Dunia, sesi: &Sesi, path: &str, body: Value) -> Respons {
    panggil(&d.pool, "POST", path, sesi, Some(body)).await
}

async fn undang(d: &Dunia, sesi: &Sesi, email: &str, nama: &str) -> Respons {
    let path = format!("/api/mitra/{}/mentor", d.mitra_a);
    post(
        d,
        sesi,
        &path,
        json!({ "nama": nama, "email": email, "jabatan": "Analis Senior" }),
    )
    .await
}

async fn aksi_akun(d: &Dunia, mentor: Uuid, aksi: &str, alasan: Option<&str>) -> Respons {
    let path = format!("/api/mitra/{}/mentor/{mentor}/aksi", d.mitra_a);
    post(d, &d.pic, &path, json!({ "aksi": aksi, "alasan": alasan })).await
}

async fn tautkan(d: &Dunia, lowongan: Uuid, mentor: Uuid, alasan: Option<&str>) -> Respons {
    let path = format!("/api/lowongan/{lowongan}/mentor");
    post(
        d,
        &d.pic,
        &path,
        json!({ "mentor_id": mentor, "alasan": alasan }),
    )
    .await
}

async fn aksi_penempatan(
    d: &Dunia,
    aksi: &str,
    ids: &[Uuid],
    mentor: Uuid,
    alasan: Option<&str>,
) -> Respons {
    post(
        d,
        &d.pic,
        "/api/penempatan/mentor",
        json!({ "aksi": aksi, "penempatan_ids": ids, "mentor_id": mentor, "alasan": alasan }),
    )
    .await
}

async fn tim(d: &Dunia) -> Value {
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/mitra/{}/mentor", d.mitra_a),
        &d.pic,
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());
    r.json()
}

async fn mentor_db(d: &Dunia, tabel: &str, id: Uuid) -> Option<Uuid> {
    sqlx::query_scalar(&format!("SELECT mentor_id FROM {tabel} WHERE id = $1"))
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn hitung(d: &Dunia, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&d.pool).await.unwrap()
}

/// Langkah 1 login mitra (kata sandi); bila berhasil, langkah 2 (OTP dari email) dan kode status akhirnya.
async fn masuk_mitra(pool: &PgPool, email: &str, sandi: &str) -> u16 {
    let surat = EmailTangkap::default();
    let router = bangun_router(status(pool, &[]).dengan_email(Arc::new(surat.clone())));
    let body = json!({ "email": email, "kata_sandi": sandi }).to_string();
    let r = kirim(&router, kirim_json("POST", "/api/auth/mitra/masuk", &body)).await;
    if r.status != 200 {
        return r.status.as_u16();
    }
    let kode = surat.0.lock().unwrap()[0].1.clone();
    let body = json!({ "tantangan_id": r.json()["tantangan_id"], "kode": kode }).to_string();
    kirim(&router, kirim_json("POST", "/api/auth/mitra/otp", &body))
        .await
        .status
        .as_u16()
}

async fn status_saya(d: &Dunia, sesi: &Sesi) -> u16 {
    panggil(&d.pool, "GET", "/api/saya", sesi, None)
        .await
        .status
        .as_u16()
}

#[sqlx::test]
async fn pic_mengundang_mentor_yang_lalu_masuk_dengan_kata_sandi_dan_otp(pool: PgPool) {
    let d = dunia(pool).await;
    let r = undang(&d, &d.pic, "baru@alfa.test", "Mentor Baru").await;
    assert_eq!(r.status, 201, "{}", r.json());
    let sandi = r.json()["kata_sandi_sementara"]
        .as_str()
        .unwrap()
        .to_string();
    let id: Uuid = r.json()["mentor_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(sandi.len(), 16);

    let (hash, tipe, jabatan, aktif): (String, String, String, bool) = sqlx::query_as(
        "SELECT kata_sandi_hash, tipe::text, jabatan, mentor_aktif(id, $2) FROM pengguna WHERE id = $1",
    )
    .bind(id)
    .bind(d.mitra_a)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert_eq!(
        (tipe.as_str(), jabatan.as_str(), aktif),
        ("mitra", "Analis Senior", true)
    );
    // Cakupan perannya hanya mitra A, dan kata sandi tidak tercatat di audit maupun riwayat.
    let di_b: bool = sqlx::query_scalar("SELECT mentor_aktif($1, $2)")
        .bind(id)
        .bind(d.mitra_b)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert!(!di_b);
    let jejak: String = sqlx::query_scalar(
        "SELECT string_agg(coalesce(nilai_baru::text, ''), ' ') FROM jejak_audit WHERE aksi = 'undang_mentor'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(jejak.contains("baru@alfa.test") && !jejak.contains(&sandi));
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM riwayat_status WHERE aksi = 'undang_mentor'"
        )
        .await,
        1
    );

    assert_eq!(masuk_mitra(&d.pool, "baru@alfa.test", "salah").await, 401);
    assert_eq!(masuk_mitra(&d.pool, "baru@alfa.test", &sandi).await, 200);

    // Isian tidak sah dan email yang sudah dipakai.
    for (email, nama) in [("bukan-email", "X"), ("x@alfa.test", "   ")] {
        assert_eq!(undang(&d, &d.pic, email, nama).await.status, 422);
    }
    let r = post(
        &d,
        &d.pic,
        &format!("/api/mitra/{}/mentor", d.mitra_a),
        json!({ "nama": "X", "email": "x@alfa.test", "jabatan": " " }),
    )
    .await;
    assert_eq!(r.status, 422);
    for email in ["BARU@alfa.test", "mentor@beta.test", "pic@beta.test"] {
        assert_eq!(undang(&d, &d.pic, email, "Y").await.status, 409, "{email}");
    }
}

#[sqlx::test]
async fn pic_bisa_merangkap_mentor_tanpa_kehilangan_login_pic(pool: PgPool) {
    let d = dunia(pool).await;
    let r = undang(&d, &d.pic, "pic@alfa.test", "").await;
    assert_eq!(r.status, 201, "{}", r.json());
    assert_eq!(r.json()["kata_sandi_sementara"], Value::Null);
    assert_eq!(r.json()["mentor_id"], d.pic_id.to_string());
    let anggota = tim(&d).await["mentor"].as_array().unwrap().clone();
    assert!(anggota
        .iter()
        .any(|m| m["id"] == d.pic_id.to_string() && m["akun_sendiri"] == true));
    assert_eq!(undang(&d, &d.pic, "pic@alfa.test", "").await.status, 409);
    assert_eq!(tautkan(&d, d.lowongan, d.pic_id, None).await.status, 204);

    let r = aksi_akun(
        &d,
        d.pic_id,
        "nonaktifkan_mentor",
        Some("Sudah ada Mentor lain"),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());
    // Hanya peran Mentor yang berakhir: sesi PIC tetap hidup dan akun tetap aktif.
    assert_eq!(status_saya(&d, &d.pic).await, 200);
    assert_eq!(mentor_db(&d, "lowongan", d.lowongan).await, None);
    let (aktif, pic): (bool, i64) = sqlx::query_as(
        "SELECT p.aktif, (SELECT count(*) FROM peran_pengguna WHERE pengguna_id = p.id AND berlaku_sampai IS NULL)
         FROM pengguna p WHERE p.id = $1",
    )
    .bind(d.pic_id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((aktif, pic), (true, 1));
    // Aktif kembali tanpa kata sandi baru, karena akunnya tidak pernah dimatikan.
    let r = aksi_akun(&d, d.pic_id, "aktifkan_mentor", None).await;
    assert_eq!(r.json()["kata_sandi_sementara"], Value::Null);
}

#[sqlx::test]
async fn mentor_nonaktif_tidak_bisa_masuk_atau_dipilih_dan_bisa_diaktifkan_lagi(pool: PgPool) {
    let d = dunia(pool).await;
    let r = undang(&d, &d.pic, "baru@alfa.test", "Mentor Baru").await;
    let sandi = r.json()["kata_sandi_sementara"]
        .as_str()
        .unwrap()
        .to_string();
    let baru: Uuid = r.json()["mentor_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(tautkan(&d, d.lowongan, d.mentor_id, None).await.status, 204);
    let p = penempatan(&d, "N1", d.lowongan, Some(d.mentor_id)).await;

    for alasan in [None, Some("  ")] {
        let r = aksi_akun(&d, d.mentor_id, "nonaktifkan_mentor", alasan).await;
        assert_eq!(r.status, 422, "{}", r.json());
    }
    assert_eq!(status_saya(&d, &d.mentor).await, 200);
    let r = aksi_akun(
        &d,
        d.mentor_id,
        "nonaktifkan_mentor",
        Some("Mengundurkan diri"),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());
    // Sesi yang sedang terbuka langsung putus.
    assert_eq!(status_saya(&d, &d.mentor).await, 401);
    // Tautan lowongan dilepas dan tercatat; penempatan tetap, ditandai perlu Mentor baru.
    assert_eq!(mentor_db(&d, "lowongan", d.lowongan).await, None);
    assert_eq!(mentor_db(&d, "penempatan", p).await, Some(d.mentor_id));
    assert_eq!(
        hitung(&d, "SELECT count(*) FROM riwayat_status WHERE aksi IN ('lepas_mentor', 'nonaktifkan_mentor')").await,
        2
    );
    let t = tim(&d).await;
    assert_eq!(t["penempatan"][0]["perlu_mentor"], true);
    let anggota = t["mentor"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == d.mentor_id.to_string())
        .unwrap()
        .clone();
    assert_eq!(
        (
            anggota["aktif"].clone(),
            anggota["jumlah_mahasiswa"].clone()
        ),
        (json!(false), json!(1))
    );
    let inbox = panggil(&d.pool, "GET", "/api/inbox", &d.pic, None).await;
    assert_eq!(inbox.json()["penempatan_tanpa_mentor"], 1);
    let inbox = panggil(&d.pool, "GET", "/api/inbox", &d.pic_lain, None).await;
    assert_eq!(inbox.json()["penempatan_tanpa_mentor"], 0);

    // Tidak bisa dipilih.
    assert_eq!(tautkan(&d, d.lowongan, d.mentor_id, None).await.status, 422);
    let p2 = penempatan(&d, "N2", d.lowongan, None).await;
    let r = aksi_penempatan(&d, "tunjuk_mentor", &[p2], d.mentor_id, None).await;
    assert_eq!(r.status, 422, "{}", r.json());
    assert_eq!(
        aksi_akun(&d, d.mentor_id, "nonaktifkan_mentor", Some("lagi"))
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_akun(&d, d.mentor_lain_id, "nonaktifkan_mentor", Some("x"))
            .await
            .status,
        404
    );

    // Mentor yang dibuat lewat undangan: sesudah dinonaktifkan tidak bisa login.
    assert_eq!(masuk_mitra(&d.pool, "baru@alfa.test", &sandi).await, 200);
    assert_eq!(
        aksi_akun(&d, baru, "nonaktifkan_mentor", Some("Cuti panjang"))
            .await
            .status,
        200
    );
    assert_eq!(masuk_mitra(&d.pool, "baru@alfa.test", &sandi).await, 401);

    // Aktif kembali: kata sandi baru, yang lama tidak berlaku.
    assert_eq!(
        aksi_akun(&d, baru, "aktifkan_mentor", None).await.status,
        200
    );
    assert_eq!(
        aksi_akun(&d, baru, "aktifkan_mentor", None).await.status,
        409
    );
    let r = aksi_akun(&d, baru, "nonaktifkan_mentor", Some("Uji")).await;
    assert_eq!(r.status, 200);
    let r = aksi_akun(&d, baru, "aktifkan_mentor", None).await;
    let sandi_baru = r.json()["kata_sandi_sementara"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(sandi_baru, sandi);
    assert_eq!(masuk_mitra(&d.pool, "baru@alfa.test", &sandi).await, 401);
    assert_eq!(
        masuk_mitra(&d.pool, "baru@alfa.test", &sandi_baru).await,
        200
    );
    let bocor: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE coalesce(nilai_baru::text, '') LIKE '%' || $1 || '%'",
    )
    .bind(&sandi_baru)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(bocor, 0);
}

#[sqlx::test]
async fn pic_mitra_lain_dan_peran_lain_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let p = penempatan(&d, "N1", d.lowongan, None).await;
    let tim_path = format!("/api/mitra/{}/mentor", d.mitra_a);
    let akun_path = format!("/api/mitra/{}/mentor/{}/aksi", d.mitra_a, d.mentor_id);
    let low_path = format!("/api/lowongan/{}/mentor", d.lowongan);

    let mut pelaku: Vec<(String, Sesi)> = vec![(
        "pic mitra lain".into(),
        Sesi {
            token: d.pic_lain.token.clone(),
            csrf: d.pic_lain.csrf.clone(),
        },
    )];
    for (peran, prodi, mitra) in [
        ("mahasiswa", None, None),
        ("mentor_mitra", None, Some(d.mitra_a)),
        ("dosen_pembimbing", Some(d.prodi), None),
        ("kaprodi", Some(d.prodi), None),
        ("staf_biro_immersion", None, None),
        ("kepala_biro_immersion", None, None),
        ("biro_kerja_sama", None, None),
        ("wr_akademik", None, None),
        ("rektor", None, None),
        ("baa", None, None),
        ("biro_keuangan", None, None),
        ("biro_kemahasiswaan", None, None),
        ("lpm", None, None),
        ("biro_it", None, None),
    ] {
        let (_, sesi) = pengguna_dengan_sesi(
            &d.pool,
            &format!("{peran}@peran.test"),
            "kampus",
            &[(peran, prodi, mitra)],
        )
        .await;
        pelaku.push((peran.into(), sesi));
    }

    for (nama, sesi) in &pelaku {
        let kasus = [
            panggil(&d.pool, "GET", &tim_path, sesi, None).await,
            post(
                &d,
                sesi,
                &tim_path,
                json!({ "nama": "X", "email": "x@x.test", "jabatan": "J" }),
            )
            .await,
            post(
                &d,
                sesi,
                &akun_path,
                json!({ "aksi": "nonaktifkan_mentor", "alasan": "x" }),
            )
            .await,
            post(&d, sesi, &akun_path, json!({ "aksi": "aktifkan_mentor" })).await,
            post(&d, sesi, &low_path, json!({ "mentor_id": d.mentor_id })).await,
            post(
                &d,
                sesi,
                "/api/penempatan/mentor",
                json!({ "aksi": "tunjuk_mentor", "penempatan_ids": [p], "mentor_id": d.mentor_id }),
            )
            .await,
        ];
        for (i, r) in kasus.iter().enumerate() {
            assert_eq!(r.status, 403, "{nama}, permintaan {i}: {}", r.json());
        }
    }
    assert_eq!(mentor_db(&d, "lowongan", d.lowongan).await, None);
    assert_eq!(mentor_db(&d, "penempatan", p).await, None);
    assert_eq!(status_saya(&d, &d.mentor).await, 200);
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM riwayat_status WHERE aksi LIKE '%mentor%'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn tautkan_lowongan_wajib_alasan_hanya_saat_mengganti(pool: PgPool) {
    let d = dunia(pool).await;
    let r = undang(&d, &d.pic, "kedua@alfa.test", "Mentor Kedua").await;
    let kedua: Uuid = r.json()["mentor_id"].as_str().unwrap().parse().unwrap();

    // Lowongan yang sudah terbit tetap bisa diberi Mentor.
    assert_eq!(tautkan(&d, d.lowongan, d.mentor_id, None).await.status, 204);
    assert_eq!(tautkan(&d, d.lowongan, d.mentor_id, None).await.status, 409);
    assert_eq!(tautkan(&d, d.lowongan, kedua, None).await.status, 422);
    assert_eq!(
        tautkan(&d, d.lowongan, d.mentor_lain_id, Some("x"))
            .await
            .status,
        422,
        "Mentor mitra lain"
    );
    assert_eq!(tautkan(&d, Uuid::new_v4(), kedua, None).await.status, 404);
    assert_eq!(
        tautkan(&d, d.lowongan_b, d.mentor_id, None).await.status,
        403
    );
    assert_eq!(
        mentor_db(&d, "lowongan", d.lowongan).await,
        Some(d.mentor_id)
    );
    assert_eq!(
        tautkan(&d, d.lowongan, kedua, Some("Rotasi tim"))
            .await
            .status,
        204
    );
    assert_eq!(mentor_db(&d, "lowongan", d.lowongan).await, Some(kedua));

    // Alasan ganti Mentor tidak tampil sebagai alasan pengembalian lowongan.
    let draf = lowongan(&d.pool, d.mitra_a, d.program, "Draf", "draf").await;
    assert_eq!(tautkan(&d, draf, kedua, None).await.status, 204);
    assert_eq!(
        tautkan(&d, draf, d.mentor_id, Some("Ganti sebelum terbit"))
            .await
            .status,
        204
    );
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/lowongan/{draf}"),
        &d.pic,
        None,
    )
    .await;
    assert_eq!(r.json()["alasan_pengembalian"], Value::Null, "{}", r.json());
    assert_eq!(r.json()["mentor"], "mentor@alfa.test");
    assert_eq!(r.json()["mentor_aktif"], true);
    assert_eq!(r.json()["boleh_tautkan_mentor"], true);
}

#[sqlx::test]
async fn tunjuk_dan_ganti_mentor_pada_penempatan_dengan_urutan_dan_satu_transaksi(pool: PgPool) {
    let d = dunia(pool).await;
    let r = undang(&d, &d.pic, "kedua@alfa.test", "Mentor Kedua").await;
    let kedua: Uuid = r.json()["mentor_id"].as_str().unwrap().parse().unwrap();
    let a = penempatan(&d, "N1", d.lowongan, None).await;
    let b = penempatan(&d, "N2", d.lowongan, None).await;
    let milik_b = penempatan(&d, "N3", d.lowongan_b, None).await;

    let r = aksi_penempatan(&d, "ganti_mentor", &[a], d.mentor_id, Some("x")).await;
    assert_eq!(r.status, 409, "{}", r.json());
    let r = aksi_penempatan(&d, "tunjuk_mentor", &[a, milik_b], d.mentor_id, None).await;
    assert_eq!(r.status, 403, "{}", r.json());
    assert!(!r.json()["pesan"].as_str().unwrap().contains("N3"));
    let r = aksi_penempatan(&d, "tunjuk_mentor", &[a, Uuid::new_v4()], d.mentor_id, None).await;
    assert_eq!(r.status, 404);
    assert_eq!(
        aksi_penempatan(&d, "tunjuk_mentor", &[], d.mentor_id, None)
            .await
            .status,
        422
    );
    let banyak: Vec<Uuid> = (0..51).map(|_| Uuid::new_v4()).collect();
    assert_eq!(
        aksi_penempatan(&d, "tunjuk_mentor", &banyak, d.mentor_id, None)
            .await
            .status,
        422
    );
    assert_eq!(mentor_db(&d, "penempatan", a).await, None);

    let r = aksi_penempatan(&d, "tunjuk_mentor", &[a, b, a], d.mentor_id, None).await;
    assert_eq!(r.status, 200, "{}", r.json());
    assert_eq!(r.json()["jumlah"], 2);
    assert_eq!(
        hitung(&d, "SELECT count(*) FROM riwayat_status WHERE entitas = 'penempatan' AND aksi = 'tunjuk_mentor'").await,
        2
    );
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'tunjuk_mentor' AND peran = 'pic_mitra'"
        )
        .await,
        2
    );
    assert_eq!(
        aksi_penempatan(&d, "tunjuk_mentor", &[a], kedua, None)
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_penempatan(&d, "ganti_mentor", &[a], kedua, None)
            .await
            .status,
        422
    );
    assert_eq!(
        aksi_penempatan(&d, "ganti_mentor", &[a], d.mentor_id, Some("sama"))
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_penempatan(&d, "ganti_mentor", &[a], d.mentor_lain_id, Some("x"))
            .await
            .status,
        422
    );

    // Satu yang sudah ditutup membatalkan seluruh pilihan.
    sqlx::query("UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE id = $1")
        .bind(b)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = aksi_penempatan(&d, "ganti_mentor", &[a, b], kedua, Some("Rotasi")).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert_eq!(mentor_db(&d, "penempatan", a).await, Some(d.mentor_id));

    let r = aksi_penempatan(&d, "ganti_mentor", &[a], kedua, Some("  Rotasi tim  ")).await;
    assert_eq!(r.status, 200, "{}", r.json());
    assert_eq!(mentor_db(&d, "penempatan", a).await, Some(kedua));
    let (lama, alasan): (Value, String) = sqlx::query_as(
        "SELECT nilai_lama, alasan FROM jejak_audit WHERE aksi = 'ganti_mentor' AND entitas_id = $1",
    )
    .bind(a)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(lama["mentor_id"], d.mentor_id.to_string());
    assert_eq!(alasan, "Rotasi tim");
    // Tim Mentor tidak memuat NIM atau data akademik.
    let teks = tim(&d).await.to_string();
    assert!(!teks.contains("nim") && !teks.contains("ipk"), "{teks}");
}
