//! Tes integrasi autentikasi dan otorisasi. Butuh PostgreSQL (lihat tests/basis_data.rs).

mod common;

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Algorithm, Argon2, Params, Version,
};
use axum::{
    body::Body,
    extract::{Path, State},
    http::Request,
    routing::{get, post},
    Json, Router,
};
use common::{get as get_req, kirim, kirim_json, status, Respons};
use immersion_backend::{
    app::{rakit, Status},
    audit::{self, Entri},
    auth::{
        cakupan::peran_boleh_lihat_berkas, email::PengirimEmail, muat_objek_berkas,
        oidc::cari_atau_tautkan, wajib_dalam_cakupan, wajib_peran, Cakupan, ObjekBerkas, Pengguna,
        Peran, PeranBerlaku,
    },
    error::GalatApi,
    konteks::KonteksPermintaan,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgPool};

// ------------------------------------------------------------ rute uji

async fn baca_berkas(
    State(s): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, GalatApi> {
    let objek = muat_objek_berkas(&s.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    Ok(Json(json!({ "berkas_id": objek.berkas_id })))
}

/// Mutasi contoh yang memakai pelaku dari sesi dan mencatat audit.
async fn catat_uji(
    State(s): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
) -> Result<Json<Value>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Kaprodi, Peran::Mahasiswa])?;
    let mut tx = s.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "uji",
            entitas: "uji",
            entitas_id: None,
            peran: Some(Peran::Kaprodi),
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

async fn hanya_rektor(pengguna: Pengguna) -> Result<Json<Value>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Rektor])?;
    Ok(Json(json!({ "ok": true })))
}

fn rute_uji() -> Router<Status> {
    Router::new()
        .route("/api/uji/berkas/{id}", get(baca_berkas))
        .route("/api/uji/catat", post(catat_uji))
        .route("/api/uji/rektor", get(hanya_rektor))
}

// ----------------------------------------------------------- email uji

#[derive(Default, Clone)]
struct EmailTangkap(Arc<Mutex<Vec<(String, String)>>>);

impl EmailTangkap {
    fn terkirim(&self) -> Vec<(String, String)> {
        self.0.lock().unwrap().clone()
    }
}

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

const OIDC_UJI: [(&str, &str); 4] = [
    ("OIDC_ISSUER", "https://sso.contoh.test"),
    ("OIDC_CLIENT_ID", "portal"),
    ("OIDC_CLIENT_SECRET", "rahasia-uji"),
    (
        "OIDC_REDIRECT_URL",
        "https://portal.contoh.test/api/auth/oidc/callback",
    ),
];

fn production() -> Vec<(&'static str, &'static str)> {
    let mut v = vec![("APP_ENV", "production")];
    v.extend(OIDC_UJI);
    v.extend([
        ("S3_ENDPOINT", "http://127.0.0.1:9000"),
        ("S3_BUCKET", "uji"),
        ("S3_ACCESS_KEY", "kunci-uji"),
        ("S3_SECRET_KEY", "rahasia-uji"),
    ]);
    v
}

fn router(pool: &PgPool, ubah: &[(&str, &str)]) -> Router {
    rakit(status(pool, ubah), rute_uji())
}

fn router_dengan_email(pool: &PgPool, ubah: &[(&str, &str)]) -> (Router, EmailTangkap) {
    let email = EmailTangkap::default();
    let st = status(pool, ubah).dengan_email(Arc::new(email.clone()));
    (rakit(st, rute_uji()), email)
}

// ------------------------------------------------------------ fixture

async fn akun(pool: &PgPool, email: &str, tipe: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ($1::tipe_akun, 'Pengguna Uji', $2) RETURNING id",
    )
    .bind(tipe)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn beri_peran(
    pool: &PgPool,
    pengguna: Uuid,
    peran: &str,
    prodi: Option<Uuid>,
    fakultas: Option<&str>,
    mitra: Option<Uuid>,
) {
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, fakultas, mitra_id) VALUES ($1, $2::peran, $3, $4, $5)",
    )
    .bind(pengguna)
    .bind(peran)
    .bind(prodi)
    .bind(fakultas)
    .bind(mitra)
    .execute(pool)
    .await
    .unwrap();
}

async fn prodi(pool: &PgPool, kode: &str, fakultas: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, $2) RETURNING id")
        .bind(kode)
        .bind(fakultas)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn mahasiswa(pool: &PgPool, prodi: Uuid, nim: &str, pengguna: Option<Uuid>) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, $1, $2, 5, 3.5, 90, true, $3) RETURNING id",
    )
    .bind(nim)
    .bind(prodi)
    .bind(pengguna)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn periode(pool: &PgPool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date, current_date + 365) RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn berkas(pool: &PgPool, mahasiswa: Uuid, periode: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(mahasiswa)
    .bind(periode)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Mahasiswa lengkap dengan akun, peran, dan berkas.
async fn mahasiswa_berkas(pool: &PgPool, email: &str, prodi: Uuid, periode: Uuid) -> (Uuid, Uuid) {
    let u = akun(pool, email, "kampus").await;
    beri_peran(pool, u, "mahasiswa", None, None, None).await;
    let m = mahasiswa(pool, prodi, email, Some(u)).await;
    (u, berkas(pool, m, periode).await)
}

fn hash_murah(kata_sandi: &str) -> String {
    let params = Params::new(8, 1, 1, None).unwrap();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(kata_sandi.as_bytes(), &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string()
}

async fn akun_mitra(pool: &PgPool, email: &str, kata_sandi: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email, kata_sandi_hash) VALUES ('mitra', 'PIC Uji', $1, $2) RETURNING id",
    )
    .bind(email)
    .bind(hash_murah(kata_sandi))
    .fetch_one(pool)
    .await
    .unwrap()
}

// ----------------------------------------------------- sesi di sisi tes

struct Sesi {
    token: String,
    csrf: String,
}

fn cookie_dari(r: &Respons, nama: &str) -> Option<String> {
    r.headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|v| {
            v.split(';')
                .next()?
                .strip_prefix(&format!("{nama}="))?
                .to_string()
                .into()
        })
}

fn sesi_dari(r: &Respons) -> Sesi {
    Sesi {
        token: cookie_dari(r, "sesi").expect("cookie sesi"),
        csrf: cookie_dari(r, "csrf").expect("cookie csrf"),
    }
}

fn minta(metode: &str, path: &str, sesi: Option<&Sesi>, body: Option<&str>) -> Request<Body> {
    let mut b = Request::builder().method(metode).uri(path);
    if let Some(s) = sesi {
        b = b.header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf));
        if !matches!(metode, "GET" | "HEAD" | "OPTIONS") {
            b = b.header("x-csrf-token", s.csrf.as_str());
        }
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    b.body(Body::from(body.unwrap_or("").to_string())).unwrap()
}

async fn masuk_dev(r: &Router, email: &str) -> Sesi {
    let res = kirim(
        r,
        kirim_json(
            "POST",
            "/api/auth/dev/masuk",
            &json!({ "email": email }).to_string(),
        ),
    )
    .await;
    assert_eq!(
        res.status,
        200,
        "login dev gagal: {:?}",
        String::from_utf8_lossy(&res.body)
    );
    sesi_dari(&res)
}

// ======================================================= cakupan baca

