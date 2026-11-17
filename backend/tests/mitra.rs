//! Tes M3: Mitra, PKS, job kedaluwarsa, dan peringatan 90 hari. Butuh PostgreSQL.

mod common;

use common::{kirim_json, panggil, pengguna_dengan_sesi, status, Sesi};
use immersion_backend::{
    app::bangun_router,
    jobs::{kedaluwarsakan_pks, HasilKedaluwarsa},
};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    bks: Sesi,
    staf: Sesi,
    mahasiswa: Sesi,
    pic_a: Sesi,
    pic_b: Sesi,
    mitra_a: Uuid,
    mitra_b: Uuid,
}

async fn mitra_sql(pool: &PgPool, nama: &str, status: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', $2::status_mitra) RETURNING id",
    )
    .bind(nama)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// PKS langsung di basis data; tanggal sebagai selisih hari dari hari ini (WIB).
async fn pks_sql(
    pool: &PgPool,
    mitra: Uuid,
    nomor: &str,
    status: &str,
    mulai: i32,
    berakhir: i32,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, $2, (now() AT TIME ZONE 'Asia/Jakarta')::date + $3, (now() AT TIME ZONE 'Asia/Jakarta')::date + $4, $5::status_pks)
         RETURNING id",
    )
    .bind(mitra)
    .bind(nomor)
    .bind(mulai)
    .bind(berakhir)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn dunia(pool: PgPool) -> Dunia {
    let mitra_a = mitra_sql(&pool, "Mitra A", "diundang").await;
    let mitra_b = mitra_sql(&pool, "Mitra B", "diundang").await;
    let (_, bks) = pengguna_dengan_sesi(
        &pool,
        "bks@uji.test",
        "kampus",
        &[("biro_kerja_sama", None, None)],
    )
    .await;
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (_, mahasiswa) =
        pengguna_dengan_sesi(&pool, "m@uji.test", "kampus", &[("mahasiswa", None, None)]).await;
    let (_, pic_a) = pengguna_dengan_sesi(
        &pool,
        "pic-a@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_a))],
    )
    .await;
    let (_, pic_b) = pengguna_dengan_sesi(
        &pool,
        "pic-b@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_b))],
    )
    .await;
    Dunia {
        pool,
        bks,
        staf,
        mahasiswa,
        pic_a,
        pic_b,
        mitra_a,
        mitra_b,
    }
}

fn profil_lengkap() -> Value {
    json!({
        "alamat": "Jl. Merdeka 1, Jakarta",
        "latitude": -6.2,
        "longitude": 106.8,
        "kontak_nama": "Budi",
        "kontak_email": "budi@mitra.test",
        "kontak_telepon": "0812"
    })
}

fn pesan(r: &common::Respons) -> String {
    r.json()["pesan"].as_str().unwrap_or_default().to_string()
}

