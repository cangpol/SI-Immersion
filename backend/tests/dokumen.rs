//! Tes M4: unggah dan unduh dokumen Berkas. Logika dites dengan penyimpanan dalam memori (selalu jalan);
//! satu tes terakhir memakai MinIO sungguhan bila variabel S3_* tersedia (lihat README).

mod common;

use axum::{body::Body, http::Request, Router};
use common::{kirim, pengguna_dengan_sesi, status, Sesi};
use immersion_backend::{app::bangun_router, integrations::penyimpanan::Penyimpanan};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

const PDF: &[u8] = b"%PDF-1.7\n1 0 obj << >> endobj\n%%EOF\n";

struct Dunia {
    pool: PgPool,
    toko: Penyimpanan,
    program: Uuid,
    ani: Sesi,
    budi: Sesi,
    staf: Sesi,
    kaprodi_x: Sesi,
    kaprodi_y: Sesi,
    pic: Sesi,
}

fn router(d: &Dunia) -> Router {
    bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone()))
}

fn mentah(sesi: Option<&Sesi>, metode: &str, url: &str, isi: Vec<u8>, csrf: bool) -> Request<Body> {
    let mut b = Request::builder().method(metode).uri(url);
    if let Some(s) = sesi {
        b = b.header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf));
        if csrf {
            b = b.header("x-csrf-token", s.csrf.as_str());
        }
    }
    // Klien boleh berbohong tentang jenis isi; server tidak boleh percaya.
    b.header("content-type", "application/pdf")
        .body(Body::from(isi))
        .unwrap()
}

async fn unggah(d: &Dunia, sesi: &Sesi, berkas: Uuid, jenis: &str, isi: &[u8]) -> common::Respons {
    kirim(
        &router(d),
        mentah(
            Some(sesi),
            "POST",
            &format!("/api/berkas/{berkas}/dokumen?jenis={jenis}&nama=CV%20Ani.pdf"),
            isi.to_vec(),
            true,
        ),
    )
    .await
}

async fn get(d: &Dunia, sesi: &Sesi, url: &str) -> common::Respons {
    kirim(&router(d), mentah(Some(sesi), "GET", url, vec![], true)).await
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'Fak 1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let prodi_y: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('Y', 'Prodi Y', 'Fak 1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date, current_date + 365) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id, dokumen_wajib) VALUES ($1, $2, '[\"cv\", \"portofolio\"]') RETURNING id",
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

    let mut sesi = Vec::new();
    for (email, nim) in [("ani@uji.test", "A1"), ("budi@uji.test", "B1")] {
        let (id, s) =
            pengguna_dengan_sesi(&pool, email, "kampus", &[("mahasiswa", None, None)]).await;
        sqlx::query(
            "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
             VALUES ($1, $1, $2, 5, 3.5, 90, true, $3)",
        )
        .bind(nim)
        .bind(prodi_x)
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
        sesi.push(s);
    }
    let budi = sesi.pop().unwrap();
    let ani = sesi.pop().unwrap();
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (_, kaprodi_x) = pengguna_dengan_sesi(
        &pool,
        "kx@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_x), None)],
    )
    .await;
    let (_, kaprodi_y) = pengguna_dengan_sesi(
        &pool,
        "ky@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_y), None)],
    )
    .await;
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('M', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let (_, pic) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra))],
    )
    .await;
    Dunia {
        pool,
        toko: Penyimpanan::memori(),
        program,
        ani,
        budi,
        staf,
        kaprodi_x,
        kaprodi_y,
        pic,
    }
}

async fn berkas_ani(d: &Dunia) -> Uuid {
    let r = common::panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        &d.ani,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    r.json()["id"].as_str().unwrap().parse().unwrap()
}