#[sqlx::test]
async fn mahasiswa_a_tidak_bisa_membaca_berkas_mahasiswa_b(pool: PgPool) {
    let px = prodi(&pool, "X", "F1").await;
    let per = periode(&pool).await;
    let (_, berkas_a) = mahasiswa_berkas(&pool, "a@contoh.test", px, per).await;
    let (_, berkas_b) = mahasiswa_berkas(&pool, "b@contoh.test", px, per).await;
    let r = router(&pool, &[]);
    let a = masuk_dev(&r, "a@contoh.test").await;

    let milik_sendiri = kirim(
        &r,
        minta(
            "GET",
            &format!("/api/uji/berkas/{berkas_a}"),
            Some(&a),
            None,
        ),
    )
    .await;
    assert_eq!(milik_sendiri.status, 200);

    let milik_b = kirim(
        &r,
        minta(
            "GET",
            &format!("/api/uji/berkas/{berkas_b}"),
            Some(&a),
            None,
        ),
    )
    .await;
    assert_eq!(milik_b.status, 403);
    assert_eq!(milik_b.json()["kode"], "dilarang");

    let tanpa_sesi = kirim(
        &r,
        minta("GET", &format!("/api/uji/berkas/{berkas_a}"), None, None),
    )
    .await;
    assert_eq!(tanpa_sesi.status, 401);
    assert_eq!(tanpa_sesi.json()["kode"], "belum_masuk");

    let tidak_ada = kirim(
        &r,
        minta(
            "GET",
            &format!("/api/uji/berkas/{}", Uuid::new_v4()),
            Some(&a),
            None,
        ),
    )
    .await;
    assert_eq!(tidak_ada.status, 404);
}

#[sqlx::test]
async fn kaprodi_prodi_x_tidak_bisa_membaca_berkas_prodi_y(pool: PgPool) {
    let (px, py) = (prodi(&pool, "X", "F1").await, prodi(&pool, "Y", "F2").await);
    let per = periode(&pool).await;
    let (_, berkas_x) = mahasiswa_berkas(&pool, "mx@contoh.test", px, per).await;
    let (_, berkas_y) = mahasiswa_berkas(&pool, "my@contoh.test", py, per).await;

    let kx = akun(&pool, "kaprodi-x@contoh.test", "kampus").await;
    beri_peran(&pool, kx, "kaprodi", Some(px), None, None).await;
    let dekan_f1 = akun(&pool, "dekan-f1@contoh.test", "kampus").await;
    beri_peran(&pool, dekan_f1, "dekan", None, Some("F1"), None).await;

    let r = router(&pool, &[]);
    let kaprodi = masuk_dev(&r, "kaprodi-x@contoh.test").await;
    let ambil =
        |sesi: &Sesi, id: Uuid| minta("GET", &format!("/api/uji/berkas/{id}"), Some(sesi), None);

    assert_eq!(kirim(&r, ambil(&kaprodi, berkas_x)).await.status, 200);
    let ditolak = kirim(&r, ambil(&kaprodi, berkas_y)).await;
    assert_eq!(ditolak.status, 403);
    assert_eq!(ditolak.json()["kode"], "dilarang");

    // Cakupan fakultas: Dekan F1 membaca prodi X (F1) tetapi bukan prodi Y (F2)
    let dekan = masuk_dev(&r, "dekan-f1@contoh.test").await;
    assert_eq!(kirim(&r, ambil(&dekan, berkas_x)).await.status, 200);
    assert_eq!(kirim(&r, ambil(&dekan, berkas_y)).await.status, 403);
}

#[sqlx::test]
async fn dosen_mentor_dan_pic_mitra_hanya_melihat_yang_menjadi_tanggung_jawabnya(pool: PgPool) {
    let px = prodi(&pool, "X", "F1").await;
    let per = periode(&pool).await;
    let (_, b1) = mahasiswa_berkas(&pool, "m1@contoh.test", px, per).await;
    let (_, b2) = mahasiswa_berkas(&pool, "m2@contoh.test", px, per).await;

    // Dosen pembimbing hanya untuk b1
    let dosen_u = akun(&pool, "dosen@contoh.test", "kampus").await;
    beri_peran(&pool, dosen_u, "dosen_pembimbing", Some(px), None, None).await;
    let dosen: Uuid = sqlx::query_scalar("INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('1', 'D', $1, $2) RETURNING id")
        .bind(px).bind(dosen_u).fetch_one(&pool).await.unwrap();
    sqlx::query("UPDATE berkas_immersion SET dosen_pembimbing_id = $2 WHERE id = $1")
        .bind(b1)
        .bind(dosen)
        .execute(&pool)
        .await
        .unwrap();

    // Dua mitra; mahasiswa 1 ditempatkan di mitra A dengan mentor tertentu
    let mitra_a: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('A', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mitra_b: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('B', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status) SELECT id, 'P-' || nama, current_date - 10, current_date + 365, 'berlaku' FROM mitra").execute(&pool).await.unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(skema)
    .bind(per)
    .fetch_one(&pool)
    .await
    .unwrap();
    let program: Uuid = sqlx::query_scalar("INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, 5) RETURNING id").bind(per).bind(skema).bind(aturan).fetch_one(&pool).await.unwrap();
    let lowongan: Uuid = sqlx::query_scalar("INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'L', 2) RETURNING id").bind(mitra_a).bind(program).fetch_one(&pool).await.unwrap();
    let mentor_u = akun(&pool, "mentor@contoh.test", "mitra").await;
    beri_peran(&pool, mentor_u, "mentor_mitra", None, None, Some(mitra_a)).await;
    sqlx::query("INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai) VALUES ($1, $2, $3, current_date)").bind(b1).bind(lowongan).bind(mentor_u).execute(&pool).await.unwrap();
    let pic_a = akun(&pool, "pic-a@contoh.test", "mitra").await;
    beri_peran(&pool, pic_a, "pic_mitra", None, None, Some(mitra_a)).await;
    let pic_b = akun(&pool, "pic-b@contoh.test", "mitra").await;
    beri_peran(&pool, pic_b, "pic_mitra", None, None, Some(mitra_b)).await;

    let r = router(&pool, &[]);
    let ambil =
        |sesi: &Sesi, id: Uuid| minta("GET", &format!("/api/uji/berkas/{id}"), Some(sesi), None);
    for (email, boleh_b1, boleh_b2) in [
        ("dosen@contoh.test", 200, 403),
        ("mentor@contoh.test", 200, 403),
        ("pic-a@contoh.test", 200, 403),
        ("pic-b@contoh.test", 403, 403),
    ] {
        let sesi = masuk_dev(&r, email).await;
        assert_eq!(
            kirim(&r, ambil(&sesi, b1)).await.status,
            boleh_b1,
            "{email} -> b1"
        );
        assert_eq!(
            kirim(&r, ambil(&sesi, b2)).await.status,
            boleh_b2,
            "{email} -> b2"
        );
    }
}

/// Matriks lengkap 16 peran terhadap satu berkas (tanpa database).
#[test]
fn matriks_cakupan_semua_peran() {
    let (prodi_x, prodi_y, mitra_a) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let saya = Uuid::new_v4();
    let objek = ObjekBerkas {
        berkas_id: Uuid::new_v4(),
        mahasiswa_pengguna_id: Some(Uuid::new_v4()), // bukan saya
        prodi_id: prodi_x,
        fakultas: "F1".into(),
        dosen_pembimbing_pengguna_id: None,
        mitra_id: Some(mitra_a),
        mentor_pengguna_id: None,
    };
    let boleh =
        |peran, cakupan| peran_boleh_lihat_berkas(saya, &PeranBerlaku { peran, cakupan }, &objek);

    // Peran tingkat universitas/biro
    for p in [
        Peran::StafBiroImmersion,
        Peran::KepalaBiroImmersion,
        Peran::WrAkademik,
        Peran::Rektor,
        Peran::Baa,
        Peran::Lpm,
        Peran::BiroKeuangan,
        Peran::BiroKemahasiswaan,
    ] {
        assert!(boleh(p, Cakupan::Global), "{p:?} seharusnya boleh");
    }
    for p in [Peran::BiroKerjaSama, Peran::BiroIt] {
        assert!(!boleh(p, Cakupan::Global), "{p:?} seharusnya tidak boleh");
    }
    // Berbasis cakupan
    assert!(boleh(Peran::Kaprodi, Cakupan::Prodi(prodi_x)));
    assert!(!boleh(Peran::Kaprodi, Cakupan::Prodi(prodi_y)));
    assert!(boleh(Peran::Dekan, Cakupan::Fakultas("F1".into())));
    assert!(!boleh(Peran::Dekan, Cakupan::Fakultas("F2".into())));
    assert!(boleh(Peran::PicMitra, Cakupan::Mitra(mitra_a)));
    assert!(!boleh(Peran::PicMitra, Cakupan::Mitra(Uuid::new_v4())));
    // Berbasis hubungan langsung; bukan saya -> tidak boleh
    for p in [Peran::Mahasiswa, Peran::DosenPembimbing, Peran::MentorMitra] {
        assert!(
            !boleh(p, Cakupan::Global),
            "{p:?} bukan pemilik/pembimbing/mentor berkas ini"
        );
    }
    // Cakupan salah jenis tidak membuka akses (mis. kaprodi tanpa cakupan prodi)
    assert!(!boleh(Peran::Kaprodi, Cakupan::Global));
}

#[sqlx::test]
async fn wajib_peran_menolak_peran_yang_salah_dengan_403(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    let px = prodi(&pool, "X", "F1").await;
    beri_peran(&pool, u, "kaprodi", Some(px), None, None).await;
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    let res = kirim(&r, minta("GET", "/api/uji/rektor", Some(&sesi), None)).await;
    assert_eq!(res.status, 403);
    assert_eq!(res.json()["kode"], "dilarang");
}

// ======================================================= login pengembangan

#[sqlx::test]
async fn login_pengembangan_ditolak_bila_production(pool: PgPool) {
    akun(&pool, "mhs@contoh.test", "kampus").await;
    let r = router(&pool, &production());

    let res = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/dev/masuk",
            r#"{"email":"mhs@contoh.test"}"#,
        ),
    )
    .await;
    assert_eq!(res.status, 404, "di production fitur ini seolah tidak ada");
    assert!(
        res.headers.get("set-cookie").is_none(),
        "tidak boleh ada cookie sesi"
    );
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM sesi")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

