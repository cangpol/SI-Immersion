//! Tes M6 Pelaksanaan, logbook (irisan A): pembuatan hanya oleh mahasiswa pemilik, minggu dan isian sah, penguncian
//! optimistis, pengajuan, bukti, cakupan baca, dan pagar basis data. Butuh PostgreSQL.

mod common;

use axum::{body::Body, http::Request};
use common::{kirim, panggil, pengguna_dengan_sesi, status, Sesi};
use immersion_backend::{app::bangun_router, integrations::penyimpanan::Penyimpanan};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

struct Dunia {
    pool: PgPool,
    toko: Penyimpanan,
    prodi: Uuid,
    berkas: Uuid,
    cpl: Vec<Uuid>,
    cpl_lain: Uuid,
    mhs: Sesi,
    mhs_lain: Sesi,
    mentor: Sesi,
    mentor_lain: Sesi,
    dosen: Sesi,
    pic: Sesi,
    staf: Sesi,
    kepala: Sesi,
    kaprodi: Sesi,
    biro_it: Sesi,
    kaprodi_lain: Sesi,
}

const JALUR: [&str; 8] = [
    "diajukan",
    "terverifikasi",
    "eligible",
    "matching",
    "diterima_mitra",
    "ditempatkan",
    "la_lengkap",
    "berjalan",
];

async fn skalar(pool: &PgPool, sql: &str) -> String {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// Tanggal Senin minggu ini (WIB) digeser `n` minggu.
async fn minggu(pool: &PgPool, n: i64) -> String {
    sqlx::query_scalar(
        "SELECT to_char(date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date + ($1::int * 7), 'YYYY-MM-DD')",
    )
    .bind(i32::try_from(n).unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for kode in ["P1", "P2"] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, 'Fak 1') RETURNING id",
        )
        .bind(kode)
        .fetch_one(&pool)
        .await
        .unwrap();
        prodi.push(id);
    }
    let mut cpl = Vec::new();
    for kode in ["CPL-1", "CPL-2"] {
        cpl.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ($1, $2, 'Deskripsi') RETURNING id",
            )
            .bind(prodi[0])
            .bind(kode)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let cpl_lain: Uuid = sqlx::query_scalar(
        "INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ($1, 'CPL-X', 'Milik prodi lain') RETURNING id",
    )
    .bind(prodi[1])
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
    let (mhs_lain_id, mhs_lain) = pengguna_dengan_sesi(
        &pool,
        "mhs2@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    for (nim, id) in [("M1", mhs_id), ("M2", mhs_lain_id)] {
        sqlx::query(
            "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
             VALUES ($1, $1, $2, 5, 3.5, 90, true, $3)",
        )
        .bind(nim)
        .bind(prodi[0])
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    }
    let (mentor_id, mentor) = pengguna_dengan_sesi(
        &pool,
        "mentor@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (_, mentor_lain) = pengguna_dengan_sesi(
        &pool,
        "mentor2@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[1]))],
    )
    .await;
    let (_, pic) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (dosen_pengguna, dosen) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
    )
    .await;
    let dosen_id: Uuid = sqlx::query_scalar(
        "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('D1', 'Dosen Uji', $1, $2) RETURNING id",
    )
    .bind(prodi[0])
    .bind(dosen_pengguna)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (_, kepala) = pengguna_dengan_sesi(
        &pool,
        "kepala@uji.test",
        "kampus",
        &[("kepala_biro_immersion", None, None)],
    )
    .await;
    let (_, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kaprodi@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    let (_, kaprodi_lain) = pengguna_dengan_sesi(
        &pool,
        "kaprodi2@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[1]), None)],
    )
    .await;
    let (_, biro_it) =
        pengguna_dengan_sesi(&pool, "it@uji.test", "kampus", &[("biro_it", None, None)]).await;

    let berkas: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, dosen_pembimbing_id)
         SELECT m.id, $2, $3, $4 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
    )
    .bind(mhs_id)
    .bind(periode)
    .bind(program)
    .bind(dosen_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    for s in JALUR {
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
        toko: Penyimpanan::memori(),
        prodi: prodi[0],
        berkas,
        cpl,
        cpl_lain,
        mhs,
        mhs_lain,
        mentor,
        mentor_lain,
        dosen,
        pic,
        staf,
        kepala,
        kaprodi,
        biro_it,
        kaprodi_lain,
    }
}