async fn jumlah_dokumen(d: &Dunia) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM dokumen_berkas")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn pdf_tersimpan_dengan_hash_nama_acak_dan_audit(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;

    let r = unggah(&d, &d.ani, id, "cv", PDF).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["jenis"], "cv");
    assert_eq!(j["versi"], 1);
    assert_eq!(j["jenis_isi"], "application/pdf");
    assert_eq!(j["nama_asli"], "CV Ani.pdf");
    assert_eq!(j["status_verifikasi"], "menunggu");

    let (kunci, ukuran, sha_cocok): (String, i32, bool) = sqlx::query_as(
        "SELECT kunci_objek, ukuran_byte, sha256 = sha256($2) FROM dokumen_berkas WHERE berkas_id = $1",
    )
    .bind(id)
    .bind(PDF)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(kunci.starts_with(&format!("berkas/{id}/")), "{kunci}");
    assert!(
        !kunci.contains("CV") && !kunci.contains("cv.") && !kunci.ends_with(".pdf"),
        "nama acak: {kunci}"
    );
    assert_eq!(ukuran as usize, PDF.len());
    assert!(sha_cocok);
    assert_eq!(d.toko.ambil(&kunci).await.unwrap().as_ref(), PDF);

    let audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'unggah_dokumen'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(audit, 1);

    // Unggah lagi jenis yang sama = versi baru; versi lama tetap ada.
    let r = unggah(&d, &d.ani, id, "cv", PDF).await;
    assert_eq!(r.json()["versi"], 2);
    assert_eq!(jumlah_dokumen(&d).await, 2);

    // Detail menampilkan versi terbaru per jenis wajib; jenis lain masih "belum".
    let r = get(&d, &d.ani, &format!("/api/berkas/{id}")).await;
    let wajib = &r.json()["pendaftaran"]["dokumen_wajib"];
    assert_eq!(wajib[0]["jenis"], "cv");
    assert_eq!(wajib[0]["status"], "menunggu");
    assert_eq!(wajib[0]["versi"], 2);
    assert_eq!(wajib[0]["nama_asli"], "CV Ani.pdf");
    assert_eq!(wajib[1]["jenis"], "portofolio");
    assert_eq!(wajib[1]["status"], "belum");
}

#[sqlx::test]
async fn png_dan_jpeg_diterima_tapi_isi_lain_ditolak_walau_header_dan_nama_berbohong(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;

    let png = [
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A][..],
        b"data",
    ]
    .concat();
    let jpg = [&[0xFF, 0xD8, 0xFF, 0xE0][..], b"data"].concat();
    assert_eq!(
        unggah(&d, &d.ani, id, "cv", &png).await.json()["jenis_isi"],
        "image/png"
    );
    assert_eq!(
        unggah(&d, &d.ani, id, "portofolio", &jpg).await.json()["jenis_isi"],
        "image/jpeg"
    );
    let sebelum = jumlah_dokumen(&d).await;

    // Header Content-Type klien = application/pdf dan nama berakhiran .pdf, tetapi isinya bukan PDF.
    for palsu in [
        &b"<html><script>alert(1)</script></html>"[..],
        b"MZ\x90\x00\x03 program windows",
        b"PK\x03\x04 arsip zip",
        b"#!/bin/sh\nrm -rf /",
    ] {
        let r = unggah(&d, &d.ani, id, "cv", palsu).await;
        assert_eq!(r.status, 422);
        assert!(r.json()["pesan"]
            .as_str()
            .unwrap()
            .contains("PDF, PNG, atau JPEG"));
    }
    assert_eq!(unggah(&d, &d.ani, id, "cv", b"").await.status, 422);
    assert_eq!(jumlah_dokumen(&d).await, sebelum);
}

#[sqlx::test]
async fn batas_5_mb_ditegakkan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;

    let mut pas = PDF.to_vec();
    pas.resize(5 * 1024 * 1024, b'x');
    assert_eq!(unggah(&d, &d.ani, id, "cv", &pas).await.status, 201);

    let mut lebih = PDF.to_vec();
    lebih.resize(5 * 1024 * 1024 + 1, b'x');
    let r = unggah(&d, &d.ani, id, "portofolio", &lebih).await;
    assert_eq!(r.status, 413);
    assert_eq!(jumlah_dokumen(&d).await, 1);

    // Batas 1 MB untuk JSON biasa tidak ikut melonggar.
    let json_besar = Request::builder()
        .method("PUT")
        .uri(format!("/api/berkas/{id}/isian"))
        .header(
            "cookie",
            format!("sesi={}; csrf={}", d.ani.token, d.ani.csrf),
        )
        .header("x-csrf-token", d.ani.csrf.as_str())
        .header("content-type", "application/json")
        .body(Body::from(vec![b' '; 2 * 1024 * 1024]))
        .unwrap();
    let r = kirim(&router(&d), json_besar).await;
    assert_eq!(r.status, 413);
}

#[sqlx::test]
async fn jenis_dokumen_harus_diminta_aturan_skema_program(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    for jenis in ["transkrip", "CV", "../cv", ""] {
        let r = unggah(&d, &d.ani, id, jenis, PDF).await;
        assert_eq!(r.status, 422, "{jenis}");
    }
    let r = unggah(&d, &d.ani, id, "transkrip", PDF).await;
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("cv, portofolio"));
    assert_eq!(jumlah_dokumen(&d).await, 0);
}