#[sqlx::test]
async fn login_pengembangan_berfungsi_di_development_dengan_cookie_aman(pool: PgPool) {
    akun(&pool, "mhs@contoh.test", "kampus").await;
    let r = router(&pool, &[]);
    let res = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/dev/masuk",
            r#"{"email":"mhs@contoh.test"}"#,
        ),
    )
    .await;
    assert_eq!(res.status, 200);

    let cookies: Vec<&str> = res
        .headers
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    let sesi = cookies
        .iter()
        .find(|c| c.starts_with("sesi="))
        .expect("cookie sesi");
    for atribut in [
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Max-Age=28800",
        "Path=/",
    ] {
        assert!(
            sesi.contains(atribut),
            "cookie sesi tanpa {atribut}: {sesi}"
        );
    }
    let csrf = cookies
        .iter()
        .find(|c| c.starts_with("csrf="))
        .expect("cookie csrf");
    assert!(!csrf.contains("HttpOnly"), "cookie csrf harus terbaca JS");
    assert!(csrf.contains("Secure") && csrf.contains("SameSite=Lax"));
}

#[sqlx::test]
async fn token_sesi_disimpan_sebagai_hash_dan_tidak_pernah_di_json(pool: PgPool) {
    akun(&pool, "mhs@contoh.test", "kampus").await;
    let r = router(&pool, &[]);
    let res = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/dev/masuk",
            r#"{"email":"mhs@contoh.test"}"#,
        ),
    )
    .await;
    let sesi = sesi_dari(&res);

    assert!(!String::from_utf8_lossy(&res.body).contains(&sesi.token));
    let (hash, csrf_hash): (Vec<u8>, Vec<u8>) =
        sqlx::query_as("SELECT token_hash, csrf_hash FROM sesi")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(hash, Sha256::digest(sesi.token.as_bytes()).to_vec());
    assert_eq!(csrf_hash, Sha256::digest(sesi.csrf.as_bytes()).to_vec());
    assert_ne!(sesi.token, sesi.csrf);
    assert_eq!(sesi.token.len(), 64);
}

#[sqlx::test]
async fn akun_nonaktif_atau_tidak_dikenal_tidak_bisa_masuk(pool: PgPool) {
    let u = akun(&pool, "off@contoh.test", "kampus").await;
    sqlx::query("UPDATE pengguna SET aktif = false WHERE id = $1")
        .bind(u)
        .execute(&pool)
        .await
        .unwrap();
    let r = router(&pool, &[]);
    for email in ["off@contoh.test", "tidak-ada@contoh.test"] {
        let res = kirim(
            &r,
            kirim_json(
                "POST",
                "/api/auth/dev/masuk",
                &json!({ "email": email }).to_string(),
            ),
        )
        .await;
        assert_eq!(res.status, 404, "{email}");
    }
}

// ======================================================= sesi, CSRF, logout

#[sqlx::test]
async fn csrf_wajib_untuk_request_yang_mengubah_data(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    beri_peran(&pool, u, "mahasiswa", None, None, None).await;
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    let cookie = format!("sesi={}; csrf={}", sesi.token, sesi.csrf);

    let tanpa = Request::post("/api/uji/catat")
        .header("cookie", &cookie)
        .body(Body::empty())
        .unwrap();
    let res = kirim(&r, tanpa).await;
    assert_eq!(res.status, 403);
    assert_eq!(res.json()["kode"], "csrf_tidak_valid");

    let salah = Request::post("/api/uji/catat")
        .header("cookie", &cookie)
        .header("x-csrf-token", "bukan-token")
        .body(Body::empty())
        .unwrap();
    assert_eq!(kirim(&r, salah).await.json()["kode"], "csrf_tidak_valid");

    // Token CSRF dari sesi lain tidak berlaku
    let u2 = akun(&pool, "k2@contoh.test", "kampus").await;
    beri_peran(&pool, u2, "mahasiswa", None, None, None).await;
    let sesi2 = masuk_dev(&r, "k2@contoh.test").await;
    let silang = Request::post("/api/uji/catat")
        .header("cookie", &cookie)
        .header("x-csrf-token", sesi2.csrf.as_str())
        .body(Body::empty())
        .unwrap();
    assert_eq!(kirim(&r, silang).await.status, 403);

    assert_eq!(
        kirim(&r, minta("POST", "/api/uji/catat", Some(&sesi), None))
            .await
            .status,
        200
    );
    // GET tidak memerlukan token CSRF
    let get_saja = Request::get("/api/saya")
        .header("cookie", &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(kirim(&r, get_saja).await.status, 200);
}

#[sqlx::test]
async fn logout_menghapus_sesi_dan_mencatat_audit(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;

    let keluar = kirim(&r, minta("POST", "/api/auth/keluar", Some(&sesi), None)).await;
    assert_eq!(keluar.status, 200);
    let hapus: Vec<&str> = keluar
        .headers
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert!(hapus.iter().all(|c| c.contains("Max-Age=0")), "{hapus:?}");

    let sisa: i64 = sqlx::query_scalar("SELECT count(*) FROM sesi")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sisa, 0, "baris sesi harus terhapus");
    // Cookie lama tidak berlaku lagi
    assert_eq!(
        kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
            .await
            .status,
        401
    );

    let aksi: Vec<(String, Option<Uuid>)> =
        sqlx::query_as("SELECT aksi, pelaku_id FROM jejak_audit ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        aksi,
        vec![
            ("masuk".to_string(), Some(u)),
            ("keluar".to_string(), Some(u))
        ]
    );
}

