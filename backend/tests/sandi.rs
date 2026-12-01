//! Tes Prompt A1: wajib ganti kata sandi sementara, ganti kata sandi, dan reset lewat email. Butuh PostgreSQL.

mod common;

use std::{
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Algorithm, Argon2, Params, Version,
};
use axum::{body::Body, http::Request, Router};
use common::{kirim, panggil, pengguna_dengan_sesi, status, Respons, Sesi};
use immersion_backend::{app::bangun_router, auth::email::PengirimEmail};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

const SANDI: &str = "sandi-lama-uji-123";
const SANDI_BARU: &str = "beberapa kata yang panjang";
const IP: &str = "203.0.113.10";

type Kirim<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Satu email yang "terkirim": (tujuan, penerima, kode).
type Catatan = (&'static str, String, String);

#[derive(Clone, Default)]
struct Surat {
    isi: Arc<Mutex<Vec<Catatan>>>,
    reset_gagal: Arc<AtomicBool>,
}

impl Surat {
    fn kode(&self, tujuan: &str) -> Vec<String> {
        self.isi
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.0 == tujuan)
            .map(|s| s.2.clone())
            .collect()
    }

    fn catat<'a>(&'a self, tujuan: &'static str, ke: &'a str, kode: &'a str) -> Kirim<'a> {
        Box::pin(async move {
            self.isi
                .lock()
                .unwrap()
                .push((tujuan, ke.into(), kode.into()));
            Ok(())
        })
    }
}

impl PengirimEmail for Surat {
    fn tersedia(&self) -> bool {
        true
    }
    fn kirim_pesan<'a>(&'a self, _: &'a str, _: &'a str, _: &'a str) -> Kirim<'a> {
        Box::pin(async { Ok(()) })
    }
    fn kirim_otp<'a>(&'a self, ke: &'a str, kode: &'a str) -> Kirim<'a> {
        self.catat("masuk", ke, kode)
    }
    fn kirim_otp_reset<'a>(&'a self, ke: &'a str, kode: &'a str) -> Kirim<'a> {
        if self.reset_gagal.load(Ordering::SeqCst) {
            return Box::pin(async { Err("server email menolak".to_string()) });
        }
        self.catat("reset", ke, kode)
    }
}

struct Dunia {
    pool: PgPool,
    r: Router,
    surat: Surat,
    mitra: Uuid,
}

async fn dunia(pool: PgPool) -> Dunia {
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('M', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let surat = Surat::default();
    let r = bangun_router(
        status(&pool, &[("TRUST_PROXY", "true")]).dengan_email(Arc::new(surat.clone())),
    );
    Dunia {
        pool,
        r,
        surat,
        mitra,
    }
}

fn hash_murah(kata_sandi: &str) -> String {
    let params = Params::new(8, 1, 1, None).unwrap();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(kata_sandi.as_bytes(), &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string()
}

/// Akun PIC dengan kata sandi `SANDI`.
async fn akun(d: &Dunia, email: &str, wajib: bool) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email, kata_sandi_hash, wajib_ganti_sandi)
         VALUES ('mitra', 'PIC Uji', $1, $2, $3) RETURNING id",
    )
    .bind(email)
    .bind(hash_murah(SANDI))
    .bind(wajib)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, mitra_id) VALUES ($1, 'pic_mitra', $2)",
    )
    .bind(id)
    .bind(d.mitra)
    .execute(&d.pool)
    .await
    .unwrap();
    id
}

fn permintaan(
    metode: &str,
    path: &str,
    sesi: Option<&Sesi>,
    ip: &str,
    body: Option<Value>,
) -> Request<Body> {
    let mut b = Request::builder()
        .method(metode)
        .uri(path)
        .header("x-forwarded-for", ip);
    if let Some(s) = sesi {
        b = b.header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf));
        if metode != "GET" {
            b = b.header("x-csrf-token", s.csrf.as_str());
        }
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap()
}

async fn pos(d: &Dunia, path: &str, sesi: Option<&Sesi>, ip: &str, body: Value) -> Respons {
    kirim(&d.r, permintaan("POST", path, sesi, ip, Some(body))).await
}