async fn status_mitra(d: &Dunia, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM mitra WHERE id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn status_pks(d: &Dunia, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM pks WHERE id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn riwayat(d: &Dunia, entitas: &str, id: Uuid) -> Vec<(String, String, Option<Uuid>)> {
    sqlx::query_as("SELECT aksi, ke_status, pelaku_id FROM riwayat_status WHERE entitas = $1 AND entitas_id = $2 ORDER BY id")
        .bind(entitas)
        .bind(id)
        .fetch_all(&d.pool)
        .await
        .unwrap()
}

// ------------------------------------------------------------------ mengundang mitra

#[sqlx::test(migrations = "./migrations")]
async fn hanya_bks_mengundang_mitra_dan_akun_pic_dapat_dipakai_masuk(pool: PgPool) {
    let d = dunia(pool).await;
    let body = json!({ "nama": "PT Baru", "jenis": "industri", "pic_nama": "Sari", "pic_email": "sari@ptbaru.test" });

    for (sesi, nama) in [
        (&d.staf, "staf"),
        (&d.mahasiswa, "mahasiswa"),
        (&d.pic_a, "pic"),
    ] {
        assert_eq!(
            panggil(&d.pool, "POST", "/api/mitra", sesi, Some(body.clone()))
                .await
                .status,
            403,
            "{nama}"
        );
    }

    let r = panggil(&d.pool, "POST", "/api/mitra", &d.bks, Some(body.clone())).await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    let j = r.json();
    assert_eq!(j["mitra"]["status"], "diundang");
    let sandi = j["kata_sandi_sementara"].as_str().unwrap().to_string();
    assert_eq!(sandi.len(), 16);

    // Disimpan sebagai Argon2id, tidak pernah polos; dan tidak muncul di audit.
    let (hash, tipe): (String, String) = sqlx::query_as(
        "SELECT kata_sandi_hash, tipe::text FROM pengguna WHERE email = 'sari@ptbaru.test'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert_eq!(tipe, "mitra");
    let audit: String = sqlx::query_scalar(
        "SELECT string_agg(nilai_baru::text, ' ') FROM jejak_audit WHERE aksi = 'undang_mitra'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(
        !audit.contains(&sandi),
        "kata sandi sementara tidak boleh ada di audit"
    );
    let peran: (String, Uuid) = sqlx::query_as(
        "SELECT pp.peran::text, pp.mitra_id FROM peran_pengguna pp JOIN pengguna p ON p.id = pp.pengguna_id WHERE p.email = 'sari@ptbaru.test'")
        .fetch_one(&d.pool).await.unwrap();
    assert_eq!(peran.0, "pic_mitra");
    assert_eq!(peran.1.to_string(), j["mitra"]["id"].as_str().unwrap());

    // Kata sandi sementara benar-benar bisa dipakai pada langkah pertama login mitra.
    let router = bangun_router(status(&d.pool, &[]));
    let masuk = common::kirim(
        &router,
        kirim_json(
            "POST",
            "/api/auth/mitra/masuk",
            &json!({ "email": "sari@ptbaru.test", "kata_sandi": sandi }).to_string(),
        ),
    )
    .await;
    assert_eq!(
        masuk.status,
        200,
        "{}",
        String::from_utf8_lossy(&masuk.body)
    );
    assert_eq!(masuk.json()["langkah"], "otp");

    // Email sama (tanpa membedakan huruf besar) ditolak; email dan nama dicek.
    let dobel = panggil(&d.pool, "POST", "/api/mitra", &d.bks, Some(json!({ "nama": "PT Lain", "jenis": "desa", "pic_nama": "X", "pic_email": "SARI@ptbaru.test" }))).await;
    assert_eq!(dobel.status, 409);
    let rusak = panggil(&d.pool, "POST", "/api/mitra", &d.bks, Some(json!({ "nama": "PT Lain", "jenis": "desa", "pic_nama": "X", "pic_email": "bukan-email" }))).await;
    assert_eq!(rusak.status, 422);
    let kosong = panggil(
        &d.pool,
        "POST",
        "/api/mitra",
        &d.bks,
        Some(json!({ "nama": "  ", "jenis": "desa", "pic_nama": "X", "pic_email": "x@y.test" })),
    )
    .await;
    assert_eq!(kosong.status, 422);
    // Gagal tidak meninggalkan mitra yatim.
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM mitra WHERE nama = 'PT Lain'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(jumlah, 0);
}

// ------------------------------------------------------------------ cakupan

#[sqlx::test(migrations = "./migrations")]
async fn pic_hanya_melihat_mitranya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    let daftar_pic = panggil(&d.pool, "GET", "/api/mitra", &d.pic_a, None)
        .await
        .json();
    assert_eq!(daftar_pic["total"], 1);
    assert_eq!(daftar_pic["mitra"][0]["nama"], "Mitra A");

    for sesi in [&d.bks, &d.staf] {
        assert_eq!(
            panggil(&d.pool, "GET", "/api/mitra", sesi, None)
                .await
                .json()["total"],
            2
        );
    }
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/mitra/{}", d.mitra_a),
            &d.pic_a,
            None
        )
        .await
        .status,
        200
    );
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/mitra/{}", d.mitra_b),
            &d.pic_a,
            None
        )
        .await
        .status,
        403
    );
    assert_eq!(
        panggil(&d.pool, "GET", "/api/mitra", &d.mahasiswa, None)
            .await
            .status,
        403
    );
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/mitra/{}", Uuid::new_v4()),
            &d.bks,
            None
        )
        .await
        .status,
        404
    );

    // Pencarian dan paginasi.
    let cari = panggil(&d.pool, "GET", "/api/mitra?cari=mitra%20b", &d.bks, None)
        .await
        .json();
    assert_eq!(cari["total"], 1);
    let hal = panggil(
        &d.pool,
        "GET",
        "/api/mitra?ukuran=1&halaman=2",
        &d.bks,
        None,
    )
    .await
    .json();
    assert_eq!(hal["mitra"][0]["nama"], "Mitra B");
}