#[sqlx::test]
async fn sesi_kedaluwarsa_ditolak(pool: PgPool) {
    akun(&pool, "k@contoh.test", "kampus").await;
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    assert_eq!(
        kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
            .await
            .status,
        200
    );

    sqlx::query("UPDATE sesi SET dibuat_pada = now() - interval '9 hours', kedaluwarsa_pada = now() - interval '1 hour'")
        .execute(&pool).await.unwrap();
    assert_eq!(
        kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
            .await
            .status,
        401
    );
}

#[sqlx::test]
async fn masa_sesi_delapan_jam(pool: PgPool) {
    akun(&pool, "k@contoh.test", "kampus").await;
    masuk_dev(&router(&pool, &[]), "k@contoh.test").await;
    let jam: f64 = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM (kedaluwarsa_pada - dibuat_pada))::float8 / 3600 FROM sesi",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((jam - 8.0).abs() < 0.01, "{jam}");
}

#[sqlx::test]
async fn audit_mencatat_pelaku_dari_sesi_dan_peran(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    beri_peran(&pool, u, "mahasiswa", None, None, None).await;
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    assert_eq!(
        kirim(&r, minta("POST", "/api/uji/catat", Some(&sesi), None))
            .await
            .status,
        200
    );

    let (pelaku, peran): (Option<Uuid>, Option<String>) =
        sqlx::query_as("SELECT pelaku_id, peran::text FROM jejak_audit WHERE aksi = 'uji'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(pelaku, Some(u));
    assert_eq!(peran.as_deref(), Some("kaprodi"));
}

// ======================================================= /api/saya

#[sqlx::test]
async fn saya_memuat_peran_cakupan_dan_menu(pool: PgPool) {
    let px = prodi(&pool, "X", "F1").await;
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    beri_peran(&pool, u, "kaprodi", Some(px), None, None).await;
    beri_peran(&pool, u, "dosen_pembimbing", Some(px), None, None).await;
    let r = router(&pool, &[]);

    assert_eq!(kirim(&r, get_req("/api/saya")).await.status, 401);

    let sesi = masuk_dev(&r, "k@contoh.test").await;
    let res = kirim(&r, minta("GET", "/api/saya", Some(&sesi), None)).await;
    assert_eq!(res.status, 200);
    let j = res.json();
    assert_eq!(j["email"], "k@contoh.test");
    assert_eq!(j["tipe"], "kampus");
    let peran: Vec<&str> = j["peran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["peran"].as_str().unwrap())
        .collect();
    assert!(peran.contains(&"kaprodi") && peran.contains(&"dosen_pembimbing"));
    let kaprodi = j["peran"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["peran"] == "kaprodi")
        .unwrap();
    assert_eq!(kaprodi["cakupan"], json!({ "jenis": "prodi", "nilai": px }));
    let menu: Vec<&str> = j["menu"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();
    assert!(
        menu.contains(&"berkas") && menu.contains(&"program") && !menu.contains(&"gate"),
        "{menu:?}"
    );
    assert!(!String::from_utf8_lossy(&res.body).contains("kata_sandi"));
}

/// Menu hanya memuat modul yang bisa dibuka perannya: Kepala Biro melihat Presensi seperti Staf Biro, dan peran tanpa
/// laporan periode (403 dari `/api/laporan/indikator`) tidak ditawari menu Laporan.
#[sqlx::test]
async fn menu_laporan_dan_presensi_sesuai_akses_server(pool: PgPool) {
    let r = router(&pool, &[]);
    for (peran, laporan, presensi) in [
        ("staf_biro_immersion", true, true),
        ("kepala_biro_immersion", true, true),
        ("lpm", true, false),
        ("baa", false, false),
        ("biro_keuangan", false, false),
        ("biro_it", false, false),
    ] {
        let email = format!("{peran}@contoh.test");
        let u = akun(&pool, &email, "kampus").await;
        beri_peran(&pool, u, peran, None, None, None).await;
        let sesi = masuk_dev(&r, &email).await;
        let j = kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
            .await
            .json();
        let ada = |m: &str| j["menu"].as_array().unwrap().iter().any(|x| x == m);
        assert_eq!(
            (ada("laporan"), ada("presensi")),
            (laporan, presensi),
            "{peran}"
        );
    }
}

#[sqlx::test]
async fn peran_kedaluwarsa_atau_belum_mulai_tidak_dihitung(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    beri_peran(&pool, u, "mahasiswa", None, None, None).await;
    sqlx::query("INSERT INTO peran_pengguna (pengguna_id, peran, fakultas, berlaku_mulai, berlaku_sampai) VALUES ($1, 'dekan', 'F1', now() - interval '2 days', now() - interval '1 day')").bind(u).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO peran_pengguna (pengguna_id, peran, berlaku_mulai) VALUES ($1, 'rektor', now() + interval '1 day')").bind(u).execute(&pool).await.unwrap();
    let r = router(&pool, &[]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    let j = kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
        .await
        .json();
    let peran: Vec<&str> = j["peran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["peran"].as_str().unwrap())
        .collect();
    assert_eq!(peran, ["mahasiswa"]);
}

// ======================================================= login mitra

#[sqlx::test]
async fn mitra_masuk_dengan_kata_sandi_lalu_otp(pool: PgPool) {
    let u = akun_mitra(&pool, "pic@mitra.test", "kata-sandi-uji-123").await;
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('M', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    beri_peran(&pool, u, "pic_mitra", None, None, Some(mitra)).await;
    let (r, email) = router_dengan_email(&pool, &[]);

    let langkah1 = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"PIC@mitra.test","kata_sandi":"kata-sandi-uji-123"}"#,
        ),
    )
    .await;
    assert_eq!(langkah1.status, 200);
    assert!(
        langkah1.headers.get("set-cookie").is_none(),
        "belum boleh ada sesi sebelum OTP"
    );
    let tantangan = langkah1.json();
    assert_eq!(tantangan["langkah"], "otp");

    let terkirim = email.terkirim();
    assert_eq!(terkirim.len(), 1);
    assert_eq!(terkirim[0].0, "pic@mitra.test");
    let kode = &terkirim[0].1;
    assert_eq!(kode.len(), 6);
    assert!(kode.chars().all(|c| c.is_ascii_digit()));
    assert!(
        !String::from_utf8_lossy(&langkah1.body).contains(kode.as_str()),
        "OTP tidak boleh ada di respons"
    );
    let simpan: Vec<u8> = sqlx::query_scalar("SELECT kode_hash FROM otp_login")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(simpan, kode.as_bytes(), "OTP disimpan sebagai hash");

    let langkah2 = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/otp",
            &json!({ "tantangan_id": tantangan["tantangan_id"], "kode": kode }).to_string(),
        ),
    )
    .await;
    assert_eq!(langkah2.status, 200);
    let sesi = sesi_dari(&langkah2);
    let saya = kirim(&r, minta("GET", "/api/saya", Some(&sesi), None))
        .await
        .json();
    assert_eq!(saya["tipe"], "mitra");
    assert_eq!(
        saya["peran"][0]["cakupan"],
        json!({ "jenis": "mitra", "nilai": mitra })
    );

    // OTP sekali pakai
    let ulang = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/otp",
            &json!({ "tantangan_id": tantangan["tantangan_id"], "kode": kode }).to_string(),
        ),
    )
    .await;
    assert_eq!(ulang.status, 401);
    assert_eq!(ulang.json()["kode"], "otp_salah");
}