fn isian(d: &Dunia, tanggal: &str, versi: Option<i32>) -> Value {
    json!({
        "versi": versi,
        "kegiatan": [{ "tanggal": tanggal, "uraian": "Membersihkan data penjualan" }],
        "cpl_id": [d.cpl[0]],
        "kendala": "Akses basis data lambat",
        "refleksi": "Belajar memakai kueri SQL yang efisien",
    })
}

async fn simpan(
    d: &Dunia,
    sesi: &Sesi,
    berkas: Uuid,
    minggu: &str,
    body: Value,
) -> common::Respons {
    panggil(
        &d.pool,
        "PUT",
        &format!("/api/pelaksanaan/berkas/{berkas}/logbook/{minggu}"),
        sesi,
        Some(body),
    )
    .await
}

async fn lihat(d: &Dunia, sesi: &Sesi, minggu: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/pelaksanaan/berkas/{}/logbook/{minggu}", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn aksi(d: &Dunia, sesi: &Sesi, id: &str, aksi: &str) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/pelaksanaan/logbook/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi })),
    )
    .await
}

/// Hari di dalam `minggu` (Rabu).
async fn rabu(d: &Dunia, minggu: &str) -> String {
    skalar(
        &d.pool,
        &format!("SELECT to_char('{minggu}'::date + 2, 'YYYY-MM-DD')"),
    )
    .await
}

async fn unggah(d: &Dunia, sesi: &Sesi, logbook: &str, isi: &[u8]) -> common::Respons {
    let mut b = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/pelaksanaan/logbook/{logbook}/bukti?nama=Foto%20Kerja.png"
        ))
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str());
    b = b.header("content-type", "image/png");
    kirim(
        &bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone())),
        b.body(Body::from(isi.to_vec())).unwrap(),
    )
    .await
}

async fn jumlah_logbook(d: &Dunia) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM logbook")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

// ---------------------------------------------------------------------------------------------------------------

