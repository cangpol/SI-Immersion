//! Prompt R3: akun mahasiswa otomatis saat login SSO pertama, Pengguna dan Peran (Biro IT), impor CSV pengguna, dan
//! Sinkron SIAKAD. Butuh PostgreSQL dengan role immersion_app dan immersion_sinkron (deploy/initdb/01-roles.sh).

mod common;

use axum::{body::Body, http::Request};
use common::{http::minta, kirim, pengguna_dengan_sesi, status, Respons, Sesi};
use immersion_backend::{
    app::{bangun_router, Status},
    auth::oidc::cari_atau_tautkan,
    error::GalatApi,
    konteks::KonteksPermintaan,
};
use serde_json::{json, Value};
use sqlx::{postgres::PgPoolOptions, types::Uuid, PgPool};

const SEMUA_PERAN: [&str; 16] = [
    "mahasiswa",
    "dosen_pembimbing",
    "kaprodi",
    "dekan",
    "pic_mitra",
    "mentor_mitra",
    "staf_biro_immersion",
    "kepala_biro_immersion",
    "biro_kerja_sama",
    "wr_akademik",
    "rektor",
    "baa",
    "biro_keuangan",
    "biro_kemahasiswaan",
    "lpm",
    "biro_it",
];

// ---------------------------------------------------------------- bantuan

async fn pool_sebagai(pool: &PgPool, role: &'static str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(3)
        .after_connect(move |c, _| {
            Box::pin(async move {
                sqlx::query(&format!("SET ROLE {role}")).execute(c).await?;
                Ok(())
            })
        })
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap()
}

async fn buat_prodi(pool: &PgPool, kode: &str, fakultas: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, $2) RETURNING id")
        .bind(kode)
        .bind(fakultas)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn buat_siakad(pool: &PgPool, prodi: Uuid, nim: &str, email: Option<&str>, aktif: bool) {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, email)
         VALUES ($1, 'Mahasiswa ' || $1, $2, 5, 3.5, 90, $3, $4)",
    )
    .bind(nim)
    .bind(prodi)
    .bind(aktif)
    .bind(email)
    .execute(pool)
    .await
    .unwrap();
}

fn konteks() -> KonteksPermintaan {
    KonteksPermintaan {
        id_permintaan: "uji".into(),
        ip: None,
        pelaku: None,
    }
}

async fn angka(pool: &PgPool, kueri: &str) -> i64 {
    sqlx::query_scalar(kueri).fetch_one(pool).await.unwrap()
}

/// Tanggal WIB hari ini ditambah `n` hari, dari jam server database.
async fn hari(pool: &PgPool, n: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Jakarta')::date + $1, 'YYYY-MM-DD')",
    )
    .bind(n)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn akun(pool: &PgPool, email: &str, peran: &str) -> (Uuid, Sesi) {
    // Peran bercakupan butuh prodi/fakultas/mitra agar lolos constraint.
    let (id, sesi) = pengguna_dengan_sesi(pool, email, "kampus", &[]).await;
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, fakultas, mitra_id)
         SELECT $1, $2::peran,
                CASE WHEN $2 IN ('kaprodi', 'dosen_pembimbing') THEN (SELECT id FROM prodi ORDER BY kode LIMIT 1) END,
                CASE WHEN $2 = 'dekan' THEN 'Fakultas A' END,
                CASE WHEN $2 IN ('pic_mitra', 'mentor_mitra') THEN (SELECT id FROM mitra LIMIT 1) END",
    )
    .bind(id)
    .bind(peran)
    .execute(pool)
    .await
    .unwrap();
    (id, sesi)
}

async fn minta_json(
    pool: &PgPool,
    metode: &str,
    path: &str,
    sesi: &Sesi,
    body: Option<Value>,
) -> Respons {
    common::panggil(pool, metode, path, sesi, body).await
}

fn minta_csv(path: &str, sesi: &Sesi, isi: &str) -> Request<Body> {
    Request::post(path)
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str())
        .header("content-type", "text/csv")
        .body(Body::from(isi.to_string()))
        .unwrap()
}

async fn unggah(st: Status, path: &str, sesi: &Sesi, isi: &str) -> Respons {
    kirim(&bangun_router(st), minta_csv(path, sesi, isi)).await
}