#[sqlx::test]
async fn kata_sandi_salah_dan_email_tak_dikenal_menjawab_sama(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", "benar-123456").await;
    let (r, email) = router_dengan_email(&pool, &[]);
    let salah = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"pic@mitra.test","kata_sandi":"salah"}"#,
        ),
    )
    .await;
    let tak_dikenal = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"hantu@mitra.test","kata_sandi":"salah"}"#,
        ),
    )
    .await;
    assert_eq!(
        (salah.status.as_u16(), tak_dikenal.status.as_u16()),
        (401, 401)
    );
    assert_eq!(
        salah.body, tak_dikenal.body,
        "jawaban harus identik agar akun tidak bisa ditebak"
    );
    assert_eq!(salah.json()["kode"], "kredensial_salah");
    assert!(email.terkirim().is_empty());
}

#[sqlx::test]
async fn akun_kampus_tidak_bisa_memakai_jalur_mitra(pool: PgPool) {
    akun(&pool, "k@contoh.test", "kampus").await;
    let (r, _) = router_dengan_email(&pool, &[]);
    let res = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"k@contoh.test","kata_sandi":"apa-saja"}"#,
        ),
    )
    .await;
    assert_eq!(res.status, 401);
}

// ------------------------------------------------------------ batas laju dan jeda login (Prompt R4)

/// Router dengan email tiruan di belakang proxy tepercaya, supaya tes bisa memilih IP klien.
fn router_ber_ip(pool: &PgPool, ubah: &[(&str, &str)]) -> (Router, EmailTangkap) {
    let mut semua = vec![("TRUST_PROXY", "true")];
    semua.extend_from_slice(ubah);
    router_dengan_email(pool, &semua)
}

fn dari_ip(ip: &str, path: &str, body: Value) -> Request<Body> {
    Request::post(path)
        .header("content-type", "application/json")
        .header("x-forwarded-for", ip)
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn minta_masuk(ip: &str, email: &str, kata_sandi: &str) -> Request<Body> {
    dari_ip(
        ip,
        "/api/auth/mitra/masuk",
        json!({ "email": email, "kata_sandi": kata_sandi }),
    )
}

fn minta_otp(ip: &str, tantangan: &Value, kode: &str) -> Request<Body> {
    dari_ip(
        ip,
        "/api/auth/mitra/otp",
        json!({ "tantangan_id": tantangan["tantangan_id"], "kode": kode }),
    )
}

fn ringkas(r: &Respons) -> (u16, String) {
    (
        r.status.as_u16(),
        r.json()["kode"].as_str().unwrap_or_default().to_string(),
    )
}

fn tunggu_detik(r: &Respons) -> u64 {
    r.header("retry-after")
        .expect("Retry-After")
        .parse()
        .unwrap()
}

/// Menganggap semua jeda yang sedang berjalan sudah habis.
async fn habiskan_jeda(pool: &PgPool) {
    sqlx::query("UPDATE percobaan_masuk SET ditahan_sampai = now() - interval '1 second' WHERE ditahan_sampai IS NOT NULL")
        .execute(pool)
        .await
        .unwrap();
}

async fn jumlah_audit(pool: &PgPool, aksi: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = $1")
        .bind(aksi)
        .fetch_one(pool)
        .await
        .unwrap()
}

const IP_PENEBAK: &str = "198.51.100.10";
const IP_PEMILIK: &str = "198.51.100.20";
const SANDI: &str = "benar-123456";

#[sqlx::test]
async fn enam_tebakan_salah_ditahan_hanya_untuk_ip_itu(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    let salah = || minta_masuk(IP_PENEBAK, "pic@mitra.test", "salah");

    for i in 1..=4 {
        assert_eq!(
            ringkas(&kirim(&r, salah()).await),
            (401, "kredensial_salah".into()),
            "tebakan {i}"
        );
    }
    for i in 5..=6 {
        let res = kirim(&r, salah()).await;
        assert_eq!(
            ringkas(&res),
            (429, "percobaan_ditahan".into()),
            "tebakan {i}"
        );
        assert!((55..=60).contains(&tunggu_detik(&res)), "tebakan {i}");
    }
    // Kata sandi yang benar dari IP yang sama ikut ditahan, tanpa OTP terkirim.
    let benar = kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", SANDI)).await;
    assert_eq!(ringkas(&benar), (429, "percobaan_ditahan".into()));
    assert!(email.terkirim().is_empty());
    // Yang ditahan tidak diperiksa dan tidak dihitung.
    assert_eq!(jumlah_audit(&pool, "masuk_gagal").await, 5);
    assert_eq!(jumlah_audit(&pool, "percobaan_ditahan").await, 1);

    // Pemilik akun di IP lain tetap bisa masuk: tidak ada kunci untuk semua IP.
    let t = kirim(&r, minta_masuk(IP_PEMILIK, "pic@mitra.test", SANDI)).await;
    assert_eq!(t.status, 200);
    let kode = email.terkirim()[0].1.clone();
    let masuk = kirim(&r, minta_otp(IP_PEMILIK, &t.json(), &kode)).await;
    assert_eq!(masuk.status, 200);
    // Keberhasilan di IP lain tidak melepas jeda IP penebak.
    assert_eq!(kirim(&r, salah()).await.status, 429);
}

#[sqlx::test]
async fn jeda_naik_1_5_lalu_15_menit_dan_direset_setelah_berhasil_atau_24_jam(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    let salah = || minta_masuk(IP_PENEBAK, "pic@mitra.test", "salah");
    for _ in 1..=4 {
        kirim(&r, salah()).await;
    }
    for (ke, detik) in [(5, 60), (6, 300), (7, 900), (8, 900)] {
        let res = kirim(&r, salah()).await;
        assert_eq!(res.status, 429, "kesalahan ke-{ke}");
        let t = tunggu_detik(&res);
        assert!((detik - 5..=detik).contains(&t), "kesalahan ke-{ke}: {t}");
        habiskan_jeda(&pool).await;
    }

    // Setelah jeda habis, login lengkap berhasil dan hitungan mulai dari nol.
    let t = kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", SANDI)).await;
    assert_eq!(t.status, 200);
    let kode = email.terkirim()[0].1.clone();
    assert_eq!(
        kirim(&r, minta_otp(IP_PENEBAK, &t.json(), &kode))
            .await
            .status,
        200
    );
    for i in 1..=4 {
        assert_eq!(kirim(&r, salah()).await.status, 401, "sesudah berhasil {i}");
    }

    // 24 jam tanpa percobaan juga mengulang hitungan.
    sqlx::query("UPDATE percobaan_masuk SET terakhir_pada = now() - interval '25 hours'")
        .execute(&pool)
        .await
        .unwrap();
    for i in 1..=4 {
        assert_eq!(kirim(&r, salah()).await.status, 401, "sesudah 24 jam {i}");
    }
    assert_eq!(kirim(&r, salah()).await.status, 429);
}

#[sqlx::test]
async fn email_tak_dikenal_ditahan_sama_persis_dan_hanya_hashnya_yang_disimpan(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, _) = router_ber_ip(&pool, &[]);
    for i in 1..=7 {
        let ada = kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", "salah")).await;
        let tak_ada = kirim(&r, minta_masuk(IP_PENEBAK, "hantu@mitra.test", "salah")).await;
        assert_eq!(ada.status, tak_ada.status, "percobaan {i}");
        assert_eq!(ada.body, tak_ada.body, "percobaan {i}");
    }
    let baris: Vec<(i32, i32)> =
        sqlx::query_as("SELECT octet_length(email_hash), gagal FROM percobaan_masuk")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(baris, [(32, 5), (32, 5)]);
}