// ------------------------------------------------------------------ profil oleh PIC

#[sqlx::test(migrations = "./migrations")]
async fn profil_hanya_diisi_pic_mitra_itu_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}/profil", d.mitra_a);

    // BKS, Staf Biro, dan PIC mitra lain tidak boleh mengisi atas nama.
    for (sesi, nama) in [
        (&d.bks, "bks"),
        (&d.staf, "staf"),
        (&d.pic_b, "pic mitra lain"),
    ] {
        assert_eq!(
            panggil(&d.pool, "PUT", &url, sesi, Some(profil_lengkap()))
                .await
                .status,
            403,
            "{nama}"
        );
    }
    assert_eq!(status_mitra(&d, d.mitra_a).await, "diundang");

    // Validasi: semua masalah dilaporkan; koordinat harus berpasangan dan dalam jangkauan.
    let jelek = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.pic_a,
        Some(json!({ "alamat": "", "latitude": -6.2, "kontak_nama": "", "kontak_email": "x" })),
    )
    .await;
    assert_eq!(jelek.status, 422);
    let p = pesan(&jelek);
    assert!(
        p.contains("alamat wajib")
            && p.contains("nama kontak")
            && p.contains("email kontak")
            && p.contains("keduanya"),
        "{p}"
    );
    let luar = panggil(&d.pool, "PUT", &url, &d.pic_a, Some(json!({ "alamat": "a", "latitude": 95.0, "longitude": 10.0, "kontak_nama": "n", "kontak_email": "n@x.test" }))).await;
    assert_eq!(luar.status, 422);
    assert_eq!(status_mitra(&d, d.mitra_a).await, "diundang");

    // Sah: penyimpanan pertama memindahkan status dan tercatat.
    let ok = panggil(&d.pool, "PUT", &url, &d.pic_a, Some(profil_lengkap())).await;
    assert_eq!(ok.status, 200, "{}", String::from_utf8_lossy(&ok.body));
    assert_eq!(ok.json()["status"], "mengisi_profil");
    assert_eq!(ok.json()["alamat"], "Jl. Merdeka 1, Jakarta");
    assert_eq!(ok.json()["latitude"], -6.2);
    let r = riwayat(&d, "mitra", d.mitra_a).await;
    assert_eq!(r.len(), 1);
    assert_eq!(
        (r[0].0.as_str(), r[0].1.as_str()),
        ("isi_profil", "mengisi_profil")
    );
    assert!(r[0].2.is_some());

    // Boleh disunting lagi selama belum diverifikasi, tanpa memindahkan status lagi.
    let lagi = panggil(&d.pool, "PUT", &url, &d.pic_a, Some(json!({ "alamat": "Alamat baru", "kontak_nama": "Budi", "kontak_email": "budi@mitra.test" }))).await;
    assert_eq!(lagi.status, 200);
    assert_eq!(riwayat(&d, "mitra", d.mitra_a).await.len(), 1);

    // Setelah diverifikasi BKS, profil terkunci (409).
    sqlx::query("UPDATE mitra SET status = 'diverifikasi_bks' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        panggil(&d.pool, "PUT", &url, &d.pic_a, Some(profil_lengkap()))
            .await
            .status,
        409
    );
    assert_eq!(
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/mitra/{}/profil", Uuid::new_v4()),
            &d.pic_a,
            Some(profil_lengkap())
        )
        .await
        .status,
        404
    );

    let audit: Vec<String> = sqlx::query_scalar(
        "SELECT aksi FROM jejak_audit WHERE entitas = 'mitra' AND entitas_id = $1 ORDER BY id",
    )
    .bind(d.mitra_a)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        audit,
        vec!["isi_profil", "isi_profil_mitra", "isi_profil_mitra"]
    );
}