async fn ambil(d: &Dunia, path: &str, sesi: &Sesi) -> Respons {
    kirim(&d.r, permintaan("GET", path, Some(sesi), IP, None)).await
}

async fn langkah_sandi(d: &Dunia, email: &str, sandi: &str, ip: &str) -> Respons {
    pos(
        d,
        "/api/auth/mitra/masuk",
        None,
        ip,
        json!({ "email": email, "kata_sandi": sandi }),
    )
    .await
}

async fn langkah_otp(d: &Dunia, tantangan: &Value, kode: &str) -> Respons {
    pos(
        d,
        "/api/auth/mitra/otp",
        None,
        IP,
        json!({ "tantangan_id": tantangan, "kode": kode }),
    )
    .await
}

fn sesi_dari(r: &Respons) -> Sesi {
    let cookie = |nama: &str| {
        r.headers
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|v| {
                v.split(';')
                    .next()?
                    .strip_prefix(&format!("{nama}="))
                    .map(str::to_string)
            })
            .expect("cookie sesi")
    };
    Sesi {
        token: cookie("sesi"),
        csrf: cookie("csrf"),
    }
}

/// Login lengkap: kata sandi lalu OTP.
async fn masuk(d: &Dunia, email: &str, sandi: &str) -> Sesi {
    let r = langkah_sandi(d, email, sandi, IP).await;
    assert_eq!(r.status, 200, "{}", r.json());
    let kode = d.surat.kode("masuk").pop().unwrap();
    let r = langkah_otp(d, &r.json()["tantangan_id"], &kode).await;
    assert_eq!(r.status, 200, "{}", r.json());
    sesi_dari(&r)
}

async fn hitung(d: &Dunia, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&d.pool).await.unwrap()
}