async fn impor_pengguna(pool: &PgPool, sesi: &Sesi, mode: &str, isi: &str) -> Respons {
    unggah(
        status(pool, &[]),
        &format!("/api/pengguna/impor?mode={mode}"),
        sesi,
        isi,
    )
    .await
}

async fn beri(pool: &PgPool, sesi: &Sesi, target: Uuid, body: Value) -> Respons {
    minta_json(
        pool,
        "POST",
        &format!("/api/pengguna/{target}/peran"),
        sesi,
        Some(body),
    )
    .await
}

async fn cabut(pool: &PgPool, sesi: &Sesi, peran_id: Uuid, alasan: &str) -> Respons {
    minta_json(
        pool,
        "POST",
        &format!("/api/pengguna/peran/{peran_id}/cabut"),
        sesi,
        Some(json!({ "alasan": alasan })),
    )
    .await
}

async fn id_peran(pool: &PgPool, pengguna: Uuid, peran: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM peran_pengguna WHERE pengguna_id = $1 AND peran = $2::peran")
        .bind(pengguna)
        .bind(peran)
        .fetch_one(pool)
        .await
        .unwrap()
}

// ---------------------------------------------------------------- login SSO pertama

#[sqlx::test]
async fn login_sso_pertama_mahasiswa_aktif_membuat_akun_dan_peran(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "2201", Some("ani@kampus.test"), true).await;
    // Dijalankan dengan hak role aplikasi, seperti di production.
    let app = pool_sebagai(&pool, "immersion_app").await;

    let id = cari_atau_tautkan(
        &app,
        &konteks(),
        "sub-ani",
        Some("Ani@Kampus.test"),
        true,
        None,
    )
    .await
    .unwrap();
    let (nama, email, tipe, tertaut): (String, String, String, bool) = sqlx::query_as(
        "SELECT p.nama, p.email, p.tipe::text,
                EXISTS (SELECT 1 FROM mahasiswa_siakad m WHERE m.pengguna_id = p.id AND m.nim = '2201')
         FROM pengguna p WHERE p.id = $1 AND sso_subjek = 'sub-ani'",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (nama.as_str(), email.as_str(), tipe.as_str(), tertaut),
        ("Mahasiswa 2201", "ani@kampus.test", "kampus", true)
    );
    let peran: Vec<String> =
        sqlx::query_scalar("SELECT peran::text FROM peran_pengguna WHERE pengguna_id = $1")
            .bind(id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(peran, ["mahasiswa"]);
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'daftar_otomatis_sso'"
        )
        .await,
        1
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM riwayat_status WHERE aksi = 'daftar_otomatis_sso'"
        )
        .await,
        1
    );

    // Login kedua cocok lewat subjek: tidak ada akun baru.
    let lagi = cari_atau_tautkan(&app, &konteks(), "sub-ani", None, false, None)
        .await
        .unwrap();
    assert_eq!(lagi, id);
    assert_eq!(angka(&pool, "SELECT count(*) FROM pengguna").await, 1);
}

#[sqlx::test]
async fn login_sso_pertama_cocok_lewat_nim_walau_siakad_tanpa_email(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "TI-2202", None, true).await;
    let app = pool_sebagai(&pool, "immersion_app").await;
    let id = cari_atau_tautkan(
        &app,
        &konteks(),
        "sub-budi",
        Some("budi@kampus.test"),
        true,
        Some("ti-2202"),
    )
    .await
    .unwrap();
    let cocok: Value = sqlx::query_scalar(
        "SELECT nilai_baru FROM jejak_audit WHERE aksi = 'daftar_otomatis_sso' AND entitas_id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cocok["cocok"], "nim");
}