// ------------------------------------------------------------------ transisi mitra

#[sqlx::test(migrations = "./migrations")]
async fn verifikasi_mitra_memeriksa_profil_dan_hanya_oleh_bks(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}/aksi", d.mitra_a);
    let verifikasi = || Some(json!({ "aksi": "verifikasi" }));

    // Urutan salah: masih Diundang.
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.bks, verifikasi())
            .await
            .status,
        409
    );

    // Profil belum lengkap: ditolak 422 dengan semua kekurangannya.
    sqlx::query("UPDATE mitra SET status = 'mengisi_profil' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    let kurang = panggil(&d.pool, "POST", &url, &d.bks, verifikasi()).await;
    assert_eq!(kurang.status, 422);
    let p = pesan(&kurang);
    assert!(
        p.contains("alamat") && p.contains("nama kontak") && p.contains("email kontak"),
        "{p}"
    );

    // Peran salah: PIC dan Staf Biro tidak boleh memverifikasi.
    sqlx::query(
        "UPDATE mitra SET alamat = 'a', kontak_nama = 'n', kontak_email = 'n@x.test' WHERE id = $1",
    )
    .bind(d.mitra_a)
    .execute(&d.pool)
    .await
    .unwrap();
    for sesi in [&d.pic_a, &d.staf, &d.mahasiswa] {
        assert_eq!(
            panggil(&d.pool, "POST", &url, sesi, verifikasi())
                .await
                .status,
            403
        );
    }
    assert_eq!(status_mitra(&d, d.mitra_a).await, "mengisi_profil");

    let ok = panggil(&d.pool, "POST", &url, &d.bks, verifikasi()).await;
    assert_eq!(ok.status, 200, "{}", String::from_utf8_lossy(&ok.body));
    assert_eq!(ok.json()["status"], "diverifikasi_bks");
    let r = riwayat(&d, "mitra", d.mitra_a).await;
    assert_eq!(
        (r[0].0.as_str(), r[0].1.as_str()),
        ("verifikasi", "diverifikasi_bks")
    );
    assert!(r[0].2.is_some());

    // Diulang: sudah lewat titik itu (409).
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.bks, verifikasi())
            .await
            .status,
        409
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn mitra_baru_aktif_bila_ada_pks_berlaku_dan_status_tidak_bisa_dikirim_klien(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}/aksi", d.mitra_a);
    let aktifkan = || Some(json!({ "aksi": "aktifkan" }));

    // Urutan salah dari Diundang dan Mengisi Profil.
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.bks, aktifkan())
            .await
            .status,
        409
    );
    sqlx::query("UPDATE mitra SET status = 'mengisi_profil' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.bks, aktifkan())
            .await
            .status,
        409
    );

    sqlx::query("UPDATE mitra SET status = 'diverifikasi_bks' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    // Peran salah.
    for sesi in [&d.pic_a, &d.staf] {
        assert_eq!(
            panggil(&d.pool, "POST", &url, sesi, aktifkan())
                .await
                .status,
            403
        );
    }
    // Tanpa PKS berlaku: prasyarat belum terpenuhi.
    let tanpa = panggil(&d.pool, "POST", &url, &d.bks, aktifkan()).await;
    assert_eq!(tanpa.status, 422);
    assert!(pesan(&tanpa).contains("PKS"), "{}", pesan(&tanpa));
    // PKS yang sudah lewat tidak dihitung.
    pks_sql(&d.pool, d.mitra_a, "LAMA", "berlaku", -400, -10).await;
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.bks, aktifkan())
            .await
            .status,
        422
    );

    pks_sql(&d.pool, d.mitra_a, "BARU", "berlaku", -10, 300).await;
    let ok = panggil(&d.pool, "POST", &url, &d.bks, aktifkan()).await;
    assert_eq!(ok.status, 200, "{}", String::from_utf8_lossy(&ok.body));
    assert_eq!(ok.json()["status"], "aktif");

    // Klien tidak bisa mengirim status maupun aksi milik sistem.
    for body in [
        json!({ "status": "aktif" }),
        json!({ "aksi": "nonaktifkan" }),
        json!({ "aksi": "isi_profil" }),
        json!({ "aksi": "verifikasi", "status": "aktif" }),
    ] {
        let r = panggil(&d.pool, "POST", &url, &d.bks, Some(body.clone())).await;
        assert_eq!(r.status, 422, "{body}");
    }
    assert_eq!(status_mitra(&d, d.mitra_a).await, "aktif");
}