/// Menunggu pekerjaan latar (kode reset dibuat sesudah server menjawab).
async fn tunggu(d: &Dunia, sql: &str, minimal: i64) {
    for _ in 0..500 {
        if hitung(d, sql).await >= minimal {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("pekerjaan latar tidak selesai: {sql}");
}

const SQL_DIKIRIM: &str = "SELECT count(*) FROM jejak_audit WHERE aksi = 'otp_reset_dikirim'";

/// Meminta kode reset untuk akun TERDAFTAR dan menunggu emailnya: (tantangan_id, kode).
async fn minta_reset(d: &Dunia, email: &str, ip: &str) -> (Value, String) {
    let sebelum = d.surat.kode("reset").len();
    let r = pos(
        d,
        "/api/auth/mitra/lupa-sandi",
        None,
        ip,
        json!({ "email": email }),
    )
    .await;
    assert_eq!(r.status, 202, "{}", r.json());
    for _ in 0..500 {
        let kode = d.surat.kode("reset");
        if kode.len() > sebelum {
            return (
                r.json()["tantangan_id"].clone(),
                kode.last().unwrap().clone(),
            );
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("kode reset tidak terkirim");
}

async fn reset(
    d: &Dunia,
    email: &str,
    tantangan: &Value,
    kode: &str,
    baru: &str,
    ip: &str,
) -> Respons {
    pos(
        d,
        "/api/auth/mitra/reset-sandi",
        None,
        ip,
        json!({ "email": email, "tantangan_id": tantangan, "kode": kode, "sandi_baru": baru }),
    )
    .await
}

fn kode_lain(kode: &str) -> String {
    let n: u32 = kode.parse().unwrap();
    format!("{:06}", (n + 1) % 1_000_000)
}

async fn ganti(d: &Dunia, sesi: &Sesi, lama: &str, baru: &str) -> Respons {
    pos(
        d,
        "/api/auth/mitra/sandi",
        Some(sesi),
        IP,
        json!({ "sandi_lama": lama, "sandi_baru": baru }),
    )
    .await
}

/// Seluruh isi jejak audit; tidak boleh memuat kata sandi, kode, atau email.
async fn isi_audit_akun(d: &Dunia) -> String {
    sqlx::query_scalar(
        "SELECT coalesce(string_agg(concat_ws(' ', aksi, nilai_lama::text, nilai_baru::text, alasan), ' | '), '')
         FROM jejak_audit WHERE entitas IN ('pengguna', 'sesi')",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn wajib(d: &Dunia, email: &str) -> bool {
    sqlx::query_scalar("SELECT wajib_ganti_sandi FROM pengguna WHERE email = $1")
        .bind(email)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

// ============================================================ wajib ganti

#[sqlx::test]
async fn mentor_baru_hanya_boleh_ganti_sandi_atau_keluar(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, pic) = pengguna_dengan_sesi(
        &d.pool,
        "pic@alfa.test",
        "mitra",
        &[("pic_mitra", None, Some(d.mitra))],
    )
    .await;
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/mitra/{}/mentor", d.mitra),
        &pic,
        Some(json!({ "nama": "Mentor Baru", "email": "baru@alfa.test", "jabatan": "Analis" })),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.json());
    let sementara = r.json()["kata_sandi_sementara"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(wajib(&d, "baru@alfa.test").await);

    let sesi = masuk(&d, "baru@alfa.test", &sementara).await;
    // Semua rute lain terkunci: baca, ubah, dokumentasi API, dan alamat yang tidak ada.
    for path in [
        "/api/saya",
        "/api/saya/whatsapp",
        "/api/inbox",
        "/api/docs/openapi.json",
        "/api/tidak-ada",
    ] {
        let r = ambil(&d, path, &sesi).await;
        assert_eq!(r.status, 403, "{path}");
        assert_eq!(r.json()["kode"], "wajib_ganti_sandi", "{path}");
    }
    let r = kirim(
        &d.r,
        permintaan(
            "PUT",
            "/api/saya/whatsapp",
            Some(&sesi),
            IP,
            Some(json!({ "nomor": "+6281234567890", "setuju": true })),
        ),
    )
    .await;
    assert_eq!(r.json()["kode"], "wajib_ganti_sandi");
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM pengguna WHERE nomor_whatsapp IS NOT NULL"
        )
        .await,
        0
    );

    // CSRF tetap wajib pada ganti sandi.
    let tanpa_csrf = Request::post("/api/auth/mitra/sandi")
        .header("cookie", format!("sesi={}", sesi.token))
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(
        kirim(&d.r, tanpa_csrf).await.json()["kode"],
        "csrf_tidak_valid"
    );

    // Keluar boleh.
    let lain = masuk(&d, "baru@alfa.test", &sementara).await;
    let r = pos(&d, "/api/auth/keluar", Some(&lain), IP, json!({})).await;
    assert_eq!(r.status, 200);

    let r = ganti(&d, &sesi, &sementara, SANDI_BARU).await;
    assert_eq!(r.status, 204, "{:?}", String::from_utf8_lossy(&r.body));
    assert!(!wajib(&d, "baru@alfa.test").await);
    for path in ["/api/saya", "/api/inbox"] {
        assert_eq!(ambil(&d, path, &sesi).await.status, 200, "{path}");
    }
    assert_eq!(
        langkah_sandi(&d, "baru@alfa.test", &sementara, IP)
            .await
            .status,
        401
    );
}

#[sqlx::test]
async fn setiap_kata_sandi_sementara_memasang_penanda(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, bks) = pengguna_dengan_sesi(
        &d.pool,
        "bks@uji.test",
        "kampus",
        &[("biro_kerja_sama", None, None)],
    )
    .await;
    let r = panggil(
        &d.pool,
        "POST",
        "/api/mitra",
        &bks,
        Some(json!({ "nama": "PT Baru", "jenis": "industri", "pic_nama": "Sari", "pic_email": "sari@ptbaru.test" })),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.json());
    assert!(wajib(&d, "sari@ptbaru.test").await);

    let (pic_id, pic) = pengguna_dengan_sesi(
        &d.pool,
        "pic@alfa.test",
        "mitra",
        &[("pic_mitra", None, Some(d.mitra))],
    )
    .await;
    let undang = |email: &str| json!({ "nama": "Mentor", "email": email, "jabatan": "Analis" });
    let path = format!("/api/mitra/{}/mentor", d.mitra);
    // PIC yang merangkap Mentor tidak mendapat kata sandi baru, jadi penandanya tidak berubah.
    let r = panggil(&d.pool, "POST", &path, &pic, Some(undang("pic@alfa.test"))).await;
    assert_eq!(r.status, 201, "{}", r.json());
    assert!(!wajib(&d, "pic@alfa.test").await);
    assert_eq!(r.json()["mentor_id"], pic_id.to_string());

    let r = panggil(&d.pool, "POST", &path, &pic, Some(undang("baru@alfa.test"))).await;
    let mentor = r.json()["mentor_id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE pengguna SET wajib_ganti_sandi = false WHERE email = 'baru@alfa.test'")
        .execute(&d.pool)
        .await
        .unwrap();
    // Aktif kembali memberi kata sandi sementara baru: penanda dipasang lagi.
    let aksi = format!("{path}/{mentor}/aksi");
    for body in [
        json!({ "aksi": "nonaktifkan_mentor", "alasan": "Uji" }),
        json!({ "aksi": "aktifkan_mentor" }),
    ] {
        let r = panggil(&d.pool, "POST", &aksi, &pic, Some(body)).await;
        assert_eq!(r.status, 200, "{}", r.json());
    }
    assert!(wajib(&d, "baru@alfa.test").await);
}

/// Migrasi menandai kata sandi mitra yang sudah ada (semuanya sementara), tetapi tidak menandai akun tanpa kata sandi.
#[sqlx::test(migrations = false)]
async fn migrasi_menandai_kata_sandi_mitra_yang_sudah_ada(pool: PgPool) {
    const BARU: i64 = 20261129000001;
    let migrasi = sqlx::migrate!();
    for m in migrasi.iter().filter(|m| m.version < BARU) {
        sqlx::raw_sql(&m.sql).execute(&pool).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO pengguna (tipe, nama, email, kata_sandi_hash) VALUES ('mitra', 'A', 'a@uji.test', 'x');
         INSERT INTO pengguna (tipe, nama, email) VALUES ('mitra', 'B', 'b@uji.test'), ('kampus', 'C', 'c@uji.test')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let baru = migrasi.iter().find(|m| m.version == BARU).unwrap();
    sqlx::raw_sql(&baru.sql).execute(&pool).await.unwrap();
    let ditandai: Vec<String> =
        sqlx::query_scalar("SELECT email FROM pengguna WHERE wajib_ganti_sandi ORDER BY email")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(ditandai, ["a@uji.test"]);
    // Akun kampus tidak pernah bisa ditandai.
    assert!(
        sqlx::query("UPDATE pengguna SET wajib_ganti_sandi = true WHERE tipe = 'kampus'")
            .execute(&pool)
            .await
            .is_err()
    );
    // Rollback (RUNBOOK §4) menjalankan versi lama di atas skema baru: ia menyimpan OTP login tanpa menyebut tujuan.
    let tujuan: String = sqlx::query_scalar(
        "INSERT INTO otp_login (pengguna_id, kode_hash)
         SELECT id, sha256('x') FROM pengguna WHERE email = 'a@uji.test' RETURNING tujuan",
    )
    .fetch_one(&pool)
    .await
    .expect("versi lama tetap bisa menerbitkan OTP login");
    assert_eq!(tujuan, "masuk");
}

// ============================================================ ganti sandi

#[sqlx::test]
async fn ganti_sandi_menjaga_sesi_ini_dan_mencabut_yang_lain(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let ini = masuk(&d, "pic@mitra.test", SANDI).await;
    let lain = masuk(&d, "pic@mitra.test", SANDI).await;
    // Login lain yang menunggu OTP.
    let menunggu = langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await.json();
    let kode = d.surat.kode("masuk").pop().unwrap();

    for (lama, baru, potongan) in [
        ("salah-sekali-123", SANDI_BARU, "Kata sandi lama salah"),
        (SANDI, "pendek-11-k", "minimal 12 karakter"),
        (SANDI, "PIC@mitra.test", "sama dengan email"),
        (SANDI, SANDI, "sama dengan kata sandi lama"),
        (SANDI, "123456789012", "terlalu umum"),
        (SANDI, "Password1234", "terlalu umum"),
        (SANDI, "immersion2026!", "terlalu umum"),
    ] {
        let r = ganti(&d, &ini, lama, baru).await;
        assert_eq!(r.status, 422, "{baru}");
        assert!(
            r.json()["pesan"].as_str().unwrap().contains(potongan),
            "{}",
            r.json()
        );
    }
    assert_eq!(ambil(&d, "/api/saya", &lain).await.status, 200);

    assert_eq!(ganti(&d, &ini, SANDI, SANDI_BARU).await.status, 204);
    assert_eq!(ambil(&d, "/api/saya", &ini).await.status, 200);
    assert_eq!(ambil(&d, "/api/saya", &lain).await.status, 401);
    assert_eq!(
        langkah_otp(&d, &menunggu["tantangan_id"], &kode)
            .await
            .status,
        401
    );
    assert_eq!(
        langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await.status,
        401
    );
    masuk(&d, "pic@mitra.test", SANDI_BARU).await;

    let audit = isi_audit_akun(&d).await;
    assert!(audit.contains("ganti_sandi_gagal") && audit.contains("ganti_sandi "));
    for rahasia in [
        SANDI,
        SANDI_BARU,
        "salah-sekali-123",
        "pic@mitra.test",
        kode.as_str(),
    ] {
        assert!(!audit.contains(rahasia), "audit memuat {rahasia}");
    }
}

#[sqlx::test]
async fn ganti_sandi_hanya_untuk_akun_mitra_berkata_sandi_yang_sudah_masuk(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, kampus) = pengguna_dengan_sesi(&d.pool, "staf@uji.test", "kampus", &[]).await;
    let (_, tanpa_sandi) = pengguna_dengan_sesi(&d.pool, "contoh@mitra.test", "mitra", &[]).await;
    for sesi in [&kampus, &tanpa_sandi] {
        assert_eq!(ganti(&d, sesi, SANDI, SANDI_BARU).await.status, 403);
    }
    let r = pos(
        &d,
        "/api/auth/mitra/sandi",
        None,
        IP,
        json!({ "sandi_lama": SANDI, "sandi_baru": SANDI_BARU }),
    )
    .await;
    assert_eq!(r.status, 401);
}

#[sqlx::test]
async fn tebakan_kata_sandi_lama_dari_sesi_ditahan(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let sesi = masuk(&d, "pic@mitra.test", SANDI).await;
    for ke in 1..=5 {
        let r = ganti(&d, &sesi, "salah-sekali-123", SANDI_BARU).await;
        assert_eq!(r.status, if ke < 5 { 422 } else { 429 }, "ke-{ke}");
    }
    // Tebakan yang benar pun ditahan, dan kata sandi tidak berubah.
    let r = ganti(&d, &sesi, SANDI, SANDI_BARU).await;
    assert_eq!(r.status, 429);
    assert_eq!(r.json()["kode"], "percobaan_ditahan");
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'ganti_sandi'"
        )
        .await,
        0
    );
}