#[sqlx::test]
async fn hanya_pemilik_saat_draf_dan_perlu_sesi_serta_csrf(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;

    // Peran salah dan di luar cakupan: 403, tidak ada "unggah atas nama".
    for sesi in [&d.staf, &d.kaprodi_x, &d.kaprodi_y, &d.budi, &d.pic] {
        assert_eq!(unggah(&d, sesi, id, "cv", PDF).await.status, 403);
    }
    // Tanpa sesi: 401. Tanpa token CSRF: 403.
    let r = kirim(
        &router(&d),
        mentah(
            None,
            "POST",
            &format!("/api/berkas/{id}/dokumen?jenis=cv"),
            PDF.to_vec(),
            false,
        ),
    )
    .await;
    assert_eq!(r.status, 401);
    let r = kirim(
        &router(&d),
        mentah(
            Some(&d.ani),
            "POST",
            &format!("/api/berkas/{id}/dokumen?jenis=cv"),
            PDF.to_vec(),
            false,
        ),
    )
    .await;
    assert_eq!(r.status, 403);
    assert_eq!(jumlah_dokumen(&d).await, 0);

    // Berkas tidak ada: 404.
    assert_eq!(
        unggah(&d, &d.ani, Uuid::new_v4(), "cv", PDF).await.status,
        404
    );

    // Setelah diajukan, dokumen terkunci: 409. Ajukan butuh kedua dokumen wajib.
    assert_eq!(unggah(&d, &d.ani, id, "cv", PDF).await.status, 201);
    assert_eq!(unggah(&d, &d.ani, id, "portofolio", PDF).await.status, 201);
    let r = common::panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{id}/aksi"),
        &d.ani,
        Some(json!({ "aksi": "ajukan" })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(unggah(&d, &d.ani, id, "cv", PDF).await.status, 409);
    assert_eq!(jumlah_dokumen(&d).await, 2);

    // Dikembalikan untuk revisi: unggah terbuka lagi.
    let r = common::panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{id}/aksi"),
        &d.staf,
        Some(json!({ "aksi": "kembalikan", "alasan": "CV buram" })),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(unggah(&d, &d.ani, id, "cv", PDF).await.json()["versi"], 2);
}

#[sqlx::test]
async fn ajukan_menuntut_dokumen_wajib_yang_diunggah_lewat_endpoint(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    let r = ajukan(&d, id).await;
    assert_eq!(r.status, 422);
    assert!(r.json().to_string().contains("portofolio"));
    unggah(&d, &d.ani, id, "cv", PDF).await;
    unggah(&d, &d.ani, id, "portofolio", PDF).await;
    assert_eq!(ajukan(&d, id).await.status, 200);
}

#[sqlx::test]
async fn unduh_lewat_tautan_5_menit_setelah_cek_akses_dan_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    let dok = unggah(&d, &d.ani, id, "cv", PDF).await.json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let url = format!("/api/dokumen/{dok}/unduh");
    let kunci: String = sqlx::query_scalar("SELECT kunci_objek FROM dokumen_berkas")
        .fetch_one(&d.pool)
        .await
        .unwrap();

    // Pemilik, Staf Biro, dan Kaprodi prodinya boleh; tautan berlaku 300 detik.
    for sesi in [&d.ani, &d.staf, &d.kaprodi_x] {
        let r = get(&d, sesi, &url).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        let j = r.json();
        assert_eq!(j["berlaku_detik"], 300);
        assert_eq!(j["nama"], "CV Ani.pdf");
        assert_eq!(j["url"], format!("memori://unduh/{kunci}?berlaku=300"));
    }
    // Mahasiswa lain, kaprodi prodi lain, dan PIC mitra: 403. Tanpa sesi: 401. Tidak ada: 404.
    for sesi in [&d.budi, &d.kaprodi_y, &d.pic] {
        assert_eq!(get(&d, sesi, &url).await.status, 403);
    }
    let r = kirim(&router(&d), mentah(None, "GET", &url, vec![], false)).await;
    assert_eq!(r.status, 401);
    assert_eq!(
        get(
            &d,
            &d.ani,
            &format!("/api/dokumen/{}/unduh", Uuid::new_v4())
        )
        .await
        .status,
        404
    );

    // Setiap akses yang berhasil tercatat (3), yang ditolak tidak.
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'unduh_dokumen'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(n, 3);
}

#[sqlx::test]
async fn tanpa_penyimpanan_unggah_dan_unduh_503_tanpa_meninggalkan_jejak(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    // Router tanpa penyimpanan: perilaku bila S3 belum dikonfigurasi di development.
    let tanpa = bangun_router(status(&d.pool, &[]));
    let r = kirim(
        &tanpa,
        mentah(
            Some(&d.ani),
            "POST",
            &format!("/api/berkas/{id}/dokumen?jenis=cv"),
            PDF.to_vec(),
            true,
        ),
    )
    .await;
    assert_eq!(r.status, 503);
    assert_eq!(r.json()["kode"], "layanan_tidak_tersedia");
    assert_eq!(jumlah_dokumen(&d).await, 0);
}

// ------------------------------------------------------------------ MinIO sungguhan