#[sqlx::test(migrations = "./migrations")]
async fn mitra_nonaktif_diaktifkan_kembali_setelah_ada_pks_berlaku(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}/aksi", d.mitra_a);
    sqlx::query("UPDATE mitra SET status = 'nonaktif' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url,
            &d.bks,
            Some(json!({ "aksi": "aktifkan" }))
        )
        .await
        .status,
        422
    );
    pks_sql(&d.pool, d.mitra_a, "BARU", "berlaku", -1, 365).await;
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url,
            &d.bks,
            Some(json!({ "aksi": "aktifkan" }))
        )
        .await
        .status,
        200
    );
    assert_eq!(status_mitra(&d, d.mitra_a).await, "aktif");
}

#[sqlx::test(migrations = "./migrations")]
async fn detail_menunjukkan_aksi_sesuai_peran(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}", d.mitra_a);
    let aksi = |j: &Value| -> Vec<String> {
        j["aksi_tersedia"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        aksi(&panggil(&d.pool, "GET", &url, &d.pic_a, None).await.json()),
        vec!["isi_profil"]
    );
    assert!(aksi(&panggil(&d.pool, "GET", &url, &d.bks, None).await.json()).is_empty());
    assert!(aksi(&panggil(&d.pool, "GET", &url, &d.staf, None).await.json()).is_empty());
    sqlx::query("UPDATE mitra SET status = 'mengisi_profil' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        aksi(&panggil(&d.pool, "GET", &url, &d.bks, None).await.json()),
        vec!["verifikasi"]
    );
}

// ------------------------------------------------------------------ PKS

fn body_pks(nomor: &str, mulai: &str, berakhir: &str) -> Option<Value> {
    Some(
        json!({ "nomor": nomor, "ruang_lingkup": "Magang", "tanggal_mulai": mulai, "tanggal_berakhir": berakhir }),
    )
}