/// Login yang sedang berjalan ketika kata sandi diganti tidak boleh menghasilkan OTP dari kata sandi lama.
#[sqlx::test]
async fn login_yang_berbalapan_dengan_ganti_sandi_tidak_mendapat_otp(pool: PgPool) {
    let d = dunia(pool).await;
    let id = akun(&d, "pic@mitra.test", false).await;
    let mut tx = d.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM pengguna WHERE id = $1 FOR NO KEY UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let r = d.r.clone();
    let login = tokio::spawn(async move {
        kirim(
            &r,
            permintaan(
                "POST",
                "/api/auth/mitra/masuk",
                None,
                IP,
                Some(json!({ "email": "pic@mitra.test", "kata_sandi": SANDI })),
            ),
        )
        .await
    });
    // Tunggu sampai login sudah memeriksa kata sandi lama dan menunggu kunci akun.
    tunggu(
        &d,
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'",
        1,
    )
    .await;
    sqlx::query("UPDATE pengguna SET kata_sandi_hash = $2 WHERE id = $1")
        .bind(id)
        .bind(hash_murah(SANDI_BARU))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(login.await.unwrap().status, 401);
    assert_eq!(hitung(&d, "SELECT count(*) FROM otp_login").await, 0);
    assert!(d.surat.kode("masuk").is_empty());
}