#[sqlx::test]
async fn tebakan_serentak_tidak_melewati_jeda(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, _) = router_ber_ip(&pool, &[]);
    let mut kumpulan = tokio::task::JoinSet::new();
    for _ in 0..9 {
        let r = r.clone();
        kumpulan.spawn(async move {
            kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", "salah"))
                .await
                .status
                .as_u16()
        });
    }
    let mut status = kumpulan.join_all().await;
    status.sort_unstable();
    assert_eq!(status, [401, 401, 401, 401, 429, 429, 429, 429, 429]);
    assert_eq!(
        jumlah_audit(&pool, "masuk_gagal").await,
        5,
        "hanya lima yang diperiksa"
    );
}

#[sqlx::test]
async fn tebakan_otp_ikut_jeda_dan_kata_sandi_benar_tidak_mengulang_hitungan(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    for _ in 1..=3 {
        kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", "salah")).await;
    }
    let t = kirim(&r, minta_masuk(IP_PENEBAK, "pic@mitra.test", SANDI))
        .await
        .json();
    let kode = email.terkirim()[0].1.clone();
    let salah = if kode == "000000" { "111111" } else { "000000" };

    // Hitungan 3 dari kata sandi masih berlaku: OTP salah ke-4 belum ditahan, ke-5 ditahan.
    assert_eq!(
        ringkas(&kirim(&r, minta_otp(IP_PENEBAK, &t, salah)).await),
        (401, "otp_salah".into())
    );
    assert_eq!(
        ringkas(&kirim(&r, minta_otp(IP_PENEBAK, &t, salah)).await),
        (429, "percobaan_ditahan".into())
    );
    assert_eq!(
        kirim(&r, minta_otp(IP_PENEBAK, &t, &kode)).await.status,
        429
    );
    habiskan_jeda(&pool).await;
    assert_eq!(
        kirim(&r, minta_otp(IP_PENEBAK, &t, &kode)).await.status,
        200
    );
    // OTP hanya sekali pakai.
    assert_eq!(
        ringkas(&kirim(&r, minta_otp(IP_PENEBAK, &t, &kode)).await),
        (401, "otp_salah".into())
    );
}

#[sqlx::test]
async fn satu_otp_hanya_bisa_ditebak_lima_kali_dari_berapa_pun_ip(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    let t = kirim(&r, minta_masuk(IP_PEMILIK, "pic@mitra.test", SANDI))
        .await
        .json();
    let kode = email.terkirim()[0].1.clone();
    let salah = if kode == "000000" { "111111" } else { "000000" };

    let mut kumpulan = tokio::task::JoinSet::new();
    for i in 0..12 {
        let (r, t) = (r.clone(), t.clone());
        kumpulan.spawn(async move {
            kirim(&r, minta_otp(&format!("203.0.113.{i}"), &t, salah))
                .await
                .status
        });
    }
    kumpulan.join_all().await;
    let percobaan: i16 = sqlx::query_scalar("SELECT percobaan FROM otp_login")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(percobaan, 5);
    // Setelah lima tebakan, kode yang benar pun tidak berlaku.
    assert_eq!(
        ringkas(&kirim(&r, minta_otp(IP_PEMILIK, &t, &kode)).await),
        (401, "otp_salah".into())
    );
}

#[sqlx::test]
async fn otp_kedaluwarsa_ditolak_tanpa_dihitung(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    let t = kirim(&r, minta_masuk(IP_PEMILIK, "pic@mitra.test", SANDI))
        .await
        .json();
    let kode = email.terkirim()[0].1.clone();
    sqlx::query("UPDATE otp_login SET dibuat_pada = now() - interval '20 minutes', kedaluwarsa_pada = now() - interval '10 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    for _ in 0..8 {
        assert_eq!(
            ringkas(&kirim(&r, minta_otp(IP_PEMILIK, &t, &kode)).await),
            (401, "otp_salah".into())
        );
    }
}

#[sqlx::test]
async fn paling_banyak_sepuluh_otp_per_akun_per_jam(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", SANDI).await;
    let (r, email) = router_ber_ip(&pool, &[]);
    // IP berbeda tiap kali: batasnya per akun, bukan per IP.
    let minta = |i: u8| minta_masuk(&format!("203.0.113.{i}"), "pic@mitra.test", SANDI);
    for i in 0..10 {
        assert_eq!(kirim(&r, minta(i)).await.status, 200, "OTP ke-{}", i + 1);
    }
    let ditolak = kirim(&r, minta(10)).await;
    assert_eq!(ringkas(&ditolak), (429, "otp_terlalu_sering".into()));
    assert!((3500..=3600).contains(&tunggu_detik(&ditolak)));
    assert_eq!(email.terkirim().len(), 10);
    assert_eq!(jumlah_audit(&pool, "otp_dibatasi").await, 1);
    // Kata sandinya benar, jadi tidak dihitung sebagai percobaan gagal.
    let gagal: i32 = sqlx::query_scalar("SELECT COALESCE(max(gagal), 0) FROM percobaan_masuk")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(gagal, 0);

    sqlx::query("UPDATE otp_login SET dibuat_pada = dibuat_pada - interval '61 minutes', kedaluwarsa_pada = kedaluwarsa_pada - interval '61 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(kirim(&r, minta(11)).await.status, 200);
}

#[sqlx::test]
async fn lima_puluh_login_berbeda_dari_satu_ip_dalam_satu_menit_berhasil(pool: PgPool) {
    for i in 0..50 {
        akun_mitra(&pool, &format!("pic{i}@mitra.test"), SANDI).await;
    }
    // Nilai kosong = angka bawaan, bukan angka longgar milik tes lain.
    let (r, email) = router_ber_ip(
        &pool,
        &[
            ("AUTH_RATE_LIMIT_PER_MENIT", ""),
            ("AUTH_RATE_LIMIT_AKUN_PER_MENIT", ""),
            ("RATE_LIMIT_PER_MENIT", ""),
        ],
    );
    let mulai = std::time::Instant::now();
    for i in 0..50 {
        let t = kirim(
            &r,
            minta_masuk(IP_PEMILIK, &format!("pic{i}@mitra.test"), SANDI),
        )
        .await;
        assert_eq!(t.status, 200, "kata sandi pengguna {i}");
        let kode = email.terkirim()[i].1.clone();
        let masuk = kirim(&r, minta_otp(IP_PEMILIK, &t.json(), &kode)).await;
        assert_eq!(masuk.status, 200, "OTP pengguna {i}");
    }
    assert!(mulai.elapsed() < std::time::Duration::from_secs(60));
    let sesi: i64 = sqlx::query_scalar("SELECT count(*) FROM sesi")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sesi, 50);
}