#[sqlx::test(migrations = "./migrations")]
async fn pks_dibuat_bks_dan_melewati_urutan_tandatangan_lalu_berlaku(pool: PgPool) {
    let d = dunia(pool).await;
    let buat = format!("/api/mitra/{}/pks", d.mitra_a);

    for sesi in [&d.staf, &d.pic_a, &d.mahasiswa] {
        assert_eq!(
            panggil(
                &d.pool,
                "POST",
                &buat,
                sesi,
                body_pks("N-1", "2030-01-01", "2031-01-01")
            )
            .await
            .status,
            403
        );
    }
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &format!("/api/mitra/{}/pks", Uuid::new_v4()),
            &d.bks,
            body_pks("N-1", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        404
    );
    let terbalik = panggil(
        &d.pool,
        "POST",
        &buat,
        &d.bks,
        body_pks("N-1", "2031-01-01", "2030-01-01"),
    )
    .await;
    assert_eq!(terbalik.status, 422);
    assert!(pesan(&terbalik).contains("setelah tanggal mulai"));
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &buat,
            &d.bks,
            body_pks("N-1", "01/01/2030", "2031-01-01")
        )
        .await
        .status,
        422
    );
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &buat,
            &d.bks,
            body_pks("  ", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        422
    );

    let r = panggil(
        &d.pool,
        "POST",
        &buat,
        &d.bks,
        body_pks("N-1", "2030-01-01", "2031-01-01"),
    )
    .await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    let pks = r.json();
    let id = pks["id"].as_str().unwrap().to_string();
    assert_eq!(pks["status"], "draf");
    assert_eq!(pks["versi"], 1);
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &buat,
            &d.bks,
            body_pks("N-1", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        409,
        "nomor harus unik"
    );

    let aksi = format!("/api/pks/{id}/aksi");
    // Urutan salah: tidak bisa langsung diberlakukan.
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &aksi,
            &d.bks,
            Some(json!({ "aksi": "berlakukan" }))
        )
        .await
        .status,
        409
    );
    // Peran salah.
    for sesi in [&d.staf, &d.pic_a] {
        assert_eq!(
            panggil(
                &d.pool,
                "POST",
                &aksi,
                sesi,
                Some(json!({ "aksi": "tandatangani" }))
            )
            .await
            .status,
            403
        );
    }
    let t = panggil(
        &d.pool,
        "POST",
        &aksi,
        &d.bks,
        Some(json!({ "aksi": "tandatangani" })),
    )
    .await;
    assert_eq!(t.status, 200);
    assert_eq!(t.json()["status"], "ditandatangani");
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &aksi,
            &d.bks,
            Some(json!({ "aksi": "tandatangani" }))
        )
        .await
        .status,
        409
    );
    let b = panggil(
        &d.pool,
        "POST",
        &aksi,
        &d.bks,
        Some(json!({ "aksi": "berlakukan" })),
    )
    .await;
    assert_eq!(b.status, 200);
    assert_eq!(b.json()["status"], "berlaku");
    // Kedaluwarsa hanya milik sistem.
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &aksi,
            &d.bks,
            Some(json!({ "aksi": "kedaluwarsakan" }))
        )
        .await
        .status,
        422
    );

    let uuid: Uuid = id.parse().unwrap();
    let r = riwayat(&d, "pks", uuid).await;
    assert_eq!(
        r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        vec!["tandatangani", "berlakukan"]
    );
    let audit: Vec<String> = sqlx::query_scalar(
        "SELECT aksi FROM jejak_audit WHERE entitas = 'pks' AND entitas_id = $1 ORDER BY id",
    )
    .bind(uuid)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, vec!["buat_pks", "tandatangani", "berlakukan"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn pks_yang_tanggal_berakhirnya_lewat_tidak_bisa_diberlakukan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = pks_sql(&d.pool, d.mitra_a, "LAMA", "ditandatangani", -400, -5).await;
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/pks/{id}/aksi"),
        &d.bks,
        Some(json!({ "aksi": "berlakukan" })),
    )
    .await;
    assert_eq!(r.status, 422);
    assert!(pesan(&r).contains("perpanjangan"), "{}", pesan(&r));
    assert_eq!(status_pks(&d, id).await, "ditandatangani");
}