#[sqlx::test]
async fn login_sso_mahasiswa_nonaktif_ditolak_tanpa_membuat_akun(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "2203", Some("cici@kampus.test"), false).await;
    for nim in [None, Some("2203")] {
        let hasil = cari_atau_tautkan(
            &pool,
            &konteks(),
            "sub-cici",
            Some("cici@kampus.test"),
            true,
            nim,
        )
        .await;
        let Err(GalatApi::Dilarang(pesan)) = hasil else {
            panic!("seharusnya ditolak");
        };
        assert!(pesan.contains("belum terdaftar"), "{pesan}");
    }
    assert_eq!(angka(&pool, "SELECT count(*) FROM pengguna").await, 0);
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM mahasiswa_siakad WHERE pengguna_id IS NOT NULL"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn login_sso_ditolak_bila_identitas_tidak_pasti(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "1", Some("satu@kampus.test"), true).await;
    buat_siakad(&pool, prodi, "2", Some("dua@kampus.test"), true).await;
    buat_siakad(&pool, prodi, "3", Some("ganda@kampus.test"), true).await;
    buat_siakad(&pool, prodi, "4", Some("ganda@kampus.test"), true).await;
    buat_siakad(&pool, prodi, "5", Some("tertaut@kampus.test"), true).await;
    buat_siakad(&pool, prodi, "6", Some("pic@mitra.test"), true).await;
    let lain: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', 'Lain', 'lain@kampus.test') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE mahasiswa_siakad SET pengguna_id = $1 WHERE nim = '5'")
        .bind(lain)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ('mitra', 'PIC', 'pic@mitra.test')",
    )
    .execute(&pool)
    .await
    .unwrap();

    for (sebab, email, terverifikasi, nim) in [
        (
            "email belum diverifikasi",
            "satu@kampus.test",
            false,
            Some("1"),
        ),
        (
            "NIM dan email beda orang",
            "satu@kampus.test",
            true,
            Some("2"),
        ),
        (
            "NIM tak dikenal tetapi email cocok",
            "satu@kampus.test",
            true,
            Some("999"),
        ),
        (
            "email dimiliki dua mahasiswa",
            "ganda@kampus.test",
            true,
            None,
        ),
        (
            "email ganda walau NIM cocok",
            "ganda@kampus.test",
            true,
            Some("3"),
        ),
        (
            "mahasiswa sudah punya akun",
            "tertaut@kampus.test",
            true,
            None,
        ),
        (
            "sudah punya akun, dicoba lewat NIM",
            "baru@kampus.test",
            true,
            Some("5"),
        ),
        ("email akun mitra", "pic@mitra.test", true, Some("6")),
        (
            "tidak ada di SIAKAD",
            "hantu@kampus.test",
            true,
            Some("404"),
        ),
    ] {
        let hasil =
            cari_atau_tautkan(&pool, &konteks(), "sub-x", Some(email), terverifikasi, nim).await;
        assert!(
            matches!(hasil, Err(GalatApi::Dilarang(_))),
            "{sebab} seharusnya ditolak"
        );
    }
    assert_eq!(angka(&pool, "SELECT count(*) FROM pengguna").await, 2);
    assert_eq!(angka(&pool, "SELECT count(*) FROM peran_pengguna").await, 0);
}

#[sqlx::test]
async fn akun_kampus_yang_sudah_ada_hanya_ditautkan_tanpa_peran_baru(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "7", Some("dosen@kampus.test"), true).await;
    let u: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', 'Dosen', 'dosen@kampus.test') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let id = cari_atau_tautkan(
        &pool,
        &konteks(),
        "sub-d",
        Some("dosen@kampus.test"),
        true,
        Some("7"),
    )
    .await
    .unwrap();
    assert_eq!(id, u);
    assert_eq!(angka(&pool, "SELECT count(*) FROM peran_pengguna").await, 0);
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM mahasiswa_siakad WHERE pengguna_id IS NOT NULL"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn role_aplikasi_hanya_boleh_menulis_kolom_penaut_di_cermin_siakad(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    buat_siakad(&pool, prodi, "8", None, true).await;
    let app = pool_sebagai(&pool, "immersion_app").await;
    sqlx::query("UPDATE mahasiswa_siakad SET pengguna_id = NULL")
        .execute(&app)
        .await
        .expect("kolom penaut boleh ditulis");
    for kueri in [
        "UPDATE mahasiswa_siakad SET ipk = 4",
        "UPDATE mahasiswa_siakad SET sks_lulus = 200",
        "UPDATE mahasiswa_siakad SET status_aktif = true",
        "UPDATE mahasiswa_siakad SET email = 'x@x.test'",
        "DELETE FROM mahasiswa_siakad",
    ] {
        let galat = sqlx::query(kueri).execute(&app).await.unwrap_err();
        assert_eq!(
            galat.as_database_error().and_then(|d| d.code()).as_deref(),
            Some("42501"),
            "{kueri}"
        );
    }
}

// ---------------------------------------------------------------- Pengguna dan Peran