#[sqlx::test]
async fn mahasiswa_menyimpan_draf_dan_daftar_minggu_diturunkan_dari_penempatan(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;

    let awal = lihat(&d, &d.mhs, &m).await;
    assert_eq!(awal.status, 200);
    assert_eq!(awal.json()["status"], "belum_diisi");
    assert!(awal.json()["logbook_id"].is_null());
    assert_eq!(awal.json()["boleh_diisi"], true);
    assert_eq!(awal.json()["jam_tersedia"], false); // jam menunggu presensi
    assert_eq!(awal.json()["pilihan_cpl"].as_array().unwrap().len(), 2);

    let r = simpan(
        &d,
        &d.mhs,
        d.berkas,
        &m,
        isian(&d, &rabu(&d, &m).await, None),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["status"], "draf");
    assert_eq!(j["versi"], 1);
    assert_eq!(j["kegiatan"][0]["uraian"], "Membersihkan data penjualan");
    assert_eq!(j["boleh_diajukan"], true);

    // Daftar: enam minggu (-5..0); yang belum disimpan berstatus belum_diisi, yang lama ditandai terlambat.
    let daftar = panggil(
        &d.pool,
        "GET",
        &format!("/api/pelaksanaan/berkas/{}/logbook", d.berkas),
        &d.mhs,
        None,
    )
    .await;
    assert_eq!(daftar.status, 200);
    let dj = daftar.json();
    assert_eq!(dj["boleh_mengisi"], true);
    let minggu_arr = dj["minggu"].as_array().unwrap();
    assert_eq!(minggu_arr.len(), 6);
    assert_eq!(minggu_arr[0]["minggu_mulai"], minggu(&d.pool, 0).await); // terbaru lebih dulu
    assert_eq!(minggu_arr[0]["terlambat"], false);
    let m3 = minggu(&d.pool, -3).await;
    let lama = minggu_arr
        .iter()
        .find(|x| x["minggu_mulai"] == m3.as_str())
        .unwrap();
    assert_eq!(lama["status"], "belum_diisi");
    assert_eq!(lama["terlambat"], true); // lewat tenggat tetap bisa diisi
    assert_eq!(lama["bisa_diisi"], true);
    let tersimpan = minggu_arr
        .iter()
        .find(|x| x["minggu_mulai"] == m.as_str())
        .unwrap();
    assert_eq!(tersimpan["status"], "draf");
    assert_eq!(tersimpan["jumlah_hari_terisi"], 1);
    assert_eq!(minggu_arr.last().unwrap()["nomor"], 1);

    // Menyimpan lagi dengan versi terakhir menaikkan versi; riwayat dan audit tercatat.
    let lagi = simpan(
        &d,
        &d.mhs,
        d.berkas,
        &m,
        isian(&d, &rabu(&d, &m).await, Some(1)),
    )
    .await;
    assert_eq!(lagi.status, 200);
    assert_eq!(lagi.json()["versi"], 2);
    let riwayat: i64 =
        sqlx::query_scalar("SELECT count(*) FROM riwayat_status WHERE entitas = 'logbook'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(riwayat, 1); // hanya pembuatan; simpan draf berikutnya bukan perpindahan status
    let audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE entitas = 'logbook'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(audit, 2);
}

#[sqlx::test]
async fn hanya_mahasiswa_pemilik_yang_bisa_membuat_logbook(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let body = isian(&d, &rabu(&d, &m).await, None);
    // Pengelola (Biro, Kepala Biro, Kaprodi, Biro IT), pemeriksa (Dosen, Mentor, PIC), dan mahasiswa lain: semuanya 403.
    for (nama, sesi) in [
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("biro it", &d.biro_it),
        ("dosen", &d.dosen),
        ("mentor", &d.mentor),
        ("pic", &d.pic),
        ("mahasiswa lain", &d.mhs_lain),
    ] {
        let r = simpan(&d, sesi, d.berkas, &m, body.clone()).await;
        assert_eq!(r.status, 403, "{nama} seharusnya ditolak");
    }
    assert_eq!(jumlah_logbook(&d).await, 0);
    // Tanpa sesi: 401.
    let anon = kirim(
        &bangun_router(status(&d.pool, &[])),
        Request::builder()
            .method("PUT")
            .uri(format!("/api/pelaksanaan/berkas/{}/logbook/{m}", d.berkas))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(anon.status, 401);
}

#[sqlx::test]
async fn minggu_dan_isian_yang_tidak_sah_ditolak(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let hari = rabu(&d, &m).await;
    // Bukan Senin.
    let selasa = skalar(
        &d.pool,
        &format!("SELECT to_char('{m}'::date + 1, 'YYYY-MM-DD')"),
    )
    .await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &selasa, isian(&d, &hari, None))
            .await
            .status,
        422
    );
    // Minggu depan (belum tiba) dan minggu sebelum penempatan.
    let depan = minggu(&d.pool, 1).await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &depan, isian(&d, &hari, None))
            .await
            .status,
        422
    );
    let sebelum = minggu(&d.pool, -8).await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &sebelum, isian(&d, &hari, None))
            .await
            .status,
        422
    );
    // Tanggal kegiatan di luar minggu, tanggal ganda, dan CPL milik prodi lain.
    let luar = minggu(&d.pool, -2).await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &luar, None))
            .await
            .status,
        422
    );
    let mut ganda = isian(&d, &hari, None);
    ganda["kegiatan"] =
        json!([{ "tanggal": hari, "uraian": "A" }, { "tanggal": hari, "uraian": "B" }]);
    assert_eq!(simpan(&d, &d.mhs, d.berkas, &m, ganda).await.status, 422);
    let mut asing = isian(&d, &hari, None);
    asing["cpl_id"] = json!([d.cpl_lain]);
    let r = simpan(&d, &d.mhs, d.berkas, &m, asing).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("program studi"));
    let mut panjang = isian(&d, &hari, None);
    panjang["refleksi"] = json!("x".repeat(3001));
    assert_eq!(simpan(&d, &d.mhs, d.berkas, &m, panjang).await.status, 422);
    assert_eq!(jumlah_logbook(&d).await, 0);

    // Berkas yang tidak sedang berjalan tidak bisa diisi (409).
    sqlx::query("UPDATE berkas_immersion SET status = 'intervensi' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, None))
            .await
            .status,
        200
    ); // intervensi tetap boleh
    sqlx::query("UPDATE berkas_immersion SET status = 'berjalan' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE berkas_id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    let tanpa = simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(1))).await;
    assert_eq!(tanpa.status, 409);
}