#[sqlx::test(migrations = "./migrations")]
async fn perpanjangan_adalah_pks_baru_versi_berikutnya_lewat_alur_yang_sama(pool: PgPool) {
    let d = dunia(pool).await;
    let lama = pks_sql(&d.pool, d.mitra_a, "P-1", "berlaku", -300, 60).await;
    let draf = pks_sql(&d.pool, d.mitra_a, "P-0", "draf", 0, 100).await;
    let url = |id: Uuid| format!("/api/pks/{id}/perpanjang");

    // Peran salah, urutan salah (draf belum bisa diperpanjang), tidak ada.
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url(lama),
            &d.staf,
            body_pks("P-2", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        403
    );
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url(draf),
            &d.bks,
            body_pks("P-2", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        409
    );
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url(Uuid::new_v4()),
            &d.bks,
            body_pks("P-2", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        404
    );

    let r = panggil(
        &d.pool,
        "POST",
        &url(lama),
        &d.bks,
        body_pks("P-2", "2030-01-01", "2031-01-01"),
    )
    .await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    let baru = r.json();
    assert_eq!(baru["versi"], 2);
    assert_eq!(baru["status"], "draf");
    assert_eq!(baru["menggantikan_id"], lama.to_string());
    // Yang lama tidak disentuh sampai kedaluwarsa dengan sendirinya.
    assert_eq!(status_pks(&d, lama).await, "berlaku");
    // Satu pengganti saja.
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &url(lama),
            &d.bks,
            body_pks("P-3", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        409
    );

    // Pengganti melewati alur yang sama.
    let id = baru["id"].as_str().unwrap();
    for aksi in ["tandatangani", "berlakukan"] {
        assert_eq!(
            panggil(
                &d.pool,
                "POST",
                &format!("/api/pks/{id}/aksi"),
                &d.bks,
                Some(json!({ "aksi": aksi }))
            )
            .await
            .status,
            200,
            "{aksi}"
        );
    }
}

// ------------------------------------------------------------------ job kedaluwarsa