// ============================================================ lupa dan reset

#[sqlx::test]
async fn lupa_sandi_menjawab_sama_untuk_email_terdaftar_dan_tidak(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    akun(&d, "nonaktif@mitra.test", false).await;
    sqlx::query("UPDATE pengguna SET aktif = false WHERE email = 'nonaktif@mitra.test'")
        .execute(&d.pool)
        .await
        .unwrap();
    pengguna_dengan_sesi(&d.pool, "dosen@kampus.test", "kampus", &[]).await;
    pengguna_dengan_sesi(&d.pool, "contoh@mitra.test", "mitra", &[]).await;

    let emails = [
        "tidak@ada.test",
        "nonaktif@mitra.test",
        "dosen@kampus.test",
        "contoh@mitra.test",
        "PIC@mitra.test",
    ];
    let mut jawaban = Vec::new();
    for email in emails {
        let r = pos(
            &d,
            "/api/auth/mitra/lupa-sandi",
            None,
            IP,
            json!({ "email": email }),
        )
        .await;
        let j = r.json();
        let kunci: Vec<&String> = j.as_object().unwrap().keys().collect();
        assert!(j["tantangan_id"].as_str().unwrap().parse::<Uuid>().is_ok());
        jawaban.push((
            r.status.as_u16(),
            format!("{kunci:?}"),
            j["berlaku_detik"].clone(),
        ));
    }
    assert!(jawaban.iter().all(|j| *j == jawaban[0]), "{jawaban:?}");
    assert_eq!(jawaban[0].0, 202);

    // Hanya akun mitra aktif berkata sandi yang dikirimi kode.
    tunggu(&d, SQL_DIKIRIM, 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let terkirim = d.surat.isi.lock().unwrap().clone();
    assert_eq!(terkirim.len(), 1);
    assert_eq!(terkirim[0].1, "pic@mitra.test");
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'minta_reset_sandi'"
        )
        .await,
        5
    );
    let audit = isi_audit_akun(&d).await;
    for rahasia in ["tidak@ada.test", "pic@mitra.test", terkirim[0].2.as_str()] {
        assert!(!audit.contains(rahasia), "audit memuat {rahasia}");
    }
}