#[sqlx::test]
async fn hanya_biro_it_yang_bisa_melihat_dan_mengubah_peran(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    sqlx::query("INSERT INTO mitra (nama, jenis, status) VALUES ('Mitra', 'industri', 'aktif')")
        .execute(&pool)
        .await
        .unwrap();
    let (target, _) = akun(&pool, "target@uji.test", "lpm").await;
    let peran_target = id_peran(&pool, target, "lpm").await;
    let csv = "nama,email,peran\nBaru,baru@uji.test,rektor\n";

    for (i, peran) in SEMUA_PERAN.iter().enumerate() {
        if *peran == "biro_it" {
            continue;
        }
        let (_, sesi) = akun(&pool, &format!("p{i}@uji.test"), peran).await;
        let hasil = [
            minta_json(&pool, "GET", "/api/pengguna", &sesi, None).await,
            minta_json(&pool, "GET", "/api/pengguna/pilihan", &sesi, None).await,
            minta_json(
                &pool,
                "GET",
                &format!("/api/pengguna/{target}"),
                &sesi,
                None,
            )
            .await,
            beri(&pool, &sesi, target, json!({ "peran": "rektor" })).await,
            cabut(&pool, &sesi, peran_target, "coba").await,
            impor_pengguna(&pool, &sesi, "terapkan", csv).await,
        ];
        for (n, r) in hasil.iter().enumerate() {
            assert_eq!(r.status, 403, "{peran} permintaan ke-{n}");
        }
    }
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM jejak_audit WHERE aksi IN ('beri_peran', 'cabut_peran', 'impor_pengguna')").await,
        0
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM pengguna WHERE email = 'baru@uji.test'"
        )
        .await,
        0
    );

    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    let daftar = minta_json(&pool, "GET", "/api/pengguna?cari=target", &it, None).await;
    assert_eq!(daftar.status, 200);
    assert_eq!(daftar.json()["total"], 1);
    assert_eq!(daftar.json()["pengguna"][0]["peran"], json!(["lpm"]));
    let saring = minta_json(&pool, "GET", "/api/pengguna?peran=biro_it", &it, None).await;
    assert_eq!(saring.json()["total"], 1);
}

#[sqlx::test]
async fn tidak_bisa_memberi_atau_mencabut_peran_milik_sendiri(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    let (it_id, it) = akun(&pool, "it@uji.test", "biro_it").await;

    let r = beri(&pool, &it, it_id, json!({ "peran": "rektor" })).await;
    assert_eq!(r.status, 403);
    assert!(r.json()["pesan"].as_str().unwrap().contains("Anda sendiri"));
    let milik = id_peran(&pool, it_id, "biro_it").await;
    assert_eq!(cabut(&pool, &it, milik, "coba").await.status, 403);

    // Lewat CSV juga ditolak, tanpa peduli huruf besar-kecil.
    let r = impor_pengguna(
        &pool,
        &it,
        "terapkan",
        "nama,email,peran\nSaya,IT@Uji.test,rektor\n",
    )
    .await;
    assert_eq!(r.status, 200);
    let h = r.json();
    assert_eq!(h["diterima"], json!([]));
    assert!(h["ditolak"][0]["alasan"]
        .as_str()
        .unwrap()
        .contains("diri sendiri"));
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM peran_pengguna").await,
        1,
        "peran sendiri tidak berubah"
    );

    let detail = minta_json(&pool, "GET", &format!("/api/pengguna/{it_id}"), &it, None).await;
    assert_eq!(detail.json()["diri_sendiri"], true);
    assert_eq!(detail.json()["boleh_diberi_peran"], false);
    assert_eq!(detail.json()["peran"][0]["boleh_dicabut"], false);
}