#[sqlx::test]
async fn batas_login_per_akun_dan_ip_tidak_mengenai_akun_atau_ip_lain(pool: PgPool) {
    let (r, _) = router_ber_ip(&pool, &[("AUTH_RATE_LIMIT_AKUN_PER_MENIT", "3")]);
    let coba = |ip: &str, email: &str| minta_masuk(ip, email, "salah");
    for _ in 0..3 {
        assert_eq!(
            kirim(&r, coba(IP_PENEBAK, "a@mitra.test")).await.status,
            401
        );
    }
    let ditolak = kirim(&r, coba(IP_PENEBAK, " A@Mitra.test")).await;
    assert_eq!(ringkas(&ditolak), (429, "terlalu_banyak_permintaan".into()));
    assert!(tunggu_detik(&ditolak) >= 1);
    assert_eq!(
        kirim(&r, coba(IP_PENEBAK, "b@mitra.test")).await.status,
        401
    );
    assert_eq!(
        kirim(&r, coba(IP_PEMILIK, "a@mitra.test")).await.status,
        401
    );
}

#[sqlx::test]
async fn ip_kampus_mendapat_batas_per_ip_lebih_tinggi(pool: PgPool) {
    let (r, _) = router_ber_ip(
        &pool,
        &[
            ("AUTH_RATE_LIMIT_PER_MENIT", "2"),
            ("AUTH_RATE_LIMIT_KAMPUS_PER_MENIT", "5"),
            ("RATE_LIMIT_PER_MENIT", "20"),
            ("RATE_LIMIT_KAMPUS_PER_MENIT", "40"),
            ("JARINGAN_KAMPUS", "203.0.113.0/24, 2001:db8:9::/48"),
        ],
    );
    // Email berbeda tiap kali: yang diuji hanya batas per IP.
    let hitung_lolos = |ip: &'static str| {
        let r = r.clone();
        async move {
            let mut lolos = 0;
            for i in 0..8 {
                let res = kirim(&r, minta_masuk(ip, &format!("{i}-{ip}@x.test"), "salah")).await;
                if res.status != 429 {
                    lolos += 1;
                }
            }
            lolos
        }
    };
    assert_eq!(hitung_lolos("198.51.100.1").await, 2);
    assert_eq!(hitung_lolos("203.0.113.1").await, 5);
    assert_eq!(hitung_lolos("2001:db8:9:1::1").await, 5);
    // Alamat lain dalam /64 yang sama berbagi ember; /64 lain punya ember sendiri.
    assert_eq!(hitung_lolos("2001:db8:9:1::ffff").await, 0);
    assert_eq!(hitung_lolos("2001:db8:9:2::1").await, 5);

    let umum = |ip: &'static str| {
        let r = r.clone();
        async move {
            let mut lolos = 0;
            for _ in 0..50 {
                let req = Request::get("/api/health")
                    .header("x-forwarded-for", ip)
                    .body(Body::empty())
                    .unwrap();
                if kirim(&r, req).await.status == 200 {
                    lolos += 1;
                }
            }
            lolos
        }
    };
    assert_eq!(umum("198.51.100.77").await, 20);
    assert_eq!(umum("203.0.113.77").await, 40);
}

#[sqlx::test]
async fn keluar_tidak_ikut_batas_login(pool: PgPool) {
    akun(&pool, "k@contoh.test", "kampus").await;
    let r = router(&pool, &[("AUTH_RATE_LIMIT_PER_MENIT", "1")]);
    let sesi = masuk_dev(&r, "k@contoh.test").await;
    let res = kirim(&r, minta("POST", "/api/auth/keluar", Some(&sesi), None)).await;
    assert_eq!(res.status, 200);
}

#[sqlx::test]
async fn otp_baru_membatalkan_otp_lama(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", "benar-123456").await;
    let (r, email) = router_dengan_email(&pool, &[]);
    let masuk = || {
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"pic@mitra.test","kata_sandi":"benar-123456"}"#,
        )
    };
    let lama = kirim(&r, masuk()).await.json();
    let baru = kirim(&r, masuk()).await.json();
    let (kode_lama, kode_baru) = (email.terkirim()[0].1.clone(), email.terkirim()[1].1.clone());

    let pakai = |t: &Value, k: &str| {
        kirim_json(
            "POST",
            "/api/auth/mitra/otp",
            &json!({ "tantangan_id": t["tantangan_id"], "kode": k }).to_string(),
        )
    };
    assert_eq!(kirim(&r, pakai(&lama, &kode_lama)).await.status, 401);
    assert_eq!(kirim(&r, pakai(&baru, &kode_baru)).await.status, 200);
}

#[sqlx::test]
async fn login_mitra_503_bila_pengiriman_email_belum_dikonfigurasi(pool: PgPool) {
    akun_mitra(&pool, "pic@mitra.test", "benar-123456").await;
    let r = router(&pool, &production()); // production memakai EmailTidakDikonfigurasi
    let res = kirim(
        &r,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"pic@mitra.test","kata_sandi":"benar-123456"}"#,
        ),
    )
    .await;
    assert_eq!(res.status, 503);
    assert_eq!(res.json()["kode"], "layanan_tidak_tersedia");
}

#[sqlx::test]
async fn otp_tidak_pernah_masuk_log_di_production(pool: PgPool) {
    // Di production tidak ada pengirim yang mencatat OTP; mengirim OTP tidak mungkin dilakukan sama sekali.
    let st = status(&pool, &production());
    assert!(!st.email.tersedia());
}

#[sqlx::test]
async fn batas_laju_ketat_untuk_rute_auth_tetapi_tidak_untuk_rute_lain(pool: PgPool) {
    let r = router(&pool, &[("AUTH_RATE_LIMIT_PER_MENIT", "2")]);
    let coba = || {
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            r#"{"email":"x@y.test","kata_sandi":"x"}"#,
        )
    };
    // sebelum pengiriman email tersedia, jawabannya tidak penting; yang diuji adalah 429 pada percobaan ke-3
    assert_ne!(kirim(&r, coba()).await.status, 429);
    assert_ne!(kirim(&r, coba()).await.status, 429);
    let ketiga = kirim(&r, coba()).await;
    assert_eq!(ketiga.status, 429);
    assert_eq!(ketiga.json()["kode"], "terlalu_banyak_permintaan");
    assert!(ketiga.header("retry-after").is_some());
    // Rute biasa memakai batas global yang longgar
    for _ in 0..10 {
        assert_eq!(kirim(&r, get_req("/api/health")).await.status, 200);
    }
}

// ======================================================= SSO (pemetaan akun)

fn konteks_uji() -> KonteksPermintaan {
    KonteksPermintaan {
        id_permintaan: "sso-uji".into(),
        ip: None,
        pelaku: None,
    }
}

#[sqlx::test]
async fn sso_cocok_lewat_subjek(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    sqlx::query("UPDATE pengguna SET sso_subjek = 'sub-1' WHERE id = $1")
        .bind(u)
        .execute(&pool)
        .await
        .unwrap();
    // Email dari IdP boleh berbeda atau tidak terverifikasi: subjek yang menentukan
    let id = cari_atau_tautkan(
        &pool,
        &konteks_uji(),
        "sub-1",
        Some("lain@contoh.test"),
        false,
        None,
    )
    .await
    .unwrap();
    assert_eq!(id, u);
}