#[sqlx::test(migrations = "./migrations")]
async fn job_menandai_pks_lewat_tanggal_kedaluwarsa_dan_menonaktifkan_mitra(pool: PgPool) {
    let d = dunia(pool).await;
    sqlx::query("UPDATE mitra SET status = 'aktif' WHERE id IN ($1, $2)")
        .bind(d.mitra_a)
        .bind(d.mitra_b)
        .execute(&d.pool)
        .await
        .unwrap();
    // Mitra A: satu-satunya PKS-nya sudah lewat. Mitra B: PKS lama lewat, tetapi pengganti masih berlaku.
    let a_lewat = pks_sql(&d.pool, d.mitra_a, "A-1", "berlaku", -400, -1).await;
    let b_lewat = pks_sql(&d.pool, d.mitra_b, "B-1", "berlaku", -400, -2).await;
    let b_masih = pks_sql(&d.pool, d.mitra_b, "B-2", "berlaku", -30, 300).await;
    let draf = pks_sql(&d.pool, d.mitra_b, "B-3", "draf", -400, -3).await;

    let h = kedaluwarsakan_pks(&d.pool).await.unwrap();
    assert_eq!(
        h,
        HasilKedaluwarsa {
            pks_kedaluwarsa: 2,
            mitra_dinonaktifkan: 1
        }
    );
    assert_eq!(status_pks(&d, a_lewat).await, "kedaluwarsa");
    assert_eq!(status_pks(&d, b_lewat).await, "kedaluwarsa");
    assert_eq!(status_pks(&d, b_masih).await, "berlaku");
    assert_eq!(
        status_pks(&d, draf).await,
        "draf",
        "hanya PKS berlaku yang bisa kedaluwarsa"
    );
    assert_eq!(status_mitra(&d, d.mitra_a).await, "nonaktif");
    assert_eq!(status_mitra(&d, d.mitra_b).await, "aktif");

    // Tercatat sebagai tindakan sistem (tanpa pelaku) di riwayat dan audit.
    let r = riwayat(&d, "pks", a_lewat).await;
    assert_eq!(
        (r[0].0.as_str(), r[0].1.as_str(), r[0].2),
        ("kedaluwarsakan", "kedaluwarsa", None)
    );
    let r = riwayat(&d, "mitra", d.mitra_a).await;
    assert_eq!(
        (r[0].0.as_str(), r[0].1.as_str(), r[0].2),
        ("nonaktifkan", "nonaktif", None)
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi IN ('kedaluwarsakan', 'nonaktifkan') AND pelaku_id IS NULL")
        .fetch_one(&d.pool).await.unwrap();
    assert_eq!(n, 3);

    // Idempoten: dijalankan lagi tidak mengubah apa pun.
    assert_eq!(
        kedaluwarsakan_pks(&d.pool).await.unwrap(),
        HasilKedaluwarsa::default()
    );
    assert_eq!(riwayat(&d, "pks", a_lewat).await.len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn job_tidak_menyentuh_pks_yang_berakhir_hari_ini(pool: PgPool) {
    let d = dunia(pool).await;
    sqlx::query("UPDATE mitra SET status = 'aktif' WHERE id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    let hari_ini = pks_sql(&d.pool, d.mitra_a, "H-1", "berlaku", -100, 0).await;
    assert_eq!(
        kedaluwarsakan_pks(&d.pool).await.unwrap(),
        HasilKedaluwarsa::default()
    );
    assert_eq!(status_pks(&d, hari_ini).await, "berlaku");
    assert_eq!(status_mitra(&d, d.mitra_a).await, "aktif");
}

// ------------------------------------------------------------------ peringatan 90 hari

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_90_hari_hanya_pks_berlaku_yang_segera_berakhir(pool: PgPool) {
    let d = dunia(pool).await;
    let dekat = pks_sql(&d.pool, d.mitra_a, "DEKAT", "berlaku", -300, 30).await;
    pks_sql(&d.pool, d.mitra_a, "BATAS", "berlaku", -300, 90).await;
    pks_sql(&d.pool, d.mitra_a, "JAUH", "berlaku", -100, 91).await;
    pks_sql(&d.pool, d.mitra_a, "LEWAT", "berlaku", -400, -1).await;
    pks_sql(&d.pool, d.mitra_a, "DRAF", "draf", -10, 20).await;
    pks_sql(&d.pool, d.mitra_b, "MILIK-B", "berlaku", -300, 10).await;

    let j = panggil(&d.pool, "GET", "/api/pks/akan-berakhir", &d.bks, None)
        .await
        .json();
    let nomor: Vec<&str> = j
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["nomor"].as_str().unwrap())
        .collect();
    assert_eq!(
        nomor,
        vec!["MILIK-B", "DEKAT", "BATAS"],
        "terdekat dulu; hanya berlaku dan <= 90 hari"
    );
    assert_eq!(j[0]["sisa_hari"], 10);
    assert_eq!(j[1]["sisa_hari"], 30);
    assert_eq!(j[1]["sudah_diperpanjang"], false);

    // PIC hanya melihat milik mitranya; peran tak berkaitan ditolak.
    let a = panggil(&d.pool, "GET", "/api/pks/akan-berakhir", &d.pic_a, None)
        .await
        .json();
    assert_eq!(a.as_array().unwrap().len(), 2);
    let b = panggil(&d.pool, "GET", "/api/pks/akan-berakhir", &d.pic_b, None)
        .await
        .json();
    assert_eq!(b[0]["nomor"], "MILIK-B");
    assert_eq!(
        panggil(&d.pool, "GET", "/api/pks/akan-berakhir", &d.mahasiswa, None)
            .await
            .status,
        403
    );

    // Setelah diperpanjang, peringatannya menandai bahwa pengganti sudah ada.
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            &format!("/api/pks/{dekat}/perpanjang"),
            &d.bks,
            body_pks("DEKAT-2", "2030-01-01", "2031-01-01")
        )
        .await
        .status,
        201
    );
    let j = panggil(&d.pool, "GET", "/api/pks/akan-berakhir", &d.bks, None)
        .await
        .json();
    let dekat_baris = j
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["nomor"] == "DEKAT")
        .unwrap();
    assert_eq!(dekat_baris["sudah_diperpanjang"], true);
}