#[sqlx::test]
async fn beri_lalu_cabut_peran_langsung_berlaku_dan_tercatat(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    let (target, sesi_target) = pengguna_dengan_sesi(&pool, "t@uji.test", "kampus", &[]).await;
    let lihat_pembimbing = || minta_json(&pool, "GET", "/api/pembimbing", &sesi_target, None);
    assert_eq!(lihat_pembimbing().await.status, 403);

    let body = json!({ "peran": "kaprodi", "prodi_id": prodi });
    assert_eq!(beri(&pool, &it, target, body.clone()).await.status, 204);
    assert_eq!(lihat_pembimbing().await.status, 200, "akses langsung aktif");
    // Urutan salah: sudah memegang peran itu.
    assert_eq!(beri(&pool, &it, target, body.clone()).await.status, 409);
    let beda =
        json!({ "peran": "kaprodi", "prodi_id": prodi, "berlaku_sampai": hari(&pool, 30).await });
    assert_eq!(beri(&pool, &it, target, beda).await.status, 409);

    let id = id_peran(&pool, target, "kaprodi").await;
    assert_eq!(cabut(&pool, &it, id, "  ").await.status, 422);
    assert_eq!(
        cabut(&pool, &it, id, "Masa jabatan selesai").await.status,
        204
    );
    assert_eq!(
        lihat_pembimbing().await.status,
        403,
        "akses langsung hilang"
    );
    assert_eq!(cabut(&pool, &it, id, "lagi").await.status, 409);
    assert_eq!(cabut(&pool, &it, Uuid::new_v4(), "x").await.status, 404);

    // Diberikan lagi: baris yang sama dipakai, riwayat lama tetap di catatan.
    assert_eq!(beri(&pool, &it, target, body).await.status, 204);
    assert_eq!(id_peran(&pool, target, "kaprodi").await, id);
    let jejak: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT aksi, dari_status, ke_status FROM riwayat_status WHERE entitas = 'peran_pengguna' AND entitas_id = $1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(&pool)
    .await
    .unwrap();
    let ringkas: Vec<(&str, &str, &str)> = jejak
        .iter()
        .map(|(a, d, k)| (a.as_str(), d.as_str(), k.as_str()))
        .collect();
    assert_eq!(
        ringkas,
        [
            ("beri_peran", "tidak_ada", "berlaku"),
            ("cabut_peran", "berlaku", "berakhir"),
            ("beri_peran", "berakhir", "berlaku"),
        ]
    );
    let (alasan, peran): (String, String) =
        sqlx::query_as("SELECT alasan, peran::text FROM jejak_audit WHERE aksi = 'cabut_peran'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (alasan.as_str(), peran.as_str()),
        ("Masa jabatan selesai", "biro_it")
    );
}

#[sqlx::test]
async fn masa_berlaku_mendatang_belum_memberi_akses_dan_dapat_dibatalkan(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    let (target, sesi_target) = pengguna_dengan_sesi(&pool, "t@uji.test", "kampus", &[]).await;
    let mulai = hari(&pool, 7).await;
    let sampai = hari(&pool, 14).await;
    let r = beri(
        &pool,
        &it,
        target,
        json!({ "peran": "dekan", "fakultas": "Fakultas A", "berlaku_mulai": mulai, "berlaku_sampai": sampai }),
    )
    .await;
    assert_eq!(r.status, 204);
    let saya = minta_json(&pool, "GET", "/api/saya", &sesi_target, None).await;
    assert_eq!(saya.json()["peran"], json!([]));
    let detail = minta_json(&pool, "GET", &format!("/api/pengguna/{target}"), &it, None).await;
    let p = &detail.json()["peran"][0];
    assert_eq!(p["status"], "akan_berlaku");
    assert_eq!(
        (p["berlaku_mulai"].as_str(), p["berlaku_sampai"].as_str()),
        (Some(mulai.as_str()), Some(sampai.as_str()))
    );

    let id = id_peran(&pool, target, "dekan").await;
    assert_eq!(cabut(&pool, &it, id, "Batal dilantik").await.status, 204);
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM peran_pengguna WHERE peran = 'dekan'"
        )
        .await,
        0
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'cabut_peran'"
        )
        .await,
        1
    );
}