#[sqlx::test]
async fn berkas_yang_belum_berjalan_ditolak_409(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    // Jalur mundur resmi tidak ada untuk berjalan; pakai berkas lain yang masih La Lengkap.
    sqlx::query("UPDATE berkas_immersion SET status = 'selesai' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = simpan(
        &d,
        &d.mhs,
        d.berkas,
        &m,
        isian(&d, &rabu(&d, &m).await, None),
    )
    .await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("pelaksanaan"));
}

#[sqlx::test]
async fn penguncian_optimistis_mencegah_timpa_dari_perangkat_lain(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let hari = rabu(&d, &m).await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, None))
            .await
            .status,
        200
    );
    // Perangkat kedua belum tahu minggu ini sudah ada (versi kosong).
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, None))
            .await
            .status,
        409
    );
    // Versi usang.
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(7)))
            .await
            .status,
        409
    );
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(1)))
            .await
            .status,
        200
    );
}

#[sqlx::test]
async fn ajukan_butuh_isian_lengkap_dan_hanya_dari_draf_oleh_pemilik(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let hari = rabu(&d, &m).await;
    // Draf kosong tidak bisa diajukan (422 dengan penjelasan butir yang kurang).
    let kosong = simpan(&d, &d.mhs, d.berkas, &m, json!({ "versi": null })).await;
    assert_eq!(kosong.status, 200);
    let id = kosong.json()["logbook_id"].as_str().unwrap().to_string();
    let r = aksi(&d, &d.mhs, &id, "ajukan").await;
    assert_eq!(r.status, 422);
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(
        pesan.contains("uraian kegiatan") && pesan.contains("CPL") && pesan.contains("refleksi"),
        "{pesan}"
    );

    // Peran lain tidak bisa mengajukan atas nama mahasiswa; di luar cakupan juga 403.
    simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(1))).await;
    for sesi in [&d.mentor, &d.dosen, &d.staf, &d.kepala, &d.kaprodi] {
        assert_eq!(aksi(&d, sesi, &id, "ajukan").await.status, 403);
    }
    for sesi in [
        &d.mentor_lain,
        &d.pic,
        &d.mhs_lain,
        &d.kaprodi_lain,
        &d.biro_it,
    ] {
        assert_eq!(aksi(&d, sesi, &id, "ajukan").await.status, 403);
    }
    // Aksi yang bukan miliknya tidak dikenal.
    assert_eq!(aksi(&d, &d.mhs, &id, "validasi").await.status, 422);

    // Pemilik mengajukan.
    let ok = aksi(&d, &d.mhs, &id, "ajukan").await;
    assert_eq!(ok.status, 200, "{:?}", ok.json());
    assert_eq!(ok.json()["status"], "diajukan");
    assert_eq!(ok.json()["boleh_diisi"], false);
    // Urutan salah: ajukan dua kali dan simpan setelah diajukan.
    assert_eq!(aksi(&d, &d.mhs, &id, "ajukan").await.status, 409);
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(3)))
            .await
            .status,
        409
    );
    // Riwayat dan audit.
    let riwayat: Vec<(Option<String>, String, String)> =
        sqlx::query_as("SELECT dari_status, ke_status, aksi FROM riwayat_status WHERE entitas = 'logbook' ORDER BY id")
            .fetch_all(&d.pool)
            .await
            .unwrap();
    assert_eq!(
        riwayat,
        vec![
            (None, "draf".to_string(), "simpan".to_string()),
            (
                Some("draf".to_string()),
                "diajukan".to_string(),
                "ajukan".to_string()
            )
        ]
    );
    let pertama: bool = sqlx::query_scalar("SELECT pertama_diajukan_pada IS NOT NULL AND diajukan_pada IS NOT NULL FROM logbook WHERE id = $1::text::uuid")
        .bind(&id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert!(pertama);
    assert!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'ajukan_logbook'"
        )
        .fetch_one(&d.pool)
        .await
        .unwrap()
            == 1
    );
}