#[sqlx::test]
async fn tebakan_reset_diperlakukan_sama_untuk_email_terdaftar_dan_tidak(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let (tantangan, kode) = minta_reset(&d, "pic@mitra.test", IP).await;
    let acak = json!(Uuid::new_v4());

    let mut urutan = Vec::new();
    for (email, id, ip) in [
        ("pic@mitra.test", &tantangan, "203.0.113.21"),
        ("tidak@ada.test", &acak, "203.0.113.22"),
    ] {
        let mut hasil = Vec::new();
        for _ in 0..6 {
            let r = reset(&d, email, id, &kode_lain(&kode), SANDI_BARU, ip).await;
            hasil.push((
                r.status.as_u16(),
                r.json()["kode"].clone(),
                r.header("retry-after").is_some(),
            ));
        }
        urutan.push(hasil);
    }
    assert_eq!(urutan[0], urutan[1]);
    let status: Vec<u16> = urutan[0].iter().map(|h| h.0).collect();
    assert_eq!(status, [401, 401, 401, 401, 429, 429]);
}

#[sqlx::test]
async fn otp_login_dan_otp_reset_tidak_saling_menggantikan(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let masuk_id =
        langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await.json()["tantangan_id"].clone();
    let masuk_kode = d.surat.kode("masuk").pop().unwrap();
    // Permintaan reset (oleh siapa pun) tidak membatalkan OTP login yang sedang dipakai.
    let (reset_id, reset_kode) = minta_reset(&d, "pic@mitra.test", "203.0.113.30").await;

    let r = reset(&d, "pic@mitra.test", &masuk_id, &masuk_kode, SANDI_BARU, IP).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.json()["kode"], "otp_salah");
    assert_eq!(langkah_otp(&d, &reset_id, &reset_kode).await.status, 401);

    // Keduanya masih berlaku untuk tujuannya sendiri.
    assert_eq!(langkah_otp(&d, &masuk_id, &masuk_kode).await.status, 200);
    // Login baru juga tidak membatalkan kode reset.
    masuk(&d, "pic@mitra.test", SANDI).await;
    let r = reset(&d, "pic@mitra.test", &reset_id, &reset_kode, SANDI_BARU, IP).await;
    assert_eq!(r.status, 204, "{:?}", String::from_utf8_lossy(&r.body));
}