#[sqlx::test]
async fn isian_beri_peran_yang_tidak_sah_ditolak_tanpa_menulis(pool: PgPool) {
    let prodi = buat_prodi(&pool, "TI", "Fakultas A").await;
    sqlx::query("INSERT INTO mitra (nama, jenis, status) VALUES ('Mitra', 'industri', 'aktif')")
        .execute(&pool)
        .await
        .unwrap();
    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    let (target, _) = pengguna_dengan_sesi(&pool, "t@uji.test", "kampus", &[]).await;
    let (mitra, _) = pengguna_dengan_sesi(&pool, "m@uji.test", "mitra", &[]).await;
    let kemarin = hari(&pool, -1).await;

    for (sebab, body) in [
        ("peran mahasiswa", json!({ "peran": "mahasiswa" })),
        ("peran PIC mitra", json!({ "peran": "pic_mitra" })),
        ("peran mentor", json!({ "peran": "mentor_mitra" })),
        ("kaprodi tanpa prodi", json!({ "peran": "kaprodi" })),
        (
            "prodi tak dikenal",
            json!({ "peran": "kaprodi", "prodi_id": Uuid::new_v4() }),
        ),
        (
            "global dengan prodi",
            json!({ "peran": "rektor", "prodi_id": prodi }),
        ),
        (
            "fakultas tak dikenal",
            json!({ "peran": "dekan", "fakultas": "Fakultas Z" }),
        ),
        (
            "sudah lewat",
            json!({ "peran": "rektor", "berlaku_sampai": kemarin }),
        ),
        (
            "tanggal rusak",
            json!({ "peran": "rektor", "berlaku_mulai": "31/12/2030" }),
        ),
        (
            "dosen tanpa data dosen",
            json!({ "peran": "dosen_pembimbing", "prodi_id": prodi }),
        ),
        (
            "field status",
            json!({ "peran": "rektor", "status": "berlaku" }),
        ),
    ] {
        let r = beri(&pool, &it, target, body).await;
        assert_eq!(r.status, 422, "{sebab}: {}", r.json());
    }
    assert_eq!(
        beri(&pool, &it, mitra, json!({ "peran": "rektor" }))
            .await
            .status,
        422
    );
    assert_eq!(
        beri(&pool, &it, Uuid::new_v4(), json!({ "peran": "rektor" }))
            .await
            .status,
        404
    );
    assert_eq!(angka(&pool, "SELECT count(*) FROM peran_pengguna").await, 1);

    // Peran yang punya pintu sendiri juga tidak bisa dicabut di sini.
    let (mentor, _) = akun(&pool, "mentor@uji.test", "mentor_mitra").await;
    let r = cabut(
        &pool,
        &it,
        id_peran(&pool, mentor, "mentor_mitra").await,
        "coba",
    )
    .await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("Tim Mentor"));
}

#[sqlx::test]
async fn impor_csv_pratinjau_tidak_menyimpan_lalu_terapkan_menyimpan_yang_lolos(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    sqlx::query("INSERT INTO pengguna (tipe, nama, email) VALUES ('mitra', 'PIC', 'pic@mitra.test'), ('kampus', 'Nama Lama', 'lama@uji.test')")
        .execute(&pool)
        .await
        .unwrap();
    let csv = "nama;email;peran;kode_prodi;fakultas;nidn;berlaku_mulai;berlaku_sampai\n\
        Dr. Dosen;Dosen@Uji.test;dosen_pembimbing;TI;;0099;;\n\
        Dr. Dosen;dosen@uji.test;kaprodi;TI;;;;\n\
        Dekan Baru;dekan@uji.test;dekan;;Fakultas A;;;\n\
        Nama Baru;lama@uji.test;baa;;;;;\n\
        PIC;pic@mitra.test;rektor;;;;;\n\
        Mhs;mhs@uji.test;mahasiswa;;;;;\n\
        Salah Prodi;x@uji.test;kaprodi;ZZ;;;;\n\
        Tanpa NIDN;y@uji.test;dosen_pembimbing;TI;;;;\n\
        NIDN Dipakai;z@uji.test;dosen_pembimbing;TI;;0099;;\n\
        Email Rusak;bukan-email;rektor;;;;;\n";
    let sebelum = angka(&pool, "SELECT count(*) FROM pengguna").await;

    let r = impor_pengguna(&pool, &it, "pratinjau", csv).await;
    assert_eq!(r.status, 200);
    let pratinjau = r.json();
    assert_eq!(pratinjau["diterapkan"], false);
    let nomor = |v: &Value, k: &str| -> Vec<i64> {
        v[k].as_array()
            .unwrap()
            .iter()
            .map(|b| b["nomor"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(nomor(&pratinjau, "diterima"), [2, 3, 4, 5]);
    assert_eq!(nomor(&pratinjau, "ditolak"), [6, 7, 8, 9, 10, 11]);
    // Pratinjau tidak menyimpan apa pun, juga catatan audit.
    assert_eq!(angka(&pool, "SELECT count(*) FROM pengguna").await, sebelum);
    assert_eq!(angka(&pool, "SELECT count(*) FROM dosen").await, 0);
    assert_eq!(angka(&pool, "SELECT count(*) FROM peran_pengguna").await, 1);
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi <> 'masuk'"
        )
        .await,
        0
    );

    let h = impor_pengguna(&pool, &it, "terapkan", csv).await.json();
    assert_eq!(h["diterapkan"], true);
    assert_eq!(h["diterima"], pratinjau["diterima"]);
    assert_eq!(h["ditolak"], pratinjau["ditolak"]);
    // Dua pengguna baru (dosen, dekan); baris yang ditolak tidak meninggalkan akun.
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM pengguna").await,
        sebelum + 2
    );
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM dosen WHERE nidn = '0099'").await,
        1
    );
    assert_eq!(angka(&pool, "SELECT count(*) FROM peran_pengguna").await, 5);
    let nama: String =
        sqlx::query_scalar("SELECT nama FROM pengguna WHERE email = 'lama@uji.test'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(nama, "Nama Lama");
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'daftarkan_pengguna'"
        )
        .await,
        2
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'impor_pengguna'"
        )
        .await,
        1
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM riwayat_status WHERE aksi = 'beri_peran'"
        )
        .await,
        4
    );

    // Impor ulang berkas yang sama tidak mengubah apa pun.
    let ulang = impor_pengguna(&pool, &it, "terapkan", csv).await.json();
    for baris in ulang["diterima"].as_array().unwrap() {
        assert!(
            baris["keterangan"]
                .as_str()
                .unwrap()
                .contains("tidak berubah"),
            "{baris}"
        );
    }
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM riwayat_status WHERE aksi = 'beri_peran'"
        )
        .await,
        4
    );

    for rusak in ["nama,email\nA,a@uji.test\n", "nama,email,peran\n"] {
        assert_eq!(
            impor_pengguna(&pool, &it, "pratinjau", rusak).await.status,
            422
        );
    }
}