#[sqlx::test]
async fn cakupan_baca_hanya_pemilik_pemeriksa_dan_pengelola(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    assert_eq!(
        simpan(
            &d,
            &d.mhs,
            d.berkas,
            &m,
            isian(&d, &rabu(&d, &m).await, None)
        )
        .await
        .status,
        200
    );
    for (nama, sesi) in [
        ("mahasiswa", &d.mhs),
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
        ("kaprodi", &d.kaprodi),
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
    ] {
        assert_eq!(
            lihat(&d, sesi, &m).await.status,
            200,
            "{nama} seharusnya boleh membaca"
        );
    }
    // Mentor dari mitra lain, PIC, mahasiswa lain, Kaprodi prodi lain, dan Biro IT ditolak.
    for (nama, sesi) in [
        ("mentor mitra lain", &d.mentor_lain),
        ("pic", &d.pic),
        ("mahasiswa lain", &d.mhs_lain),
        ("kaprodi prodi lain", &d.kaprodi_lain),
        ("biro it", &d.biro_it),
    ] {
        assert_eq!(
            lihat(&d, sesi, &m).await.status,
            403,
            "{nama} seharusnya ditolak"
        );
    }
    let daftar = panggil(
        &d.pool,
        "GET",
        &format!("/api/pelaksanaan/berkas/{}/logbook", d.berkas),
        &d.mentor_lain,
        None,
    )
    .await;
    assert_eq!(daftar.status, 403);
    // Pembaca bukan pemilik tidak diberi hak mengisi.
    let dosen = lihat(&d, &d.dosen, &m).await.json();
    assert_eq!(dosen["boleh_diisi"], false);
    assert_eq!(dosen["boleh_diajukan"], false);
    // Tanggal yang bukan Senin ditolak 422 sebelum cakupan dibahas lebih jauh.
    assert_eq!(lihat(&d, &d.mhs, "2026-01-01").await.status, 422);
}