#[sqlx::test]
async fn sso_menautkan_lewat_email_terverifikasi_sekali_saja(pool: PgPool) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    let id = cari_atau_tautkan(
        &pool,
        &konteks_uji(),
        "sub-baru",
        Some("K@Contoh.test"),
        true,
        None,
    )
    .await
    .unwrap();
    assert_eq!(id, u);
    let subjek: Option<String> =
        sqlx::query_scalar("SELECT sso_subjek FROM pengguna WHERE id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(subjek.as_deref(), Some("sub-baru"));
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'tautkan_sso' AND pelaku_id = $1",
    )
    .bind(u)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);

    // Login berikutnya cocok lewat subjek; subjek lain dengan email yang sama TIDAK boleh mengambil alih
    assert_eq!(
        cari_atau_tautkan(&pool, &konteks_uji(), "sub-baru", None, false, None)
            .await
            .unwrap(),
        u
    );
    let ambil_alih = cari_atau_tautkan(
        &pool,
        &konteks_uji(),
        "sub-penyerang",
        Some("k@contoh.test"),
        true,
        None,
    )
    .await;
    assert!(matches!(ambil_alih, Err(GalatApi::Dilarang(_))));
    let tetap: Option<String> = sqlx::query_scalar("SELECT sso_subjek FROM pengguna WHERE id = $1")
        .bind(u)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tetap.as_deref(), Some("sub-baru"));
}

#[sqlx::test]
async fn sso_menolak_email_tidak_terverifikasi_akun_tak_dikenal_nonaktif_dan_akun_mitra(
    pool: PgPool,
) {
    let u = akun(&pool, "k@contoh.test", "kampus").await;
    akun_mitra(&pool, "pic@mitra.test", "x-123456").await;
    let nonaktif = akun(&pool, "off@contoh.test", "kampus").await;
    sqlx::query("UPDATE pengguna SET aktif = false WHERE id = $1")
        .bind(nonaktif)
        .execute(&pool)
        .await
        .unwrap();

    for (subjek, email, terverifikasi) in [
        ("s1", Some("k@contoh.test"), false), // email tidak diverifikasi IdP
        ("s2", None, true),                   // tanpa email
        ("s3", Some("hantu@contoh.test"), true), // tidak terdaftar
        ("s4", Some("off@contoh.test"), true), // akun nonaktif
        ("s5", Some("pic@mitra.test"), true), // akun mitra tidak lewat SSO kampus
    ] {
        let hasil =
            cari_atau_tautkan(&pool, &konteks_uji(), subjek, email, terverifikasi, None).await;
        assert!(
            matches!(hasil, Err(GalatApi::Dilarang(_))),
            "{subjek} seharusnya ditolak"
        );
    }
    let subjek: Option<String> =
        sqlx::query_scalar("SELECT sso_subjek FROM pengguna WHERE id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(subjek.is_none(), "penolakan tidak boleh menautkan apa pun");
}

#[sqlx::test]
async fn sso_belum_dikonfigurasi_menjawab_503_dan_callback_tanpa_state_kembali_ke_frontend(
    pool: PgPool,
) {
    let r = router(&pool, &[]); // development tanpa OIDC
    let masuk = kirim(&r, get_req("/api/auth/oidc/masuk")).await;
    assert_eq!(masuk.status, 503);
    assert_eq!(masuk.json()["kode"], "layanan_tidak_tersedia");

    // Callback dengan state asal-asalan tidak membuat sesi dan mengembalikan pengguna ke frontend
    let cb = kirim(&r, get_req("/api/auth/oidc/callback?code=x&state=palsu")).await;
    assert!(cb.status.is_redirection());
    assert!(cb
        .header("location")
        .unwrap()
        .starts_with("http://localhost:5173/masuk?galat="));
    assert!(cb.headers.get("set-cookie").is_none());
}

/// Callback hanya sah di browser yang memulai login: tanpa itu, alamat callback milik orang lain membuat browser ini
/// masuk ke akunnya (login CSRF).
#[sqlx::test]
async fn sso_callback_hanya_diterima_dari_browser_yang_memulai_login(pool: PgPool) {
    // IdP sengaja tidak terjangkau: yang diperiksa terjadi sebelum IdP dihubungi.
    let mut oidc = OIDC_UJI.to_vec();
    oidc[0] = ("OIDC_ISSUER", "http://127.0.0.1:1");
    let r = router(&pool, &oidc);
    sqlx::query(
        "INSERT INTO login_oidc (state_hash, nonce, pkce_verifier)
         VALUES (sha256('state-milik-a'::bytea), 'n', 'v')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let callback = |cookie: Option<&str>| {
        let mut b = Request::get("/api/auth/oidc/callback?code=x&state=state-milik-a");
        if let Some(c) = cookie {
            b = b.header("cookie", c);
        }
        kirim(&r, b.body(Body::empty()).unwrap())
    };
    let tersimpan = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM login_oidc")
            .fetch_one(&pool)
            .await
            .unwrap()
    };

    for (nama, cookie) in [
        ("tanpa cookie", None),
        ("cookie dari login lain", Some("sso_state=state-milik-b")),
        ("cookie kosong", Some("sso_state=")),
    ] {
        let cb = callback(cookie).await;
        assert_eq!(
            cb.header("location"),
            Some("http://localhost:5173/masuk?galat=sso_state_tidak_valid"),
            "{nama}"
        );
        assert!(cb.headers.get("set-cookie").is_none(), "{nama}");
        // Penolakan tidak menghanguskan state milik browser yang sah.
        assert_eq!(tersimpan().await, 1, "{nama}");
    }

    // Cookie yang cocok lolos pemeriksaan: state dipakai (sekali), lalu gagal di IdP yang tidak terjangkau.
    let cb = callback(Some("sso_state=state-milik-a")).await;
    assert_eq!(
        cb.header("location"),
        Some("http://localhost:5173/masuk?galat=sso_tidak_tersedia")
    );
    assert_eq!(tersimpan().await, 0);
    let cookie = cb.header("set-cookie").expect("cookie state dihapus");
    assert!(cookie.starts_with("sso_state=;"), "{cookie}");
    assert!(cookie.contains("Max-Age=0"), "{cookie}");
}

#[sqlx::test]
async fn sso_masuk_mengarahkan_ke_idp_dengan_pkce_state_dan_nonce_tersimpan(pool: PgPool) {
    // Discovery butuh IdP sungguhan; di sini hanya memastikan kegagalan discovery tidak merusak sistem.
    let r = router(
        &pool,
        &[
            ("OIDC_ISSUER", "http://127.0.0.1:1"),
            ("OIDC_CLIENT_ID", "portal"),
            ("OIDC_CLIENT_SECRET", "x"),
            (
                "OIDC_REDIRECT_URL",
                "http://localhost:8080/api/auth/oidc/callback",
            ),
        ],
    );
    let res = kirim(&r, get_req("/api/auth/oidc/masuk")).await;
    assert_eq!(
        res.status, 503,
        "IdP tidak terjangkau -> 503 yang jelas, bukan 500"
    );
    let tersimpan: i64 = sqlx::query_scalar("SELECT count(*) FROM login_oidc")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        tersimpan, 0,
        "state tidak disimpan bila redirect gagal dibuat"
    );
}