// ---------------------------------------------------------------- Sinkron SIAKAD

const JUDUL: &str = "nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif";

async fn status_sinkron(pool: &PgPool, ubah: &[(&str, &str)]) -> Status {
    status(pool, ubah).dengan_db_sinkron(pool_sebagai(pool, "immersion_sinkron").await)
}

#[sqlx::test]
async fn unggah_siakad_pratinjau_lalu_terapkan_oleh_baa(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    let (baa_id, baa) = akun(&pool, "baa@uji.test", "baa").await;
    let st = status_sinkron(&pool, &[]).await;
    let csv = format!("{JUDUL},email\n2201,Ani,TI,5,\"3,75\",100,aktif,Ani@Kampus.test\n2202,Budi,XX,5,3.0,90,aktif,\n2203,Cici,TI,5,3.0,90,aktif,tanpa-at\n");

    let r = unggah(
        st.clone(),
        "/api/siakad/sinkron?mode=pratinjau&nama=a.csv",
        &baa,
        &csv,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());
    let h = r.json();
    assert_eq!(h["diterapkan"], false);
    assert_eq!(h["hasil"]["dibuat"], 1);
    assert_eq!(h["hasil"]["ditolak"].as_array().unwrap().len(), 2);
    assert_eq!(
        h["hasil"]["perubahan"][0],
        json!({ "nim": "2201", "nama": "Ani", "jenis": "baru", "kolom": [] })
    );
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM mahasiswa_siakad").await,
        0
    );
    assert_eq!(
        angka(
            &pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'sinkron_siakad'"
        )
        .await,
        0
    );

    let r = unggah(
        st.clone(),
        "/api/siakad/sinkron?mode=terapkan&nama=a.csv",
        &baa,
        &csv,
    )
    .await;
    assert_eq!(r.status, 200);
    let email: Option<String> =
        sqlx::query_scalar("SELECT email FROM mahasiswa_siakad WHERE nim = '2201'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(email.as_deref(), Some("ani@kampus.test"));
    let (pelaku, peran, nilai): (Uuid, String, Value) = sqlx::query_as(
        "SELECT pelaku_id, peran::text, nilai_baru FROM jejak_audit WHERE aksi = 'sinkron_siakad'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((pelaku, peran.as_str()), (baa_id, "baa"));
    assert_eq!(nilai["sumber"], "unggahan: a.csv");

    // CSV tanpa kolom email mempertahankan email; pratinjau hanya menyebut nama kolom yang berubah, tanpa nilainya.
    let naik = format!("{JUDUL}\n2201,Ani,TI,5,3.91,101,aktif\n");
    let r = unggah(
        st.clone(),
        "/api/siakad/sinkron?mode=pratinjau",
        &baa,
        &naik,
    )
    .await;
    assert_eq!(
        r.json()["hasil"]["perubahan"][0]["kolom"],
        json!(["ipk", "sks_lulus"])
    );
    assert!(!String::from_utf8_lossy(&r.body).contains("3.91"));
    unggah(st, "/api/siakad/sinkron?mode=terapkan", &baa, &naik).await;
    let (email, sks): (Option<String>, i16) =
        sqlx::query_as("SELECT email, sks_lulus FROM mahasiswa_siakad WHERE nim = '2201'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((email.as_deref(), sks), (Some("ani@kampus.test"), 101));

    let lihat = minta_json(&pool, "GET", "/api/siakad/sinkron", &baa, None)
        .await
        .json();
    assert_eq!(lihat["jumlah_mahasiswa"], 1);
    assert_eq!(lihat["impor_terakhir"]["oleh"], "baa@uji.test");
    assert_eq!(lihat["impor_terakhir"]["diperbarui"], 1);
    assert!(lihat["terakhir_pada"].is_string());
}

#[sqlx::test]
async fn sinkron_siakad_hanya_baa_dan_biro_it(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    sqlx::query("INSERT INTO mitra (nama, jenis, status) VALUES ('Mitra', 'industri', 'aktif')")
        .execute(&pool)
        .await
        .unwrap();
    let st = status_sinkron(&pool, &[]).await;
    let csv = format!("{JUDUL}\n1,A,TI,1,3.0,90,aktif\n");
    for (i, peran) in SEMUA_PERAN.iter().enumerate() {
        let (_, sesi) = akun(&pool, &format!("s{i}@uji.test"), peran).await;
        let boleh = matches!(*peran, "baa" | "biro_it");
        let lihat = minta_json(&pool, "GET", "/api/siakad/sinkron", &sesi, None).await;
        assert_eq!(
            lihat.status.as_u16(),
            if boleh { 200 } else { 403 },
            "{peran}"
        );
        let kirim = unggah(
            st.clone(),
            "/api/siakad/sinkron?mode=pratinjau",
            &sesi,
            &csv,
        )
        .await;
        assert_eq!(
            kirim.status.as_u16(),
            if boleh { 200 } else { 403 },
            "{peran}"
        );
    }
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM mahasiswa_siakad").await,
        0
    );
}

#[sqlx::test]
async fn unggah_siakad_ditolak_bila_folder_aktif_koneksi_kosong_atau_berkas_rusak(pool: PgPool) {
    buat_prodi(&pool, "TI", "Fakultas A").await;
    let (_, it) = akun(&pool, "it@uji.test", "biro_it").await;
    let csv = format!("{JUDUL}\n1,A,TI,1,3.0,90,aktif\n");
    let path = "/api/siakad/sinkron?mode=terapkan";

    // Sinkron folder aktif: unggahan dimatikan supaya hanya ada satu pintu.
    let folder = status_sinkron(
        &pool,
        &[
            ("SIAKAD_CSV_DIR", "/data/siakad"),
            ("DATABASE_URL_SINKRON", "postgres://x:x@127.0.0.1:1/x"),
        ],
    )
    .await;
    let r = unggah(folder, path, &it, &csv).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("folder"));

    let r = unggah(status(&pool, &[]), path, &it, &csv).await;
    assert_eq!(r.status, 503);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("DATABASE_URL_SINKRON"));

    let st = status_sinkron(&pool, &[]).await;
    for rusak in ["nim,nama\n1,A\n", JUDUL] {
        assert_eq!(
            unggah(st.clone(), path, &it, rusak).await.status,
            422,
            "{rusak}"
        );
    }
    let biner = Request::post(path)
        .header("cookie", format!("sesi={}; csrf={}", it.token, it.csrf))
        .header("x-csrf-token", it.csrf.as_str())
        .body(Body::from(vec![0xffu8, 0xfe, 0x00, 0x41]))
        .unwrap();
    assert_eq!(kirim(&bangun_router(st.clone()), biner).await.status, 422);
    let besar = format!("{JUDUL}\n{}", "x".repeat(5 * 1024 * 1024));
    assert_eq!(unggah(st.clone(), path, &it, &besar).await.status, 413);
    // Tanpa sesi ditolak.
    let tanpa_sesi = minta("POST", path, None, None);
    assert_eq!(kirim(&bangun_router(st), tanpa_sesi).await.status, 401);
    assert_eq!(
        angka(&pool, "SELECT count(*) FROM mahasiswa_siakad").await,
        0
    );
}