#[sqlx::test]
async fn reset_mencabut_semua_sesi_dan_otp_serta_melepas_jeda(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", true).await;
    let satu = masuk(&d, "pic@mitra.test", SANDI).await;
    let dua = masuk(&d, "pic@mitra.test", SANDI).await;
    let menunggu = langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await.json();
    let kode_masuk = d.surat.kode("masuk").pop().unwrap();
    // Pemilik yang lupa kata sandi biasanya sudah tertahan di jaringannya.
    let kantor = "203.0.113.40";
    for _ in 0..5 {
        langkah_sandi(&d, "pic@mitra.test", "salah-sekali-123", kantor).await;
    }
    assert_eq!(
        langkah_sandi(&d, "pic@mitra.test", SANDI, kantor)
            .await
            .status,
        429
    );
    let (pertama, kode_pertama) = minta_reset(&d, "pic@mitra.test", IP).await;
    let (kedua, kode_kedua) = minta_reset(&d, "pic@mitra.test", IP).await;

    // Sama dengan kata sandi lama: ditolak, dan kodenya masih bisa dipakai.
    let r = reset(&d, "pic@mitra.test", &pertama, &kode_pertama, SANDI, IP).await;
    assert_eq!(r.status, 422);
    let r = reset(&d, "pic@mitra.test", &pertama, &kode_pertama, "pendek", IP).await;
    assert_eq!(r.status, 422);
    // Kata sandi umum ditolak juga saat reset, tanpa memakan kodenya.
    let r = reset(
        &d,
        "pic@mitra.test",
        &pertama,
        &kode_pertama,
        "123456789012",
        IP,
    )
    .await;
    assert_eq!(r.status, 422);
    assert!(
        r.json()["pesan"].as_str().unwrap().contains("terlalu umum"),
        "{}",
        r.json()
    );
    // Email orang lain dengan kode yang benar ditolak.
    let r = reset(
        &d,
        "lain@mitra.test",
        &pertama,
        &kode_pertama,
        SANDI_BARU,
        IP,
    )
    .await;
    assert_eq!(r.status, 401);

    let r = reset(
        &d,
        "pic@mitra.test",
        &pertama,
        &kode_pertama,
        SANDI_BARU,
        IP,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", String::from_utf8_lossy(&r.body));
    assert!(
        r.headers.get("set-cookie").is_none(),
        "reset tidak membuat sesi"
    );
    assert!(!wajib(&d, "pic@mitra.test").await);
    for sesi in [&satu, &dua] {
        assert_eq!(ambil(&d, "/api/saya", sesi).await.status, 401);
    }
    assert_eq!(
        langkah_otp(&d, &menunggu["tantangan_id"], &kode_masuk)
            .await
            .status,
        401
    );
    for (id, kode) in [(&pertama, &kode_pertama), (&kedua, &kode_kedua)] {
        let r = reset(&d, "pic@mitra.test", id, kode, "kata sandi ketiga ya", IP).await;
        assert_eq!(r.status, 401);
    }
    // Jeda di semua IP dilepas; kata sandi baru berlaku.
    assert_eq!(
        langkah_sandi(&d, "pic@mitra.test", SANDI_BARU, kantor)
            .await
            .status,
        200
    );

    let (pelaku, jumlah): (Option<Uuid>, i64) = sqlx::query_as(
        "SELECT (array_agg(pelaku_id))[1], count(*) FROM jejak_audit WHERE aksi = 'reset_sandi'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((pelaku, jumlah), (None, 1));
    let audit = isi_audit_akun(&d).await;
    assert!(audit.contains("reset_sandi_gagal"));
    for rahasia in [SANDI, SANDI_BARU, kode_pertama.as_str(), "pic@mitra.test"] {
        assert!(!audit.contains(rahasia), "audit memuat {rahasia}");
    }
}

#[sqlx::test]
async fn satu_kode_reset_hanya_boleh_ditebak_lima_kali(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let (id, kode) = minta_reset(&d, "pic@mitra.test", IP).await;
    // Dari lima IP berbeda, sehingga jeda per IP tidak ikut menahan.
    for n in 1..=5 {
        let ip = format!("198.51.100.{n}");
        let r = reset(
            &d,
            "pic@mitra.test",
            &id,
            &kode_lain(&kode),
            SANDI_BARU,
            &ip,
        )
        .await;
        assert_eq!(r.status, 401);
    }
    let r = reset(&d, "pic@mitra.test", &id, &kode, SANDI_BARU, "198.51.100.9").await;
    assert_eq!(r.status, 401);
}

#[sqlx::test]
async fn jatah_reset_terpisah_dari_jatah_login(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    let (pertama, kode_pertama) = minta_reset(&d, "pic@mitra.test", IP).await;
    for _ in 0..9 {
        minta_reset(&d, "pic@mitra.test", IP).await;
    }
    // Ke-11: jawaban tetap sama, tetapi tidak ada email.
    let r = pos(
        &d,
        "/api/auth/mitra/lupa-sandi",
        None,
        IP,
        json!({ "email": "pic@mitra.test" }),
    )
    .await;
    assert_eq!(r.status, 202);
    tunggu(
        &d,
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'otp_dibatasi'",
        1,
    )
    .await;
    assert_eq!(d.surat.kode("reset").len(), 10);

    // Jatah login utuh: sepuluh OTP login masih bisa diminta, yang kesebelas ditolak.
    for ke in 1..=10 {
        let r = langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await;
        assert_eq!(r.status, 200, "login ke-{ke}: {}", r.json());
    }
    let r = langkah_sandi(&d, "pic@mitra.test", SANDI, IP).await;
    assert_eq!(r.json()["kode"], "otp_terlalu_sering");
    // Kode reset pertama tidak dihanguskan oleh permintaan-permintaan sesudahnya.
    let r = reset(
        &d,
        "pic@mitra.test",
        &pertama,
        &kode_pertama,
        SANDI_BARU,
        IP,
    )
    .await;
    assert_eq!(r.status, 204);
}

#[sqlx::test]
async fn kode_reset_yang_gagal_dikirim_tidak_memakan_jatah(pool: PgPool) {
    let d = dunia(pool).await;
    akun(&d, "pic@mitra.test", false).await;
    d.surat.reset_gagal.store(true, Ordering::SeqCst);
    let r = pos(
        &d,
        "/api/auth/mitra/lupa-sandi",
        None,
        IP,
        json!({ "email": "pic@mitra.test" }),
    )
    .await;
    assert_eq!(r.status, 202);
    tunggu(&d, SQL_DIKIRIM, 1).await;
    tunggu(
        &d,
        "SELECT (count(*) = 0)::int::bigint FROM otp_login WHERE tujuan = 'reset'",
        1,
    )
    .await;
}

#[sqlx::test]
async fn lupa_sandi_503_bila_email_belum_dikonfigurasi(pool: PgPool) {
    // Production tanpa SMTP; SSO dan S3 wajib diisi di mode itu.
    let r = bangun_router(status(
        &pool,
        &[
            ("APP_ENV", "production"),
            ("OIDC_ISSUER", "https://sso.contoh.test"),
            ("OIDC_CLIENT_ID", "portal"),
            ("OIDC_CLIENT_SECRET", "rahasia-uji"),
            (
                "OIDC_REDIRECT_URL",
                "https://portal.contoh.test/api/auth/oidc/callback",
            ),
            ("S3_ENDPOINT", "http://127.0.0.1:9000"),
            ("S3_BUCKET", "uji"),
            ("S3_ACCESS_KEY", "kunci-uji"),
            ("S3_SECRET_KEY", "rahasia-uji"),
        ],
    ));
    let res = kirim(
        &r,
        permintaan(
            "POST",
            "/api/auth/mitra/lupa-sandi",
            None,
            IP,
            Some(json!({ "email": "pic@mitra.test" })),
        ),
    )
    .await;
    assert_eq!(res.status, 503);
}