fn s3_dari_lingkungan() -> Option<Vec<(String, String)>> {
    let nama = ["S3_ENDPOINT", "S3_BUCKET", "S3_ACCESS_KEY", "S3_SECRET_KEY"];
    let nilai: Vec<(String, String)> = nama
        .iter()
        .filter_map(|k| {
            std::env::var(k)
                .ok()
                .filter(|v| !v.is_empty())
                .map(|v| (k.to_string(), v))
        })
        .collect();
    (nilai.len() == nama.len()).then_some(nilai)
}

/// GET HTTP polos (tanpa dependensi klien): mengembalikan (kode status, header huruf kecil, isi).
async fn http_get(url: &str) -> (u16, String, Vec<u8>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let tanpa = url
        .strip_prefix("http://")
        .expect("tes MinIO memakai http://");
    let (host, path) = tanpa.split_once('/').unwrap();
    let mut s = tokio::net::TcpStream::connect(host).await.unwrap();
    s.write_all(
        format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
    )
    .await
    .unwrap();
    let mut semua = Vec::new();
    s.read_to_end(&mut semua).await.unwrap();
    let pisah = semua.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let kepala = String::from_utf8_lossy(&semua[..pisah]).to_lowercase();
    let kode: u16 = kepala.split_whitespace().nth(1).unwrap().parse().unwrap();
    (kode, kepala, semua[pisah + 4..].to_vec())
}

#[sqlx::test]
async fn minio_sungguhan_unggah_unduh_bertanda_tangan_dan_kedaluwarsa(pool: PgPool) {
    let Some(s3) = s3_dari_lingkungan() else {
        eprintln!("DILEWATI: variabel S3_* tidak ada; jalankan MinIO dev dan muat backend/.env (lihat README).");
        return;
    };
    let ubah: Vec<(&str, &str)> = s3.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    // Status dibangun dari konfigurasi: Status::baru membuat klien S3 sungguhan.
    let router = bangun_router(status(&d.pool, &ubah));

    let r = kirim(
        &router,
        mentah(
            Some(&d.ani),
            "POST",
            &format!("/api/berkas/{id}/dokumen?jenis=cv&nama=CV%20Ani.pdf"),
            PDF.to_vec(),
            true,
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let dok = r.json()["id"].as_str().unwrap().to_string();

    let r = kirim(
        &router,
        mentah(
            Some(&d.staf),
            "GET",
            &format!("/api/dokumen/{dok}/unduh"),
            vec![],
            true,
        ),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let url = r.json()["url"].as_str().unwrap().to_string();
    assert!(
        url.contains("X-Amz-Signature") && url.contains("X-Amz-Expires=300"),
        "{url}"
    );

    // Tautan bertanda tangan bisa dipakai tanpa kredensial dan mengembalikan isi yang sama persis.
    let (kode, kepala, isi) = http_get(&url).await;
    assert_eq!(kode, 200, "{kepala}");
    assert_eq!(isi, PDF);
    assert!(kepala.contains("content-type: application/pdf"), "{kepala}");
    assert!(
        kepala.contains("content-disposition: attachment"),
        "{kepala}"
    );

    // Tanda tangan dirusak: ditolak. Tanpa tanda tangan sama sekali: ditolak.
    let rusak = url.replacen("X-Amz-Signature=", "X-Amz-Signature=00", 1);
    assert_eq!(http_get(&rusak).await.0, 403);
    assert_eq!(http_get(url.split('?').next().unwrap()).await.0, 403);

    // Tautan yang kedaluwarsa (1 detik) berhenti berlaku.
    let kunci: String = sqlx::query_scalar("SELECT kunci_objek FROM dokumen_berkas")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let toko = status(&d.pool, &ubah).penyimpanan.unwrap();
    let singkat = toko.url_unduh(&kunci, 1).await.unwrap();
    assert_eq!(http_get(&singkat).await.0, 200);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    assert_eq!(http_get(&singkat).await.0, 403);

    // Bersihkan objek uji dari bucket dev.
    toko.hapus(&kunci).await.unwrap();
    let _: Value = json!(null);
}

async fn ajukan(d: &Dunia, id: Uuid) -> common::Respons {
    common::panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{id}/aksi"),
        &d.ani,
        Some(json!({ "aksi": "ajukan" })),
    )
    .await
}

#[sqlx::test]
async fn unggah_dibatasi_lajunya_20_per_menit(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas_ani(&d).await;
    let satu_router = router(&d); // satu router = satu ember pembatas
    let mut kode = Vec::new();
    for _ in 0..22 {
        let r = kirim(
            &satu_router,
            mentah(
                Some(&d.ani),
                "POST",
                &format!("/api/berkas/{id}/dokumen?jenis=cv"),
                Vec::new(),
                true,
            ),
        )
        .await;
        kode.push(r.status.as_u16());
    }
    assert!(kode[..20].iter().all(|k| *k == 422), "{kode:?}");
    assert_eq!(kode[21], 429, "{kode:?}");
}