#[sqlx::test]
async fn pagar_basis_data_mengunci_logbook(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let hari = rabu(&d, &m).await;
    let r = simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, None)).await;
    let id: Uuid = r.json()["logbook_id"].as_str().unwrap().parse().unwrap();
    aksi(&d, &d.mhs, &id.to_string(), "ajukan").await;

    // Isi tidak bisa berubah setelah diajukan, lewat jalur apa pun.
    assert!(
        sqlx::query("UPDATE logbook SET refleksi = 'diubah' WHERE id = $1")
            .bind(id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM logbook_kegiatan WHERE logbook_id = $1")
            .bind(id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO logbook_cpl (logbook_id, cpl_id) VALUES ($1, $2)")
            .bind(id)
            .bind(d.cpl[1])
            .execute(&d.pool)
            .await
            .is_err()
    );
    // Logbook tidak boleh dihapus; lompat status ditolak.
    assert!(sqlx::query("DELETE FROM logbook WHERE id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .is_err());
    assert!(sqlx::query("UPDATE logbook SET status = 'divalidasi_pembimbing', dikonfirmasi_pada = now(), dikonfirmasi_oleh = (SELECT id FROM pengguna LIMIT 1), divalidasi_pada = now(), divalidasi_oleh = (SELECT id FROM pengguna LIMIT 1) WHERE id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .is_err());
    // Status yang divalidasi terkunci total: urutan sah (konfirmasi lalu validasi) lalu tidak ada yang bisa diubah.
    let pengguna: Uuid = sqlx::query_scalar("SELECT id FROM pengguna LIMIT 1")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE logbook SET status = 'dikonfirmasi_mentor', dikonfirmasi_pada = now(), dikonfirmasi_oleh = $2 WHERE id = $1")
        .bind(id).bind(pengguna).execute(&d.pool).await.unwrap();
    sqlx::query("UPDATE logbook SET status = 'divalidasi_pembimbing', divalidasi_pada = now(), divalidasi_oleh = $2 WHERE id = $1")
        .bind(id).bind(pengguna).execute(&d.pool).await.unwrap();
    assert!(sqlx::query("UPDATE logbook SET status = 'draf', diajukan_pada = NULL, dikonfirmasi_pada = NULL, divalidasi_pada = NULL WHERE id = $1").bind(id).execute(&d.pool).await.is_err());
    assert!(
        sqlx::query("UPDATE logbook SET kendala = 'x' WHERE id = $1")
            .bind(id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(2)))
            .await
            .status,
        409
    );
    // Satu logbook per minggu per berkas.
    assert!(sqlx::query("INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai) SELECT berkas_id, penempatan_id, minggu_mulai FROM logbook WHERE id = $1")
        .bind(id).execute(&d.pool).await.is_err());
    let _ = d.prodi;
}

#[sqlx::test]
async fn bukti_diunggah_diunduh_dan_dihapus_sesuai_aturan(pool: PgPool) {
    let d = dunia(pool).await;
    let m = minggu(&d.pool, -1).await;
    let hari = rabu(&d, &m).await;
    let r = simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, None)).await;
    let id = r.json()["logbook_id"].as_str().unwrap().to_string();

    // Hanya pemilik; jenis dari isi (bukan dari nama atau header); batas 5 MB.
    for sesi in [&d.mentor, &d.dosen, &d.staf, &d.mhs_lain] {
        assert_eq!(unggah(&d, sesi, &id, PNG).await.status, 403);
    }
    assert_eq!(
        unggah(&d, &d.mhs, &id, b"<html>bukan gambar</html>")
            .await
            .status,
        422
    );
    assert_eq!(unggah(&d, &d.mhs, &id, &[]).await.status, 422);
    let besar = [PNG, &vec![0u8; 5 * 1024 * 1024]].concat();
    assert_eq!(unggah(&d, &d.mhs, &id, &besar).await.status, 413);
    let ok = unggah(&d, &d.mhs, &id, PNG).await;
    assert_eq!(ok.status, 201, "{:?}", ok.json());
    let bukti = ok.json()["id"].as_str().unwrap().to_string();
    assert_eq!(ok.json()["nama_asli"], "Foto Kerja.png");
    let kunci: String =
        sqlx::query_scalar("SELECT kunci_objek FROM logbook_bukti WHERE id = $1::text::uuid")
            .bind(&bukti)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert!(kunci.starts_with("logbook/") && !kunci.contains("Foto")); // nama objek acak
    assert_eq!(
        lihat(&d, &d.mhs, &m).await.json()["bukti"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Unduh: Mentor dan Dosen yang berwenang mendapat tautan; Mentor mitra lain dan PIC ditolak.
    let tautan = |sesi: &Sesi| {
        let pool = d.pool.clone();
        let toko = d.toko.clone();
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        let bukti = bukti.clone();
        async move {
            kirim(
                &bangun_router(status(&pool, &[]).dengan_penyimpanan(toko)),
                common::http::minta(
                    "GET",
                    &format!("/api/pelaksanaan/bukti/{bukti}/unduh"),
                    Some(&sesi),
                    None,
                ),
            )
            .await
        }
    };
    let u = tautan(&d.mentor).await;
    assert_eq!(u.status, 200);
    assert_eq!(u.json()["berlaku_detik"], 300);
    assert_eq!(tautan(&d.dosen).await.status, 200);
    assert_eq!(tautan(&d.mentor_lain).await.status, 403);
    assert_eq!(tautan(&d.pic).await.status, 403);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'unduh_bukti_logbook'"
        )
        .fetch_one(&d.pool)
        .await
        .unwrap(),
        2
    );

    // Hapus: hanya pemilik selagi draf. Batas lima bukti.
    let hapus = |sesi: &Sesi, bukti: &str| {
        let req = common::http::minta(
            "DELETE",
            &format!("/api/pelaksanaan/bukti/{bukti}"),
            Some(sesi),
            None,
        );
        let router = bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone()));
        async move { kirim(&router, req).await }
    };
    assert_eq!(hapus(&d.mentor, &bukti).await.status, 403);
    assert_eq!(hapus(&d.mhs, &bukti).await.status, 204);
    assert_eq!(hapus(&d.mhs, &bukti).await.status, 404);
    for _ in 0..5 {
        assert_eq!(unggah(&d, &d.mhs, &id, PNG).await.status, 201);
    }
    assert_eq!(unggah(&d, &d.mhs, &id, PNG).await.status, 409); // penuh

    // Setelah diajukan, bukti terkunci.
    simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(1))).await;
    assert_eq!(aksi(&d, &d.mhs, &id, "ajukan").await.status, 200);
    assert_eq!(unggah(&d, &d.mhs, &id, PNG).await.status, 409);
    let sisa: String = sqlx::query_scalar("SELECT id::text FROM logbook_bukti LIMIT 1")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(hapus(&d.mhs, &sisa).await.status, 409);
}
