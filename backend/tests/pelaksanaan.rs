//! Tes M6 Pelaksanaan, logbook (irisan A): pembuatan hanya oleh mahasiswa pemilik, minggu dan isian sah, penguncian
//! optimistis, pengajuan, bukti, cakupan baca, dan pagar basis data. Butuh PostgreSQL.

mod common;

use axum::{body::Body, http::Request};
use common::{kirim, panggil, pengguna_dengan_sesi, status, Sesi};
use immersion_backend::{
    app::bangun_router, integrations::penyimpanan::Penyimpanan,
    modules::presensi::kode::kode_sekarang,
};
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

    // Progress report bulan-bulan yang sudah lewat dianggap terisi: tes di berkas ini memeriksa antrean logbook,
    // laporan, absen, dan izin, sedangkan tugas progress report diuji di tests/monitoring.rs.
    sqlx::query(
        "INSERT INTO progress_report (berkas_id, penempatan_id, bulan, versi, nilai_formatif, ringkasan, diisi_oleh)
         SELECT pe.berkas_id, pe.id, g::date, 1, 80, 'Kinerja baik.', $2
         FROM penempatan pe
         CROSS JOIN LATERAL generate_series(
             date_trunc('month', pe.tanggal_mulai),
             date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta') - interval '1 month',
             interval '1 month') g
         WHERE pe.berkas_id = $1",
    )
    .bind(berkas)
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
    assert_eq!(aksi(&d, &d.mhs, &id, "validasi").await.status, 403);
    assert_eq!(aksi(&d, &d.mhs, &id, "tolak").await.status, 422); // logbook tidak punya aksi tolak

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

// ---------------------------------------------------------------------------------------------------------------
// Irisan B: rantai Mentor -> Dosen, kembalikan, dan antrean pemeriksa.

/// Logbook minggu lalu yang sudah diajukan mahasiswa; mengembalikan (id, minggu).
async fn diajukan(d: &Dunia) -> (String, String) {
    let m = minggu(&d.pool, -1).await;
    let r = simpan(d, &d.mhs, d.berkas, &m, isian(d, &rabu(d, &m).await, None)).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let id = r.json()["logbook_id"].as_str().unwrap().to_string();
    assert_eq!(aksi(d, &d.mhs, &id, "ajukan").await.status, 200);
    (id, m)
}

async fn status_db(d: &Dunia, id: &str) -> String {
    sqlx::query_scalar("SELECT status::text FROM logbook WHERE id = $1::text::uuid")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn dengan_alasan(d: &Dunia, sesi: &Sesi, id: &str, alasan: Option<&str>) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/pelaksanaan/logbook/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": "kembalikan", "alasan": alasan })),
    )
    .await
}

async fn mitra_penempatan(d: &Dunia) -> Uuid {
    sqlx::query_scalar(
        "SELECT l.mitra_id FROM penempatan p JOIN lowongan l ON l.id = p.lowongan_id WHERE p.berkas_id = $1",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn rantai_penuh_mentor_lalu_dosen_dan_terkunci(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, m) = diajukan(&d).await;

    // Dosen tidak bisa memvalidasi sebelum Mentor mengonfirmasi.
    assert_eq!(aksi(&d, &d.dosen, &id, "validasi").await.status, 409);
    // Hanya Mentor berwenang yang mengonfirmasi; tidak ada konfirmasi atas nama.
    for (nama, sesi) in [
        ("mentor mitra lain", &d.mentor_lain),
        ("pic", &d.pic),
        ("dosen", &d.dosen),
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("mahasiswa", &d.mhs),
        ("biro it", &d.biro_it),
    ] {
        assert_eq!(
            aksi(&d, sesi, &id, "konfirmasi").await.status,
            403,
            "{nama}"
        );
    }
    let k = aksi(&d, &d.mentor, &id, "konfirmasi").await;
    assert_eq!(k.status, 200, "{:?}", k.json());
    assert_eq!(k.json()["status"], "dikonfirmasi_mentor");
    assert_eq!(k.json()["boleh_konfirmasi"], false);
    assert_eq!(aksi(&d, &d.mentor, &id, "konfirmasi").await.status, 409);
    // Mentor tidak bisa memvalidasi; Dosen berkas lain tidak bisa memvalidasi.
    assert_eq!(aksi(&d, &d.mentor, &id, "validasi").await.status, 403);
    let (lain_id, dosen_lain) = pengguna_dengan_sesi(
        &d.pool,
        "dosen2@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(d.prodi), None)],
    )
    .await;
    sqlx::query(
        "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('D2', 'Dosen Lain', $1, $2)",
    )
    .bind(d.prodi)
    .bind(lain_id)
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(aksi(&d, &dosen_lain, &id, "validasi").await.status, 403);
    for sesi in [&d.staf, &d.kaprodi, &d.mhs, &d.mentor_lain] {
        assert_eq!(aksi(&d, sesi, &id, "validasi").await.status, 403);
    }
    // Isi tidak bisa diubah selagi menunggu Dosen.
    let hari = rabu(&d, &m).await;
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(3)))
            .await
            .status,
        409
    );

    let v = aksi(&d, &d.dosen, &id, "validasi").await;
    assert_eq!(v.status, 200, "{:?}", v.json());
    assert_eq!(v.json()["status"], "divalidasi_pembimbing");
    // Terkunci: tidak ada aksi lanjutan, tidak ada kembalikan, tidak ada perubahan isi.
    assert_eq!(aksi(&d, &d.dosen, &id, "validasi").await.status, 409);
    assert_eq!(aksi(&d, &d.mentor, &id, "konfirmasi").await.status, 409);
    assert_eq!(
        dengan_alasan(&d, &d.dosen, &id, Some("Salah")).await.status,
        409
    );
    assert_eq!(
        dengan_alasan(&d, &d.mentor, &id, Some("Salah"))
            .await
            .status,
        409
    );
    assert_eq!(aksi(&d, &d.mhs, &id, "ajukan").await.status, 409);
    assert_eq!(
        simpan(&d, &d.mhs, d.berkas, &m, isian(&d, &hari, Some(4)))
            .await
            .status,
        409
    );
    assert_eq!(status_db(&d, &id).await, "divalidasi_pembimbing");

    let riwayat: Vec<(String, String)> = sqlx::query_as(
        "SELECT aksi, peran::text FROM riwayat_status WHERE entitas = 'logbook' AND aksi <> 'simpan' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        riwayat,
        vec![
            ("ajukan".to_string(), "mahasiswa".to_string()),
            ("konfirmasi".to_string(), "mentor_mitra".to_string()),
            ("validasi".to_string(), "dosen_pembimbing".to_string())
        ]
    );
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi IN ('konfirmasi_logbook', 'validasi_logbook')",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 2);
}

#[sqlx::test]
async fn kembalikan_butuh_alasan_dan_ajukan_ulang_mulai_dari_mentor(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, m) = diajukan(&d).await;

    // Saat diajukan hanya Mentor yang boleh mengembalikan; alasan wajib.
    assert_eq!(
        dengan_alasan(&d, &d.dosen, &id, Some("Kurang"))
            .await
            .status,
        403
    );
    for sesi in [&d.staf, &d.mentor_lain, &d.mhs, &d.kaprodi] {
        assert_eq!(
            dengan_alasan(&d, sesi, &id, Some("Kurang")).await.status,
            403
        );
    }
    assert_eq!(dengan_alasan(&d, &d.mentor, &id, None).await.status, 422);
    assert_eq!(
        dengan_alasan(&d, &d.mentor, &id, Some("   ")).await.status,
        422
    );
    let r = dengan_alasan(&d, &d.mentor, &id, Some("Uraian hari Rabu terlalu singkat")).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(status_db(&d, &id).await, "draf");
    let rinci = lihat(&d, &d.mhs, &m).await.json();
    assert_eq!(rinci["status"], "draf");
    assert_eq!(rinci["alasan_kembali"], "Uraian hari Rabu terlalu singkat");
    assert_eq!(rinci["dikembalikan_oleh"], "mentor_mitra");
    assert_eq!(rinci["boleh_diisi"], true);
    // Mentor tidak lagi punya tindakan.
    assert_eq!(aksi(&d, &d.mentor, &id, "konfirmasi").await.status, 409);

    // Mahasiswa merevisi lalu mengajukan ulang: kembali ke Mentor, bukan langsung ke Dosen.
    let versi = i32::try_from(rinci["versi"].as_i64().unwrap()).unwrap();
    let mut revisi = isian(&d, &rabu(&d, &m).await, Some(versi));
    revisi["kegiatan"][0]["uraian"] = json!("Membersihkan dan memvalidasi data penjualan bulanan");
    assert_eq!(simpan(&d, &d.mhs, d.berkas, &m, revisi).await.status, 200);
    assert_eq!(aksi(&d, &d.mhs, &id, "ajukan").await.status, 200);
    assert_eq!(aksi(&d, &d.dosen, &id, "validasi").await.status, 409);
    assert_eq!(aksi(&d, &d.mentor, &id, "konfirmasi").await.status, 200);

    // Saat dikonfirmasi hanya Dosen yang boleh mengembalikan.
    assert_eq!(
        dengan_alasan(&d, &d.mentor, &id, Some("Salah giliran"))
            .await
            .status,
        403
    );
    assert_eq!(dengan_alasan(&d, &d.dosen, &id, None).await.status, 422);
    let balik = dengan_alasan(&d, &d.dosen, &id, Some("Hubungkan dengan CPL yang tepat")).await;
    assert_eq!(balik.status, 200);
    let lagi = lihat(&d, &d.mhs, &m).await.json();
    assert_eq!(lagi["status"], "draf");
    assert_eq!(lagi["dikembalikan_oleh"], "dosen_pembimbing");
    // Ajukan ulang setelah dikembalikan Dosen pun mulai dari Mentor.
    assert_eq!(aksi(&d, &d.mhs, &id, "ajukan").await.status, 200);
    assert_eq!(status_db(&d, &id).await, "diajukan");
    assert_eq!(aksi(&d, &d.dosen, &id, "validasi").await.status, 409);
    let alasan_tercatat: Vec<String> = sqlx::query_scalar(
        "SELECT alasan FROM riwayat_status WHERE entitas = 'logbook' AND aksi = 'kembalikan' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(alasan_tercatat.len(), 2);
}

#[sqlx::test]
async fn orang_yang_sama_tidak_bisa_mengonfirmasi_lalu_memvalidasi(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, _) = diajukan(&d).await;
    let mitra_a = mitra_penempatan(&d).await;
    // Satu orang memegang peran Mentor dan Dosen untuk berkas ini.
    let (ganda_id, ganda) = pengguna_dengan_sesi(
        &d.pool,
        "ganda@uji.test",
        "mitra",
        &[
            ("mentor_mitra", None, Some(mitra_a)),
            ("dosen_pembimbing", Some(d.prodi), None),
        ],
    )
    .await;
    let dosen_ganda: Uuid = sqlx::query_scalar(
        "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('D3', 'Ganda', $1, $2) RETURNING id",
    )
    .bind(d.prodi)
    .bind(ganda_id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    sqlx::query("UPDATE penempatan SET mentor_id = $2 WHERE berkas_id = $1 AND status = 'aktif'")
        .bind(d.berkas)
        .bind(ganda_id)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE berkas_immersion SET dosen_pembimbing_id = $2 WHERE id = $1")
        .bind(d.berkas)
        .bind(dosen_ganda)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(aksi(&d, &ganda, &id, "konfirmasi").await.status, 200);
    let r = aksi(&d, &ganda, &id, "validasi").await;
    assert_eq!(r.status, 403);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("mengonfirmasi"));
    assert_eq!(status_db(&d, &id).await, "dikonfirmasi_mentor");
}

#[sqlx::test]
async fn antrean_pemeriksa_diturunkan_dan_ikut_pindah_saat_mentor_diganti(pool: PgPool) {
    let d = dunia(pool).await;
    // Hanya Mentor dan Dosen yang punya antrean.
    for sesi in [&d.staf, &d.mhs, &d.pic, &d.kaprodi] {
        assert_eq!(antrean(&d, sesi).await.status, 403);
    }
    assert_eq!(antrean(&d, &d.mentor).await.json()["total"], 0);

    let (id, m) = diajukan(&d).await;
    let a = antrean(&d, &d.mentor).await.json();
    assert_eq!(a["total"], 1);
    assert_eq!(a["tugas"][0]["id"], id.as_str());
    assert_eq!(a["tugas"][0]["sebagai"], "mentor_mitra");
    assert_eq!(a["tugas"][0]["periode_mulai"], m.as_str());
    assert_eq!(a["tugas"][0]["tahap"], "normal");
    assert_eq!(a["tugas"][0]["umur_hari"], 0);
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0); // belum giliran Dosen
    assert_eq!(antrean(&d, &d.mentor_lain).await.json()["total"], 0);

    // Umur menentukan tahap: 8 hari lewat tenggat, 10 hari eskalasi PIC, 14 hari kasus Biro.
    for (hari, tahap) in [
        (8, "lewat_tenggat"),
        (10, "eskalasi_pic"),
        (14, "kasus_biro"),
    ] {
        sqlx::query(&format!(
            "UPDATE logbook SET status_sejak = now() - interval '{hari} days' WHERE id = $1::text::uuid"
        ))
        .bind(&id)
        .execute(&d.pool)
        .await
        .unwrap();
        let t = antrean(&d, &d.mentor).await.json();
        assert_eq!(t["tugas"][0]["tahap"], tahap, "umur {hari} hari");
        assert_eq!(t["tugas"][0]["umur_hari"], hari);
    }

    // Mentor diganti oleh PIC (di modul Mitra): antrean ikut pindah dan Mentor lama tidak berwenang lagi.
    let mitra_a = mitra_penempatan(&d).await;
    let (baru_id, mentor_baru) = pengguna_dengan_sesi(
        &d.pool,
        "mentor3@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra_a))],
    )
    .await;
    sqlx::query("UPDATE penempatan SET mentor_id = $2 WHERE berkas_id = $1 AND status = 'aktif'")
        .bind(d.berkas)
        .bind(baru_id)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(antrean(&d, &d.mentor).await.json()["total"], 0);
    assert_eq!(antrean(&d, &mentor_baru).await.json()["total"], 1);
    assert_eq!(aksi(&d, &d.mentor, &id, "konfirmasi").await.status, 403);
    assert_eq!(lihat(&d, &d.mentor, &m).await.status, 403);

    // Setelah konfirmasi, tugas berpindah ke antrean Dosen.
    assert_eq!(aksi(&d, &mentor_baru, &id, "konfirmasi").await.status, 200);
    assert_eq!(antrean(&d, &mentor_baru).await.json()["total"], 0);
    let dos = antrean(&d, &d.dosen).await.json();
    assert_eq!(dos["total"], 1);
    assert_eq!(dos["tugas"][0]["sebagai"], "dosen_pembimbing");
    assert_eq!(aksi(&d, &d.dosen, &id, "validasi").await.status, 200);
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
}

async fn antrean(d: &Dunia, sesi: &Sesi) -> common::Respons {
    panggil(&d.pool, "GET", "/api/pelaksanaan/antrean", sesi, None).await
}

// ---------------------------------------------------------------------------------------------------------------
// Irisan C: laporan berkala sesuai Aturan Skema.

const PDF: &[u8] = b"%PDF-1.7\n1 0 obj << >> endobj\n%%EOF\n";

/// Aturan Skema uji: logbook (dilewati), laporan dua mingguan, dan satu laporan akhir.
async fn atur_laporan(d: &Dunia, jenis: Value) {
    sqlx::query("UPDATE aturan_skema SET jenis_laporan = $1")
        .bind(jenis)
        .execute(&d.pool)
        .await
        .unwrap();
}

async fn aturan_standar(d: &Dunia) {
    atur_laporan(
        d,
        json!([
            { "nama": "Logbook", "frekuensi": "mingguan" },
            { "nama": "Laporan Progres", "frekuensi": "dua_mingguan" },
            { "nama": "Laporan Akhir", "frekuensi": "sekali" }
        ]),
    )
    .await;
}

async fn kirim_toko(d: &Dunia, req: Request<Body>) -> common::Respons {
    kirim(
        &bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone())),
        req,
    )
    .await
}

async fn unggah_laporan(
    d: &Dunia,
    sesi: &Sesi,
    jenis: &str,
    nomor: i32,
    isi: &[u8],
) -> common::Respons {
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/pelaksanaan/berkas/{}/laporan?jenis={}&nomor={nomor}&nama=Laporan%20Saya.pdf",
            d.berkas,
            jenis.replace(' ', "%20")
        ))
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str())
        .header("content-type", "application/pdf")
        .body(Body::from(isi.to_vec()))
        .unwrap();
    kirim_toko(d, req).await
}

async fn daftar_laporan(d: &Dunia, sesi: &Sesi) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/pelaksanaan/berkas/{}/laporan", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn slot(d: &Dunia, sesi: &Sesi, jenis: &str, nomor: i64) -> Value {
    let j = daftar_laporan(d, sesi).await.json();
    j["slot"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["jenis"] == jenis && s["nomor"] == nomor)
        .unwrap_or_else(|| panic!("slot {jenis} {nomor} tidak ada: {j}"))
        .clone()
}

async fn aksi_laporan(
    d: &Dunia,
    sesi: &Sesi,
    id: &str,
    aksi: &str,
    alasan: Option<&str>,
) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/pelaksanaan/laporan/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi, "alasan": alasan })),
    )
    .await
}

/// Mengunggah "Laporan Progres" nomor 1 dan mengembalikan id laporannya.
async fn laporan_diunggah(d: &Dunia) -> String {
    aturan_standar(d).await;
    let r = unggah_laporan(d, &d.mhs, "Laporan Progres", 1, PDF).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    r.json()["laporan_id"].as_str().unwrap().to_string()
}

async fn status_laporan_db(d: &Dunia, id: &str) -> String {
    sqlx::query_scalar("SELECT status::text FROM laporan WHERE id = $1::text::uuid")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn slot_laporan_diturunkan_dari_aturan_skema(pool: PgPool) {
    let d = dunia(pool).await;
    // Aturan kosong: tidak ada laporan.
    let kosong = daftar_laporan(&d, &d.mhs).await;
    assert_eq!(kosong.status, 200);
    assert_eq!(kosong.json()["slot"].as_array().unwrap().len(), 0);

    aturan_standar(&d).await;
    let j = daftar_laporan(&d, &d.mhs).await.json();
    let semua = j["slot"].as_array().unwrap();
    // Penempatan mulai 35 hari lalu: tiga blok dua mingguan + satu laporan akhir. "Logbook" tidak ikut.
    assert_eq!(semua.len(), 4, "{j}");
    assert!(semua.iter().all(|s| s["jenis"] != "Logbook"));
    assert_eq!(
        semua
            .iter()
            .filter(|s| s["jenis"] == "Laporan Progres")
            .count(),
        3
    );
    let pertama = slot(&d, &d.mhs, "Laporan Progres", 1).await;
    assert_eq!(pertama["status"], "belum_diunggah");
    assert_eq!(pertama["terlambat"], true); // tenggatnya sudah lewat, tetap bisa diunggah
    assert_eq!(pertama["boleh_unggah"], true);
    assert!(pertama["tenggat"].as_str().unwrap().ends_with("16:59:59Z")); // Senin 23.59 WIB
    let ketiga = slot(&d, &d.mhs, "Laporan Progres", 3).await;
    assert_eq!(ketiga["terlambat"], false);
    let akhir = slot(&d, &d.mhs, "Laporan Akhir", 1).await;
    assert!(akhir["periode_selesai"].as_str().is_some());
    // Pembaca lain tidak boleh mengunggah; yang di luar cakupan ditolak.
    assert_eq!(
        slot(&d, &d.mentor, "Laporan Progres", 1).await["boleh_unggah"],
        false
    );
    for sesi in [
        &d.mentor_lain,
        &d.pic,
        &d.mhs_lain,
        &d.biro_it,
        &d.kaprodi_lain,
    ] {
        assert_eq!(daftar_laporan(&d, sesi).await.status, 403);
    }
    for sesi in [&d.dosen, &d.staf, &d.kepala, &d.kaprodi] {
        assert_eq!(daftar_laporan(&d, sesi).await.status, 200);
    }
}

#[sqlx::test]
async fn hanya_mahasiswa_pemilik_mengunggah_ke_slot_yang_sah(pool: PgPool) {
    let d = dunia(pool).await;
    aturan_standar(&d).await;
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
        assert_eq!(
            unggah_laporan(&d, sesi, "Laporan Progres", 1, PDF)
                .await
                .status,
            403,
            "{nama}"
        );
    }
    let tanpa: i64 = sqlx::query_scalar("SELECT count(*) FROM laporan")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(tanpa, 0);

    // Slot yang tidak ada pada Aturan Skema, nomor di luar rentang, atau jalur logbook: 422.
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Rahasia", 1, PDF)
            .await
            .status,
        422
    );
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 9, PDF)
            .await
            .status,
        422
    );
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 0, PDF)
            .await
            .status,
        422
    );
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Logbook", 1, PDF).await.status,
        422
    );
    // Isi: bukan PDF/PNG/JPEG, kosong, atau lebih dari 5 MB.
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, b"<html>x</html>")
            .await
            .status,
        422
    );
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, &[])
            .await
            .status,
        422
    );
    let besar = [PDF, &vec![0u8; 5 * 1024 * 1024]].concat();
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, &besar)
            .await
            .status,
        413
    );

    let ok = unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, PDF).await;
    assert_eq!(ok.status, 201, "{:?}", ok.json());
    assert_eq!(ok.json()["status"], "diunggah");
    assert_eq!(ok.json()["dokumen"]["versi"], 1);
    assert_eq!(ok.json()["dokumen"]["nama_asli"], "Laporan Saya.pdf");
    let kunci: String = sqlx::query_scalar("SELECT kunci_objek FROM laporan_dokumen LIMIT 1")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert!(kunci.starts_with("laporan/") && !kunci.contains("Saya")); // nama objek acak
                                                                       // Slot yang sudah diunggah tidak bisa diunggah lagi selama belum dikembalikan.
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, PDF)
            .await
            .status,
        409
    );
    // Berkas yang tidak sedang berjalan tidak bisa mengunggah.
    sqlx::query("UPDATE berkas_immersion SET status = 'selesai' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 2, PDF)
            .await
            .status,
        409
    );
}

#[sqlx::test]
async fn rantai_laporan_mentor_lalu_dosen_dan_terkunci(pool: PgPool) {
    let d = dunia(pool).await;
    let id = laporan_diunggah(&d).await;

    // Dosen tidak bisa menerima sebelum Mentor memeriksa.
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "terima", None).await.status,
        409
    );
    for (nama, sesi) in [
        ("mentor mitra lain", &d.mentor_lain),
        ("pic", &d.pic),
        ("dosen", &d.dosen),
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("mahasiswa", &d.mhs),
        ("biro it", &d.biro_it),
    ] {
        assert_eq!(
            aksi_laporan(&d, sesi, &id, "periksa", None).await.status,
            403,
            "{nama}"
        );
    }
    let p = aksi_laporan(&d, &d.mentor, &id, "periksa", None).await;
    assert_eq!(p.status, 200, "{:?}", p.json());
    assert_eq!(p.json()["status"], "diperiksa_mentor");
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "periksa", None)
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "terima", None)
            .await
            .status,
        403
    );
    for sesi in [&d.staf, &d.kaprodi, &d.mhs, &d.mentor_lain] {
        assert_eq!(
            aksi_laporan(&d, sesi, &id, "terima", None).await.status,
            403
        );
    }
    let t = aksi_laporan(&d, &d.dosen, &id, "terima", None).await;
    assert_eq!(t.status, 200, "{:?}", t.json());
    assert_eq!(t.json()["status"], "diterima_pembimbing");
    // Terkunci.
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "terima", None).await.status,
        409
    );
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "periksa", None)
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "kembalikan", Some("Salah"))
            .await
            .status,
        409
    );
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "kembalikan", Some("Salah"))
            .await
            .status,
        409
    );
    assert_eq!(
        unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, PDF)
            .await
            .status,
        409
    );
    assert!(
        sqlx::query("UPDATE laporan SET status = 'dikembalikan' WHERE id = $1::text::uuid")
            .bind(&id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("DELETE FROM laporan WHERE id = $1::text::uuid")
        .bind(&id)
        .execute(&d.pool)
        .await
        .is_err());
    assert_eq!(status_laporan_db(&d, &id).await, "diterima_pembimbing");

    let riwayat: Vec<(String, String)> = sqlx::query_as(
        "SELECT aksi, peran::text FROM riwayat_status WHERE entitas = 'laporan' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        riwayat,
        vec![
            ("unggah".to_string(), "mahasiswa".to_string()),
            ("periksa".to_string(), "mentor_mitra".to_string()),
            ("terima".to_string(), "dosen_pembimbing".to_string())
        ]
    );
}

#[sqlx::test]
async fn laporan_dikembalikan_diunggah_ulang_dan_mulai_dari_mentor(pool: PgPool) {
    let d = dunia(pool).await;
    let id = laporan_diunggah(&d).await;

    // Pengembali sesuai giliran dan alasan wajib.
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "kembalikan", Some("Kurang"))
            .await
            .status,
        403
    );
    for sesi in [&d.staf, &d.mentor_lain, &d.mhs, &d.kaprodi] {
        assert_eq!(
            aksi_laporan(&d, sesi, &id, "kembalikan", Some("Kurang"))
                .await
                .status,
            403
        );
    }
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "kembalikan", None)
            .await
            .status,
        422
    );
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "kembalikan", Some("  "))
            .await
            .status,
        422
    );
    let r = aksi_laporan(
        &d,
        &d.mentor,
        &id,
        "kembalikan",
        Some("Bab 2 belum lengkap"),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let s = slot(&d, &d.mhs, "Laporan Progres", 1).await;
    assert_eq!(s["status"], "dikembalikan");
    assert_eq!(s["alasan_kembali"], "Bab 2 belum lengkap");
    assert_eq!(s["dikembalikan_oleh"], "mentor_mitra");
    assert_eq!(s["boleh_unggah"], true);

    // Unggah ulang membuat versi 2 dan kembali ke Mentor, bukan langsung ke Dosen.
    let ulang = unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, PDF).await;
    assert_eq!(ulang.status, 201, "{:?}", ulang.json());
    assert_eq!(ulang.json()["status"], "diunggah");
    assert_eq!(ulang.json()["dokumen"]["versi"], 2);
    assert_eq!(ulang.json()["laporan_id"], id.as_str());
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "terima", None).await.status,
        409
    );
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "periksa", None)
            .await
            .status,
        200
    );

    // Dosen yang mengembalikan; mentor tidak (bukan gilirannya).
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &id, "kembalikan", Some("Salah giliran"))
            .await
            .status,
        403
    );
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "kembalikan", None)
            .await
            .status,
        422
    );
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &id, "kembalikan", Some("Tambahkan analisis"))
            .await
            .status,
        200
    );
    assert_eq!(
        slot(&d, &d.mhs, "Laporan Progres", 1).await["dikembalikan_oleh"],
        "dosen_pembimbing"
    );
    let v3 = unggah_laporan(&d, &d.mhs, "Laporan Progres", 1, PDF).await;
    assert_eq!(v3.json()["dokumen"]["versi"], 3);
    assert_eq!(status_laporan_db(&d, &id).await, "diunggah");

    // Dokumen tersimpan per versi dan tidak pernah ditimpa atau dihapus.
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM laporan_dokumen")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(jumlah, 3);
    assert!(sqlx::query("UPDATE laporan_dokumen SET nama_asli = 'x'")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(sqlx::query("DELETE FROM laporan_dokumen")
        .execute(&d.pool)
        .await
        .is_err());
    // Dokumen baru tidak bisa disisipkan selagi laporan tidak berstatus diunggah.
    sqlx::query("UPDATE laporan SET status = 'diperiksa_mentor', diperiksa_pada = now(), diperiksa_oleh = (SELECT id FROM pengguna LIMIT 1)")
        .execute(&d.pool)
        .await
        .unwrap();
    assert!(sqlx::query(
        "INSERT INTO laporan_dokumen (laporan_id, versi, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
         SELECT id, 9, 'k', 'n', 'application/pdf', 1, sha256('x'::bytea), (SELECT id FROM pengguna LIMIT 1) FROM laporan"
    )
    .execute(&d.pool)
    .await
    .is_err());
}

#[sqlx::test]
async fn unduh_laporan_hanya_untuk_yang_berwenang_dan_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let id = laporan_diunggah(&d).await;
    let unduh = |sesi: &Sesi| {
        let req = common::http::minta(
            "GET",
            &format!("/api/pelaksanaan/laporan/{id}/unduh"),
            Some(sesi),
            None,
        );
        kirim_toko(&d, req)
    };
    for sesi in [&d.mhs, &d.mentor, &d.dosen, &d.staf] {
        let r = unduh(sesi).await;
        assert_eq!(r.status, 200);
        assert_eq!(r.json()["berlaku_detik"], 300);
        assert_eq!(r.json()["nama"], "Laporan Saya.pdf");
    }
    for sesi in [&d.mentor_lain, &d.pic, &d.mhs_lain, &d.biro_it] {
        assert_eq!(unduh(sesi).await.status, 403);
    }
    let diaudit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'unduh_laporan'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(diaudit, 4);
}

#[sqlx::test]
async fn antrean_menggabungkan_logbook_dan_laporan(pool: PgPool) {
    let d = dunia(pool).await;
    let lap = laporan_diunggah(&d).await;
    let (log, _) = diajukan(&d).await;

    let a = antrean(&d, &d.mentor).await.json();
    assert_eq!(a["total"], 2, "{a}");
    let jenis: Vec<&str> = a["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["jenis"].as_str().unwrap())
        .collect();
    assert!(jenis.contains(&"logbook") && jenis.contains(&"laporan"));
    let tugas_lap = a["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["jenis"] == "laporan")
        .unwrap();
    assert_eq!(tugas_lap["id"], lap.as_str());
    assert_eq!(tugas_lap["judul"], "Laporan Progres");
    assert_eq!(tugas_lap["nomor"], 1);
    assert_eq!(tugas_lap["sebagai"], "mentor_mitra");
    assert_eq!(tugas_lap["terlambat"], true); // diunggah setelah tenggat slot 1
    let tugas_log = a["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["jenis"] == "logbook")
        .unwrap();
    assert_eq!(tugas_log["id"], log.as_str());
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
    assert_eq!(antrean(&d, &d.mentor_lain).await.json()["total"], 0);

    // Setelah Mentor memeriksa laporan, tugasnya pindah ke Dosen; logbook tetap di antrean Mentor.
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &lap, "periksa", None)
            .await
            .status,
        200
    );
    assert_eq!(antrean(&d, &d.mentor).await.json()["total"], 1);
    let dos = antrean(&d, &d.dosen).await.json();
    assert_eq!(dos["total"], 1);
    assert_eq!(dos["tugas"][0]["jenis"], "laporan");
    assert_eq!(dos["tugas"][0]["sebagai"], "dosen_pembimbing");
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &lap, "terima", None)
            .await
            .status,
        200
    );
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
}

// ---------------------------------------------------------------- presensi (irisan A): pagar basis data dan jadwal

async fn penempatan_aktif(d: &Dunia) -> Uuid {
    sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

/// Menyisipkan presensi langsung ke basis data (irisan A belum punya endpoint). `hasil` menentukan konfirmasi awal.
async fn sisip_presensi(
    d: &Dunia,
    hari: i32,
    jenis: &str,
    hasil: &str,
) -> Result<Uuid, sqlx::Error> {
    let konfirmasi = if hasil == "sesuai_titik" {
        "tidak_perlu"
    } else {
        "menunggu"
    };
    sqlx::query_scalar(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m,
                               jarak_m, hasil, konfirmasi)
         VALUES ($1, $2, current_date - $3, $4::jenis_presensi, 'presensi/acak', -6.175392, 106.827153, 12.5, 30,
                 $5::hasil_presensi, $6::konfirmasi_presensi) RETURNING id",
    )
    .bind(d.berkas)
    .bind(penempatan_aktif(d).await)
    .bind(hari)
    .bind(jenis)
    .bind(hasil)
    .bind(konfirmasi)
    .fetch_one(&d.pool)
    .await
}

async fn ubah_sql(d: &Dunia, sql: &str, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(sql).bind(id).execute(&d.pool).await.map(|_| ())
}

#[sqlx::test]
async fn presensi_tidak_bisa_diubah_dihapus_atau_dikosongkan_setelah_terkirim(pool: PgPool) {
    let d = dunia(pool).await;
    let id = sisip_presensi(&d, 1, "masuk", "sesuai_titik")
        .await
        .unwrap();
    // Waktu terisi oleh basis data (server), dan satu jenis per penempatan per hari.
    let dari_server: bool = sqlx::query_scalar(
        "SELECT abs(extract(epoch FROM now() - waktu)) < 60 FROM presensi WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(dari_server);
    assert!(sisip_presensi(&d, 1, "masuk", "sesuai_titik")
        .await
        .is_err());
    assert!(sisip_presensi(&d, 1, "pulang", "sesuai_titik")
        .await
        .is_ok());
    // Hasil sesuai titik tidak menunggu konfirmasi, dan sebaliknya: pasangan lain ditolak constraint.
    let salah = sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m, hasil, konfirmasi)
         VALUES ($1, $2, current_date - 5, 'masuk', 'x', 0, 0, 1, 'sesuai_titik', 'menunggu')",
    )
    .bind(d.berkas)
    .bind(penempatan_aktif(&d).await)
    .execute(&d.pool)
    .await;
    assert!(salah.is_err());

    for sql in [
        "UPDATE presensi SET latitude = 1 WHERE id = $1",
        "UPDATE presensi SET waktu = now() - interval '2 hours' WHERE id = $1",
        "UPDATE presensi SET kunci_foto = 'lain' WHERE id = $1",
        "UPDATE presensi SET hasil = 'di_luar_titik', konfirmasi = 'menunggu' WHERE id = $1",
        "UPDATE presensi SET jarak_m = 0 WHERE id = $1",
        "UPDATE presensi SET alasan = 'diam-diam' WHERE id = $1",
        "DELETE FROM presensi WHERE id = $1",
    ] {
        assert!(ubah_sql(&d, sql, id).await.is_err(), "harus ditolak: {sql}");
    }
    assert!(sqlx::query("TRUNCATE presensi")
        .execute(&d.pool)
        .await
        .is_err());
    // Sesuai titik tidak bisa "dikonfirmasi": konfirmasi hanya dari 'menunggu'.
    assert!(ubah_sql(
        &d,
        "UPDATE presensi SET konfirmasi = 'dikonfirmasi', dikonfirmasi_oleh = (SELECT id FROM pengguna LIMIT 1), dikonfirmasi_pada = now() WHERE id = $1",
        id
    )
    .await
    .is_err());
}

#[sqlx::test]
async fn keputusan_presensi_hanya_sekali_dan_penolakan_wajib_beralasan(pool: PgPool) {
    let d = dunia(pool).await;
    let mentor: Uuid =
        sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'mentor@uji.test'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let a = sisip_presensi(&d, 2, "masuk", "di_luar_titik")
        .await
        .unwrap();
    let b = sisip_presensi(&d, 3, "masuk", "di_luar_titik")
        .await
        .unwrap();
    let keputusan = |id: Uuid, ke: &'static str, alasan: Option<&'static str>| {
        let pool = d.pool.clone();
        async move {
            sqlx::query(
                "UPDATE presensi SET konfirmasi = $2::konfirmasi_presensi, dikonfirmasi_oleh = $3, dikonfirmasi_pada = now(), alasan = $4
                 WHERE id = $1",
            )
            .bind(id)
            .bind(ke)
            .bind(mentor)
            .bind(alasan)
            .execute(&pool)
            .await
        }
    };
    // Menolak tanpa alasan ditolak; dengan alasan sah. Setelah diputuskan, tidak bisa diputuskan lagi atau diubah.
    assert!(keputusan(a, "ditolak", None).await.is_err());
    assert!(keputusan(a, "ditolak", Some("  ")).await.is_err());
    assert!(keputusan(a, "menunggu", None).await.is_err());
    assert!(keputusan(a, "tidak_perlu", None).await.is_err());
    assert!(keputusan(a, "ditolak", Some("Foto bukan di lokasi kerja"))
        .await
        .is_ok());
    assert!(keputusan(a, "dikonfirmasi", None).await.is_err());
    assert!(keputusan(a, "ditolak", Some("Alasan lain")).await.is_err());
    assert!(keputusan(b, "dikonfirmasi", None).await.is_ok());
    assert!(
        ubah_sql(&d, "UPDATE presensi SET alasan = 'ubah' WHERE id = $1", b)
            .await
            .is_err()
    );
    // Penanda penghapusan foto: sekali, dan metadata tetap.
    assert!(ubah_sql(
        &d,
        "UPDATE presensi SET foto_dihapus_pada = now() WHERE id = $1",
        b
    )
    .await
    .is_ok());
    assert!(ubah_sql(
        &d,
        "UPDATE presensi SET foto_dihapus_pada = now() WHERE id = $1",
        b
    )
    .await
    .is_err());
    let ada: i64 = sqlx::query_scalar("SELECT count(*) FROM presensi")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(ada, 2);
}

#[sqlx::test]
async fn izin_presensi_dijaga_basis_data(pool: PgPool) {
    let d = dunia(pool).await;
    let pen = penempatan_aktif(&d).await;
    let mhs: Uuid = sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'mhs@uji.test'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let mentor: Uuid =
        sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'mentor@uji.test'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let ajukan = |jenis: &'static str, tanggal: i32, lokasi: bool, bukti: bool| {
        let pool = d.pool.clone();
        let berkas = d.berkas;
        async move {
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, lokasi_nama, latitude,
                                            longitude, radius_m, kunci_bukti, diajukan_oleh)
                 VALUES ($1, $2, $3::jenis_izin_presensi, current_date + $4, 'Keperluan',
                         CASE WHEN $5 THEN 'Kantor klien' END, CASE WHEN $5 THEN -6.2 END, CASE WHEN $5 THEN 106.8 END,
                         CASE WHEN $5 THEN 100 END, CASE WHEN $6 THEN 'izin/acak' END, $7) RETURNING id",
            )
            .bind(berkas)
            .bind(pen)
            .bind(jenis)
            .bind(tanggal)
            .bind(lokasi)
            .bind(bukti)
            .bind(mhs)
            .fetch_one(&pool)
            .await
        }
    };
    // Lokasi Lain wajib membawa lokasi pembanding; Sakit dan Izin wajib membawa bukti dan tidak membawa lokasi.
    assert!(ajukan("lokasi_lain", 3, false, false).await.is_err());
    assert!(ajukan("sakit", 3, false, false).await.is_err());
    assert!(ajukan("izin", 3, true, true).await.is_err());
    let lokasi_lain = ajukan("lokasi_lain", 3, true, false).await.unwrap();
    let sakit = ajukan("sakit", 4, false, true).await.unwrap();
    // Satu izin yang berlaku per hari.
    assert!(ajukan("izin", 3, false, true).await.is_err());

    let putuskan = |id: Uuid, ke: &'static str, alasan: Option<&'static str>| {
        let pool = d.pool.clone();
        async move {
            sqlx::query(
                "UPDATE izin_presensi SET status = $2::status_izin_presensi, diputuskan_oleh = $3, diputuskan_pada = now(), alasan = $4
                 WHERE id = $1",
            )
            .bind(id)
            .bind(ke)
            .bind(mentor)
            .bind(alasan)
            .execute(&pool)
            .await
        }
    };
    assert!(putuskan(sakit, "ditolak", None).await.is_err());
    assert!(putuskan(sakit, "diajukan", None).await.is_err());
    assert!(putuskan(sakit, "ditolak", Some("Bukti tidak terbaca"))
        .await
        .is_ok());
    // Yang ditolak boleh diajukan ulang untuk hari yang sama; yang disetujui tidak bisa diputuskan lagi.
    assert!(ajukan("sakit", 4, false, true).await.is_ok());
    assert!(putuskan(lokasi_lain, "disetujui", None).await.is_ok());
    assert!(putuskan(lokasi_lain, "ditolak", Some("Berubah pikiran"))
        .await
        .is_err());
    for sql in [
        "UPDATE izin_presensi SET keterangan = 'diubah' WHERE id = $1",
        "UPDATE izin_presensi SET tanggal = current_date WHERE id = $1",
        "UPDATE izin_presensi SET latitude = 0 WHERE id = $1",
        "DELETE FROM izin_presensi WHERE id = $1",
    ] {
        assert!(
            ubah_sql(&d, sql, lokasi_lain).await.is_err(),
            "harus ditolak: {sql}"
        );
    }
    assert!(sqlx::query("TRUNCATE izin_presensi")
        .execute(&d.pool)
        .await
        .is_err());
}

fn jadwal_sah() -> Value {
    json!([
        { "hari": 1, "mulai": "08:00", "selesai": "17:00" },
        { "hari": 2, "mulai": "08:00", "selesai": "12:00" },
        { "hari": 2, "mulai": "13:00", "selesai": "17:00" },
    ])
}

#[sqlx::test]
async fn pic_mengisi_jadwal_kerja_lowongan_dan_isian_rusak_ditolak(pool: PgPool) {
    let d = dunia(pool).await;
    let mitra: Uuid = sqlx::query_scalar("SELECT id FROM mitra WHERE nama = 'PT Alfa'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let program: Uuid = sqlx::query_scalar("SELECT id FROM program LIMIT 1")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let buat = |jadwal: Value| json!({ "program_id": program, "judul": "Analis", "kuota": 3, "jadwal_kerja": jadwal });
    let rute = format!("/api/mitra/{mitra}/lowongan");
    // Jadwal sah tersimpan dan terbaca kembali.
    let r = panggil(&d.pool, "POST", &rute, &d.pic, Some(buat(jadwal_sah()))).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let id = r.json()["id"].as_str().unwrap().to_string();
    assert_eq!(r.json()["jadwal_kerja"], jadwal_sah());
    // Tanpa jadwal: null (belum ditetapkan), bukan galat.
    let tanpa = panggil(
        &d.pool,
        "POST",
        &rute,
        &d.pic,
        Some(json!({ "program_id": program, "judul": "Tanpa jadwal", "kuota": 3 })),
    )
    .await;
    assert_eq!(tanpa.status, 201);
    assert!(tanpa.json()["jadwal_kerja"].is_null());
    // Isian rusak: 422 dengan pesan yang menjelaskan perbaikannya.
    for rusak in [
        json!([]),
        json!([{ "hari": 9, "mulai": "08:00", "selesai": "17:00" }]),
        json!([{ "hari": 1, "mulai": "17:00", "selesai": "08:00" }]),
        json!([{ "hari": 1, "mulai": "8:00", "selesai": "17:00" }]),
        json!([{ "hari": 1, "mulai": "08:00", "selesai": "12:00" }, { "hari": 1, "mulai": "11:00", "selesai": "17:00" }]),
    ] {
        let r = panggil(&d.pool, "POST", &rute, &d.pic, Some(buat(rusak.clone()))).await;
        assert_eq!(r.status, 422, "{rusak}: {:?}", r.json());
        assert!(!r.json()["pesan"].as_str().unwrap().is_empty());
    }
    // Hanya PIC mitra itu: PIC mitra lain, mentor, dan mahasiswa ditolak 403.
    for sesi in [&d.mentor, &d.mhs, &d.staf] {
        let r = panggil(&d.pool, "POST", &rute, sesi, Some(buat(jadwal_sah()))).await;
        assert_eq!(r.status, 403);
    }
    // PUT mengganti jadwal, dan null menghapusnya.
    let ubah = |jadwal: Value| json!({ "judul": "Analis", "kuota": 3, "jadwal_kerja": jadwal });
    let baru = json!([{ "hari": 5, "mulai": "09:00", "selesai": "15:00" }]);
    let r = panggil(
        &d.pool,
        "PUT",
        &format!("/api/lowongan/{id}"),
        &d.pic,
        Some(ubah(baru.clone())),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["jadwal_kerja"], baru);
    let r = panggil(
        &d.pool,
        "PUT",
        &format!("/api/lowongan/{id}"),
        &d.pic,
        Some(ubah(Value::Null)),
    )
    .await;
    assert_eq!(r.status, 200);
    assert!(r.json()["jadwal_kerja"].is_null());
}

#[sqlx::test]
async fn jadwal_kerja_pada_learning_agreement_beku(pool: PgPool) {
    let d = dunia(pool).await;
    let la: Uuid = sqlx::query_scalar(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah, jadwal_kerja)
         VALUES ($1, 1, 'isi', sha256('isi'::bytea), '[]', '[]', $2) RETURNING id",
    )
    .bind(penempatan_aktif(&d).await)
    .bind(jadwal_sah())
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(ubah_sql(
        &d,
        "UPDATE learning_agreement SET jadwal_kerja = NULL WHERE id = $1",
        la
    )
    .await
    .is_err());
    assert!(
        sqlx::query("UPDATE learning_agreement SET jadwal_kerja = '[]' WHERE id = $1")
            .bind(la)
            .execute(&d.pool)
            .await
            .is_err()
    );
    let tetap: Value =
        sqlx::query_scalar("SELECT jadwal_kerja FROM learning_agreement WHERE id = $1")
            .bind(la)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(tetap, jadwal_sah());
}

// ---------------------------------------------------------------- presensi (irisan B): absen, kalender, dan foto

const JPEG: &[u8] = &[
    0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F', 0, 1,
];
// Titik acuan (Monas, Jakarta) dan posisi sekitar 1,1 km di utaranya.
const LAT: f64 = -6.175392;
const LON: f64 = 106.827153;
const LAT_JAUH: f64 = -6.165392;

fn jadwal_sepanjang_minggu() -> Value {
    Value::Array(
        (1..=7)
            .map(|h| json!({ "hari": h, "mulai": "00:00", "selesai": "23:59" }))
            .collect(),
    )
}

async fn hari_wib_ini(pool: &PgPool) -> i32 {
    sqlx::query_scalar("SELECT extract(isodow FROM now() AT TIME ZONE 'Asia/Jakarta')::int")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn id_pengguna(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM pengguna WHERE email = $1")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// LA berlaku bertiga tanda tangan untuk penempatan berkas uji, dengan jadwal kerja dan persetujuan lokasi yang diatur.
async fn la_berlaku(d: &Dunia, jadwal: Option<Value>, lokasi_disetujui: bool) {
    let pen = penempatan_aktif(d).await;
    let la: Uuid = sqlx::query_scalar(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah, jadwal_kerja)
         VALUES ($1, 1, 'Isi LA', sha256('Isi LA'::bytea), '[]', '[]', $2) RETURNING id",
    )
    .bind(pen)
    .bind(jadwal)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    if !lokasi_disetujui {
        // Tanda tangan lama (sebelum migrasi irisan A) tidak punya persetujuan lokasi; constraint NOT VALID hanya
        // berlaku untuk baris baru, jadi keadaan itu ditiru dengan melepasnya.
        sqlx::query("ALTER TABLE tanda_tangan_la DROP CONSTRAINT tanda_tangan_la_lokasi_mahasiswa")
            .execute(&d.pool)
            .await
            .unwrap();
    }
    let pelaku = [
        (id_pengguna(&d.pool, "mhs@uji.test").await, "mahasiswa"),
        (id_pengguna(&d.pool, "pic@uji.test").await, "pic_mitra"),
        (id_pengguna(&d.pool, "kaprodi@uji.test").await, "kaprodi"),
    ];
    for (i, (orang, peran)) in pelaku.iter().enumerate() {
        sqlx::query(
            "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi, persetujuan_lokasi)
             VALUES ($1, $2, $3, $4::peran, sha256('Isi LA'::bytea), true, $5)",
        )
        .bind(la)
        .bind(i16::try_from(i + 1).unwrap())
        .bind(orang)
        .bind(peran)
        .bind(lokasi_disetujui)
        .execute(&d.pool)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE learning_agreement SET status = $2::status_la,
                    berlaku_pada = CASE WHEN $2 = 'berlaku' THEN now() END WHERE id = $1",
        )
        .bind(la)
        .bind(["ttd_mahasiswa", "ttd_mitra", "berlaku"][i])
        .execute(&d.pool)
        .await
        .unwrap();
    }
}

/// Titik absen terverifikasi Staf Biro pada lowongan penempatan.
async fn titik_terverifikasi(d: &Dunia) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO titik_absen (lowongan_id, nama, latitude, longitude, radius_m, diverifikasi_oleh, diverifikasi_pada)
         SELECT lowongan_id, 'Kantor', -6.175392, 106.827153, 100,
                (SELECT id FROM pengguna WHERE email = 'staf@uji.test'), now()
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif' RETURNING id",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

/// Dunia siap absen: LA berlaku sepanjang minggu, persetujuan lokasi ada, satu titik terverifikasi.
async fn dunia_absen(pool: PgPool) -> Dunia {
    let d = dunia(pool).await;
    la_berlaku(&d, Some(jadwal_sepanjang_minggu()), true).await;
    titik_terverifikasi(&d).await;
    d
}

/// Kode di layar mitra penempatan berkas uji pada `waktu` (ekspresi SQL).
async fn kode_layar(pool: &PgPool, waktu: &str) -> String {
    let (rahasia, waktu): (Vec<u8>, chrono::DateTime<chrono::Utc>) = sqlx::query_as(&format!(
        "SELECT m.rahasia_absen, {waktu} FROM penempatan pe JOIN lowongan l ON l.id = pe.lowongan_id
         JOIN mitra m ON m.id = l.mitra_id LIMIT 1"
    ))
    .fetch_one(pool)
    .await
    .unwrap();
    kode_sekarang(&rahasia, waktu)
}

async fn absen_mentah(
    d: &Dunia,
    sesi: &Sesi,
    query: &str,
    header: &[(&str, &str)],
    isi: &[u8],
) -> common::Respons {
    let mut b = Request::builder()
        .method("POST")
        .uri(format!("/api/presensi/berkas/{}/absen?{query}", d.berkas))
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str())
        .header("content-type", "application/octet-stream");
    for (k, v) in header {
        b = b.header(*k, *v);
    }
    kirim_toko(d, b.body(Body::from(isi.to_vec())).unwrap()).await
}

async fn absen(
    d: &Dunia,
    sesi: &Sesi,
    jenis: &str,
    lat: f64,
    lon: f64,
    akurasi: f64,
) -> common::Respons {
    // Mahasiswa di tempat magang memasukkan kode yang sedang tampil di layar mitra.
    let kode = kode_layar(&d.pool, "now()").await;
    absen_mentah(
        d,
        sesi,
        &format!("jenis={jenis}&latitude={lat}&longitude={lon}&akurasi_m={akurasi}&kode={kode}"),
        &[],
        JPEG,
    )
    .await
}

async fn kalender(d: &Dunia, sesi: &Sesi, tambahan: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/presensi/berkas/{}{tambahan}", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn foto_get(d: &Dunia, sesi: &Sesi, rute: &str) -> common::Respons {
    kirim_toko(d, common::http::minta("GET", rute, Some(sesi), None)).await
}

async fn jumlah_presensi(d: &Dunia) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM presensi")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn absen_sesuai_titik_tercatat_dengan_foto_audit_dan_tanpa_koordinat_di_audit(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 12.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["hasil"], "sesuai_titik");
    assert_eq!(j["konfirmasi"], "tidak_perlu");
    assert_eq!(j["jenis"], "masuk");
    assert!(j["jarak_m"].as_f64().unwrap() < 1.0);
    assert!(j["sebab"].is_null());
    assert_eq!(j["foto_tersedia"], true);

    // Foto tersimpan di penyimpanan dengan nama acak di bawah berkasnya.
    let kunci: String = sqlx::query_scalar("SELECT kunci_foto FROM presensi")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert!(kunci.starts_with(&format!("presensi/{}/", d.berkas)) && kunci.ends_with(".jpg"));
    assert_eq!(d.toko.ambil(&kunci).await.unwrap().to_vec(), JPEG.to_vec());

    // Riwayat dan audit tercatat; audit tidak memuat koordinat mentah (minimisasi data).
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM riwayat_status WHERE entitas = 'presensi' AND aksi = 'absen_masuk' AND ke_status = 'tidak_perlu'"
        )
        .await,
        "1"
    );
    let audit: String = skalar(
        &d.pool,
        "SELECT nilai_baru::text FROM jejak_audit WHERE entitas = 'presensi' AND aksi = 'absen_masuk'",
    )
    .await;
    assert!(
        !audit.contains("latitude") && !audit.contains("longitude") && !audit.contains("106.8")
    );

    // Pulang sesudah masuk sah; masuk atau pulang kedua kali: 409.
    assert_eq!(
        absen(&d, &d.mhs, "pulang", LAT, LON, 12.0).await.status,
        201
    );
    assert_eq!(absen(&d, &d.mhs, "masuk", LAT, LON, 12.0).await.status, 409);
    assert_eq!(
        absen(&d, &d.mhs, "pulang", LAT, LON, 12.0).await.status,
        409
    );
    assert_eq!(jumlah_presensi(&d).await, 2);
}

#[sqlx::test]
async fn waktu_dan_tanggal_dari_klien_diabaikan_semuanya_dari_server(pool: PgPool) {
    let d = dunia_absen(pool).await;
    // Klien mencoba mengirim waktu lewat query, nama lain, dan header: tidak satu pun dipakai.
    let r = absen_mentah(
        &d,
        &d.mhs,
        &format!(
            "jenis=masuk&latitude={LAT}&longitude={LON}&akurasi_m=10&waktu=2020-01-01T09:00:00Z&tanggal=2020-01-01&jam=09:00&dicatat_pada=2020-01-01T09:00:00%2B07:00"
        ),
        &[
            ("date", "Wed, 01 Jan 2020 02:00:00 GMT"),
            ("x-waktu", "2020-01-01T09:00:00Z"),
            ("x-tanggal", "2020-01-01"),
        ],
        JPEG,
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let (dekat_sekarang, tanggal_sama): (bool, bool) = sqlx::query_as(
        "SELECT abs(extract(epoch FROM now() - waktu)) < 60,
                tanggal = (now() AT TIME ZONE 'Asia/Jakarta')::date
         FROM presensi",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(dekat_sekarang, "waktu presensi harus dari server");
    assert!(tanggal_sama, "tanggal presensi harus tanggal WIB server");
    let jam_db: String = skalar(
        &d.pool,
        "SELECT to_char(waktu AT TIME ZONE 'Asia/Jakarta', 'HH24:MI') FROM presensi",
    )
    .await;
    assert_eq!(r.json()["jam"], jam_db);
    assert_ne!(r.json()["tanggal"], "2020-01-01");
    // Tidak ada tanggal 2020 di mana pun.
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM presensi WHERE tanggal < current_date - 1"
        )
        .await,
        "0"
    );
}

#[sqlx::test]
async fn di_luar_titik_tetap_tercatat_menunggu_dan_mencatat_sebabnya(pool: PgPool) {
    let d = dunia_absen(pool).await;
    // Di luar radius.
    let r = absen(&d, &d.mhs, "masuk", LAT_JAUH, LON, 8.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["hasil"], "di_luar_titik");
    assert_eq!(r.json()["konfirmasi"], "menunggu");
    assert_eq!(r.json()["sebab"], "di_luar_radius");
    assert!(r.json()["jarak_m"].as_f64().unwrap() > 1000.0);
    // GPS lemah walau koordinatnya tepat di titik.
    let r = absen(&d, &d.mhs, "pulang", LAT, LON, 80.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["hasil"], "di_luar_titik");
    assert_eq!(r.json()["sebab"], "gps_lemah");
    // Kalender menurunkan sebab yang sama dari data tersimpan.
    let k = kalender(&d, &d.mhs, "").await;
    assert_eq!(k.status, 200, "{:?}", k.json());
    let p = k.json()["presensi"].as_array().unwrap().clone();
    assert_eq!(p.len(), 2);
    assert_eq!(p[0]["sebab"], "di_luar_radius");
    assert_eq!(p[1]["sebab"], "gps_lemah");
    assert_eq!(p[0]["konfirmasi"], "menunggu");
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM riwayat_status WHERE entitas = 'presensi' AND ke_status = 'menunggu'"
        )
        .await,
        "2"
    );
}

#[sqlx::test]
async fn titik_yang_belum_diverifikasi_tidak_dipakai_sebagai_pembanding(pool: PgPool) {
    let d = dunia(pool).await;
    la_berlaku(&d, Some(jadwal_sepanjang_minggu()), true).await;
    sqlx::query(
        "INSERT INTO titik_absen (lowongan_id, nama, latitude, longitude, radius_m)
         SELECT lowongan_id, 'Belum diverifikasi', -6.175392, 106.827153, 100 FROM penempatan WHERE berkas_id = $1",
    )
    .bind(d.berkas)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["hasil"], "di_luar_titik");
    assert_eq!(r.json()["sebab"], "tanpa_titik");
    assert!(r.json()["jarak_m"].is_null());
}

#[sqlx::test]
async fn izin_lokasi_lain_yang_disetujui_menjadi_pembanding_menggantikan_titik(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let mhs = id_pengguna(&d.pool, "mhs@uji.test").await;
    let mentor = id_pengguna(&d.pool, "mentor@uji.test").await;
    sqlx::query(
        "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, lokasi_nama, latitude, longitude,
                                    radius_m, diajukan_oleh, status, diputuskan_oleh, diputuskan_pada)
         VALUES ($1, $2, 'lokasi_lain', (now() AT TIME ZONE 'Asia/Jakarta')::date, 'Kunjungan klien', 'Kantor klien',
                 -6.2, 106.8, 200, $3, 'disetujui', $4, now())",
    )
    .bind(d.berkas)
    .bind(penempatan_aktif(&d).await)
    .bind(mhs)
    .bind(mentor)
    .execute(&d.pool)
    .await
    .unwrap();
    // Di titik kantor biasa, hari ini dibandingkan dengan lokasi izin, jadi di luar titik.
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.json()["hasil"], "di_luar_titik", "{:?}", r.json());
    assert_eq!(r.json()["memakai_izin_lokasi"], true);
    // Di lokasi izin: sesuai.
    let r = absen(&d, &d.mhs, "pulang", -6.2, 106.8, 5.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["hasil"], "sesuai_titik");
    assert_eq!(r.json()["memakai_izin_lokasi"], true);
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM presensi WHERE izin_id IS NOT NULL AND titik_id IS NULL"
        )
        .await,
        "2"
    );
}

#[sqlx::test]
async fn izin_sakit_hari_ini_menolak_absen_dan_pulang_wajib_sesudah_masuk(pool: PgPool) {
    let d = dunia_absen(pool).await;
    // Pulang sebelum masuk: 409.
    let r = absen(&d, &d.mhs, "pulang", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("absen masuk"));
    let mhs = id_pengguna(&d.pool, "mhs@uji.test").await;
    sqlx::query(
        "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, kunci_bukti, diajukan_oleh)
         VALUES ($1, $2, 'sakit', (now() AT TIME ZONE 'Asia/Jakarta')::date, 'Demam', 'izin/acak', $3)",
    )
    .bind(d.berkas)
    .bind(penempatan_aktif(&d).await)
    .bind(mhs)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("izin sakit"));
    assert_eq!(jumlah_presensi(&d).await, 0);
}

#[sqlx::test]
async fn absen_di_luar_jam_kerja_atau_hari_bukan_kerja_ditolak_dengan_penjelasan(pool: PgPool) {
    let d = dunia(pool).await;
    let hari_lain = hari_wib_ini(&d.pool).await % 7 + 1;
    la_berlaku(
        &d,
        Some(json!([{ "hari": hari_lain, "mulai": "08:00", "selesai": "17:00" }])),
        true,
    )
    .await;
    titik_terverifikasi(&d).await;
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("bukan hari kerja"));
    assert_eq!(jumlah_presensi(&d).await, 0);
    // Keadaan hari ini menjelaskan hal yang sama dan menonaktifkan kedua tombol.
    let h = kalender(&d, &d.mhs, "").await.json()["hari_ini"].clone();
    assert_eq!(h["dalam_jam_kerja"], false);
    assert_eq!(h["bisa_masuk"], false);
    assert_eq!(h["bisa_pulang"], false);
    assert!(h["alasan"].as_str().unwrap().contains("bukan hari kerja"));
}

#[sqlx::test]
async fn jam_kerja_hari_ini_dibaca_dari_jam_server_bukan_klien(pool: PgPool) {
    let d = dunia(pool).await;
    // Rentang setengah jam yang pasti tidak mencakup "sekarang" (WIB), setiap hari.
    let menit_ini: i32 = sqlx::query_scalar(
        "SELECT (extract(hour FROM now() AT TIME ZONE 'Asia/Jakarta') * 60 + extract(minute FROM now() AT TIME ZONE 'Asia/Jakarta'))::int",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let mulai = if menit_ini < 600 {
        menit_ini + 240
    } else {
        menit_ini - 360
    };
    let selesai = mulai + 30;
    let teks = |m: i32| format!("{:02}:{:02}", m / 60, m % 60);
    la_berlaku(
        &d,
        Some(Value::Array(
            (1..=7)
                .map(|h| json!({ "hari": h, "mulai": teks(mulai), "selesai": teks(selesai) }))
                .collect(),
        )),
        true,
    )
    .await;
    titik_terverifikasi(&d).await;
    let r = absen_mentah(
        &d,
        &d.mhs,
        &format!(
            "jenis=masuk&latitude={LAT}&longitude={LON}&akurasi_m=5&jam={}",
            teks(mulai + 5)
        ),
        &[("date", "Wed, 01 Jan 2020 02:00:00 GMT")],
        JPEG,
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("jam kerja"));
    assert_eq!(jumlah_presensi(&d).await, 0);
}

#[sqlx::test]
async fn syarat_la_dan_penempatan_diperiksa_sebelum_absen(pool: PgPool) {
    // Belum ada LA berlaku.
    let d = dunia(pool).await;
    titik_terverifikasi(&d).await;
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("Learning Agreement"));
    assert_eq!(jumlah_presensi(&d).await, 0);
}

#[sqlx::test]
async fn tanpa_persetujuan_lokasi_atau_jadwal_kerja_absen_ditolak_dengan_cara_memperbaiki(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    titik_terverifikasi(&d).await;
    la_berlaku(&d, Some(jadwal_sepanjang_minggu()), false).await;
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("persetujuan lokasi"));
    assert!(r.json()["pesan"].as_str().unwrap().contains("amandemen"));
    assert_eq!(jumlah_presensi(&d).await, 0);
}

#[sqlx::test]
async fn tanpa_jadwal_kerja_pada_la_absen_ditolak(pool: PgPool) {
    let d = dunia(pool).await;
    titik_terverifikasi(&d).await;
    la_berlaku(&d, None, true).await;
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("Jadwal kerja belum ditetapkan"));
}

#[sqlx::test]
async fn penempatan_yang_sudah_ditutup_tidak_bisa_dipakai_absen(pool: PgPool) {
    let d = dunia_absen(pool).await;
    sqlx::query(
        "UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE berkas_id = $1",
    )
    .bind(d.berkas)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("penempatan aktif"));
}

#[sqlx::test]
async fn hanya_mahasiswa_pemilik_yang_bisa_absen_tidak_ada_input_atas_nama(pool: PgPool) {
    let d = dunia_absen(pool).await;
    for (nama, sesi) in [
        ("mahasiswa lain", &d.mhs_lain),
        ("mentor", &d.mentor),
        ("mentor mitra lain", &d.mentor_lain),
        ("dosen", &d.dosen),
        ("pic", &d.pic),
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("biro it", &d.biro_it),
    ] {
        let r = absen(&d, sesi, "masuk", LAT, LON, 5.0).await;
        assert_eq!(r.status, 403, "{nama}: {:?}", r.json());
    }
    assert_eq!(jumlah_presensi(&d).await, 0);
    // Tanpa sesi: 401.
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/presensi/berkas/{}/absen?jenis=masuk&latitude={LAT}&longitude={LON}&akurasi_m=5",
            d.berkas
        ))
        .body(Body::from(JPEG.to_vec()))
        .unwrap();
    assert_eq!(kirim_toko(&d, req).await.status, 401);
}

#[sqlx::test]
async fn foto_wajib_dari_kamera_jenis_ukuran_dan_lokasi_diperiksa(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let q = format!("jenis=masuk&latitude={LAT}&longitude={LON}&akurasi_m=5");
    // Bukan gambar (PDF, teks) dan kosong: 422. Gambar PNG diterima jenisnya.
    for isi in [&b"%PDF-1.7\n%%EOF"[..], b"bukan gambar", b""] {
        let r = absen_mentah(&d, &d.mhs, &q, &[], isi).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    // Lebih dari 5 MB: 413.
    let besar = [vec![0xFF, 0xD8, 0xFF], vec![0u8; 5 * 1024 * 1024 + 1]].concat();
    assert_eq!(absen_mentah(&d, &d.mhs, &q, &[], &besar).await.status, 413);
    // Koordinat dan akurasi tidak valid: 422. Bukan angka: ditolak sebelum diproses.
    for salah in [
        "jenis=masuk&latitude=91&longitude=106&akurasi_m=5",
        "jenis=masuk&latitude=-6&longitude=181&akurasi_m=5",
        "jenis=masuk&latitude=-6&longitude=106&akurasi_m=-1",
        "jenis=masuk&latitude=NaN&longitude=106&akurasi_m=5",
    ] {
        let r = absen_mentah(&d, &d.mhs, salah, &[], JPEG).await;
        assert_eq!(r.status, 422, "{salah}: {:?}", r.json());
    }
    for rusak in [
        "jenis=masuk&latitude=abc&longitude=106&akurasi_m=5",
        "jenis=sore&latitude=-6&longitude=106&akurasi_m=5",
        "latitude=-6&longitude=106&akurasi_m=5",
    ] {
        let r = absen_mentah(&d, &d.mhs, rusak, &[], JPEG).await;
        assert!(r.status == 400 || r.status == 422, "{rusak}: {}", r.status);
    }
    assert_eq!(jumlah_presensi(&d).await, 0);
    // PNG sah diterima.
    let r = absen_mentah(&d, &d.mhs, &q, &[], PNG).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let kunci: String = skalar(&d.pool, "SELECT kunci_foto FROM presensi").await;
    assert!(kunci.ends_with(".png"));
}

#[sqlx::test]
async fn kalender_dibatasi_cakupan_dan_hari_ini_hanya_untuk_pemilik(pool: PgPool) {
    let d = dunia_absen(pool).await;
    assert_eq!(absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await.status, 201);
    // Pemilik: melihat hari ini; sesudah masuk tombol pulang yang aktif.
    let k = kalender(&d, &d.mhs, "").await;
    assert_eq!(k.status, 200, "{:?}", k.json());
    let h = k.json()["hari_ini"].clone();
    assert_eq!(h["sudah_masuk"], true);
    assert_eq!(h["bisa_masuk"], false);
    assert_eq!(h["bisa_pulang"], true);
    assert_eq!(k.json()["presensi"].as_array().unwrap().len(), 1);
    assert_eq!(k.json()["jadwal_kerja"], jadwal_sepanjang_minggu());
    // Titik absen terverifikasi ikut untuk peta; peran yang berhak membaca kalender melihat yang sama.
    assert_eq!(k.json()["titik"].as_array().unwrap().len(), 1);
    assert_eq!(k.json()["titik"][0]["nama"], "Kantor");
    assert_eq!(k.json()["titik"][0]["radius_m"], 100);
    assert!((k.json()["titik"][0]["latitude"].as_f64().unwrap() - LAT).abs() < 1e-6);
    // Pembaca lain yang berhak melihat presensinya, tetapi tidak keadaan tombol hari ini.
    for (nama, sesi) in [
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
        ("kaprodi prodi itu", &d.kaprodi),
        ("staf", &d.staf),
        ("kepala", &d.kepala),
    ] {
        let k = kalender(&d, sesi, "").await;
        assert_eq!(k.status, 200, "{nama}: {:?}", k.json());
        assert_eq!(k.json()["presensi"].as_array().unwrap().len(), 1, "{nama}");
        assert!(k.json()["hari_ini"].is_null(), "{nama}");
    }
    // Di luar cakupan atau peran: 403.
    for (nama, sesi) in [
        ("mahasiswa lain", &d.mhs_lain),
        ("mentor mitra lain", &d.mentor_lain),
        ("kaprodi prodi lain", &d.kaprodi_lain),
        ("pic mitra", &d.pic),
        ("biro it", &d.biro_it),
    ] {
        assert_eq!(kalender(&d, sesi, "").await.status, 403, "{nama}");
    }
    // Bulan lain kosong; format bulan salah: 422.
    let kosong = kalender(&d, &d.mhs, "?bulan=2020-01").await;
    assert_eq!(kosong.status, 200);
    assert_eq!(kosong.json()["presensi"].as_array().unwrap().len(), 0);
    assert_eq!(kosong.json()["bulan"], "2020-01");
    assert_eq!(kalender(&d, &d.mhs, "?bulan=Januari").await.status, 422);
}

#[sqlx::test]
async fn foto_presensi_hanya_untuk_mentor_dosen_dan_biro_dengan_audit_dan_masa_simpan(
    pool: PgPool,
) {
    let d = dunia_absen(pool).await;
    let id = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await.json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rute = format!("/api/presensi/{id}/foto");
    for (nama, sesi) in [
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
        ("staf", &d.staf),
        ("kepala", &d.kepala),
    ] {
        let r = foto_get(&d, sesi, &rute).await;
        assert_eq!(r.status, 200, "{nama}: {:?}", r.json());
        assert_eq!(r.json()["berlaku_detik"], 300);
        assert!(r.json()["url"]
            .as_str()
            .unwrap()
            .contains(&format!("presensi/{}", d.berkas)));
        assert!(r.json()["nama"].as_str().unwrap().ends_with("-masuk.jpg"));
    }
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM jejak_audit WHERE aksi = 'lihat_foto_presensi'"
        )
        .await,
        "4"
    );
    // Pemilik sendiri, Kaprodi, PIC, mentor mitra lain, dan peran lain: 403. Foto wajah adalah data pribadi.
    for (nama, sesi) in [
        ("mahasiswa pemilik", &d.mhs),
        ("mahasiswa lain", &d.mhs_lain),
        ("kaprodi", &d.kaprodi),
        ("pic", &d.pic),
        ("mentor mitra lain", &d.mentor_lain),
        ("biro it", &d.biro_it),
    ] {
        let r = foto_get(&d, sesi, &rute).await;
        assert_eq!(r.status, 403, "{nama}");
    }
    assert_eq!(
        foto_get(
            &d,
            &d.mentor,
            &format!("/api/presensi/{}/foto", Uuid::new_v4())
        )
        .await
        .status,
        404
    );
    // Setelah foto dihapus masa simpan: 410, catatan presensi tetap tampil di kalender.
    sqlx::query("UPDATE presensi SET foto_dihapus_pada = now()")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = foto_get(&d, &d.mentor, &rute).await;
    assert_eq!(r.status, 410, "{:?}", r.json());
    assert_eq!(r.json()["kode"], "sudah_dihapus");
    let k = kalender(&d, &d.mentor, "").await.json();
    assert_eq!(k["presensi"][0]["foto_tersedia"], false);
}

// ---------------------------------------------------------------- presensi (irisan C): keputusan Mentor dan izin

/// Tanggal WIB menurut server digeser `n` hari, `YYYY-MM-DD`.
async fn tgl(d: &Dunia, n: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Jakarta')::date + $1, 'YYYY-MM-DD')",
    )
    .bind(n)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn aksi_presensi(d: &Dunia, sesi: &Sesi, id: &str, body: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/presensi/{id}/aksi"),
        sesi,
        Some(body),
    )
    .await
}

async fn aksi_izin(d: &Dunia, sesi: &Sesi, id: &str, body: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/presensi/izin/{id}/aksi"),
        sesi,
        Some(body),
    )
    .await
}

async fn ajukan_lokasi(d: &Dunia, sesi: &Sesi, body: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/presensi/berkas/{}/izin-lokasi", d.berkas),
        sesi,
        Some(body),
    )
    .await
}

fn isian_lokasi(tanggal: &str) -> Value {
    json!({
        "tanggal": tanggal, "keterangan": "Kunjungan ke kantor klien",
        "lokasi_nama": "Kantor klien", "latitude": -6.2, "longitude": 106.8, "radius_m": 200,
    })
}

async fn ajukan_bukti(d: &Dunia, sesi: &Sesi, query: &str, isi: &[u8]) -> common::Respons {
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/presensi/berkas/{}/izin-bukti?{query}",
            d.berkas
        ))
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str())
        .header("content-type", "application/octet-stream")
        .body(Body::from(isi.to_vec()))
        .unwrap();
    kirim_toko(d, req).await
}

async fn ajukan_sakit(d: &Dunia, sesi: &Sesi, jenis: &str, tanggal: &str) -> common::Respons {
    ajukan_bukti(
        d,
        sesi,
        &format!("jenis={jenis}&tanggal={tanggal}&keterangan=Demam%20tinggi"),
        PDF,
    )
    .await
}

fn id_json(r: &common::Respons) -> String {
    r.json()["id"].as_str().unwrap().to_string()
}

async fn status_konfirmasi(d: &Dunia, id: &str) -> String {
    skalar(
        &d.pool,
        &format!("SELECT konfirmasi::text FROM presensi WHERE id = '{id}'"),
    )
    .await
}

#[sqlx::test]
async fn mentor_mengonfirmasi_atau_menolak_absen_di_luar_titik_dengan_riwayat_dan_audit(
    pool: PgPool,
) {
    let d = dunia_absen(pool).await;
    let a = id_json(&absen(&d, &d.mhs, "masuk", LAT_JAUH, LON, 8.0).await);
    let b = id_json(&absen(&d, &d.mhs, "pulang", LAT_JAUH, LON, 8.0).await);
    assert_eq!(status_konfirmasi(&d, &a).await, "menunggu");

    let r = aksi_presensi(&d, &d.mentor, &a, json!({ "aksi": "konfirmasi" })).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["konfirmasi"], "dikonfirmasi");
    // Menolak wajib beralasan: kosong atau spasi saja 422, status tetap menunggu.
    for alasan in [json!(null), json!("   ")] {
        let r = aksi_presensi(
            &d,
            &d.mentor,
            &b,
            json!({ "aksi": "tolak", "alasan": alasan }),
        )
        .await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    assert_eq!(status_konfirmasi(&d, &b).await, "menunggu");
    let r = aksi_presensi(
        &d,
        &d.mentor,
        &b,
        json!({ "aksi": "tolak", "alasan": "Foto bukan di lokasi kerja" }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["konfirmasi"], "ditolak");

    // Keputusan final: tidak bisa diputuskan lagi, dengan aksi apa pun.
    for (id, aksi) in [
        (&a, json!({ "aksi": "tolak", "alasan": "Berubah" })),
        (&b, json!({ "aksi": "konfirmasi" })),
    ] {
        assert_eq!(aksi_presensi(&d, &d.mentor, id, aksi).await.status, 409);
    }
    // Riwayat dan audit tercatat atas nama Mentor, dalam transaksi yang sama.
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM riwayat_status WHERE entitas = 'presensi' AND dari_status = 'menunggu' AND peran = 'mentor_mitra'").await,
        "2"
    );
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM jejak_audit WHERE entitas = 'presensi' AND aksi IN ('konfirmasi_presensi', 'tolak_presensi')").await,
        "2"
    );
    // Mahasiswa melihat hasil dan alasan di kalender.
    let k = kalender(&d, &d.mhs, "").await.json();
    let p = k["presensi"].as_array().unwrap();
    assert_eq!(p[0]["konfirmasi"], "dikonfirmasi");
    assert_eq!(p[1]["konfirmasi"], "ditolak");
    assert_eq!(p[1]["alasan"], "Foto bukan di lokasi kerja");
}

#[sqlx::test]
async fn aksi_presensi_hanya_untuk_mentor_penempatan_dan_hanya_dari_menunggu(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let sesuai = id_json(&absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await);
    let menunggu = id_json(&absen(&d, &d.mhs, "pulang", LAT_JAUH, LON, 5.0).await);
    // Absen sesuai titik tidak punya aksi.
    let r = aksi_presensi(&d, &d.mentor, &sesuai, json!({ "aksi": "konfirmasi" })).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("sesuai titik"));
    // Peran salah atau di luar cakupan: 403, apa pun aksinya; tidak ada keputusan atas nama Mentor.
    for (nama, sesi) in [
        ("dosen pembimbing", &d.dosen),
        ("pic mitra", &d.pic),
        ("staf biro", &d.staf),
        ("kepala biro", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("mahasiswa pemilik", &d.mhs),
        ("mahasiswa lain", &d.mhs_lain),
        ("mentor mitra lain", &d.mentor_lain),
        ("kaprodi prodi lain", &d.kaprodi_lain),
        ("biro it", &d.biro_it),
    ] {
        for aksi in [
            json!({ "aksi": "konfirmasi" }),
            json!({ "aksi": "tolak", "alasan": "x" }),
        ] {
            let r = aksi_presensi(&d, sesi, &menunggu, aksi).await;
            assert_eq!(r.status, 403, "{nama}: {:?}", r.json());
        }
    }
    assert_eq!(status_konfirmasi(&d, &menunggu).await, "menunggu");
    assert_eq!(
        aksi_presensi(
            &d,
            &d.mentor,
            &Uuid::new_v4().to_string(),
            json!({ "aksi": "konfirmasi" })
        )
        .await
        .status,
        404
    );
    // Status tidak pernah dikirim dari klien, dan aksi asing ditolak.
    for rusak in [
        json!({ "aksi": "konfirmasi", "konfirmasi": "dikonfirmasi" }),
        json!({ "aksi": "setujui" }),
        json!({ "konfirmasi": "dikonfirmasi" }),
    ] {
        let r = aksi_presensi(&d, &d.mentor, &menunggu, rusak).await;
        assert!(r.status == 400 || r.status == 422, "{}", r.status);
    }
    assert_eq!(status_konfirmasi(&d, &menunggu).await, "menunggu");
}

#[sqlx::test]
async fn antrean_mentor_memuat_absen_dan_izin_dengan_tenggat_tiga_hari_kerja_dan_ikut_pindah(
    pool: PgPool,
) {
    let d = dunia_absen(pool).await;
    // Absen lama (waktu diatur langsung di basis data) dan absen baru lewat API.
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, waktu, kunci_foto, latitude, longitude, akurasi_m,
                               hasil, konfirmasi)
         SELECT $1, id, ((now() - interval '10 days') AT TIME ZONE 'Asia/Jakarta')::date, 'masuk',
                now() - interval '10 days', 'presensi/lama', -6.1, 106.8, 5, 'di_luar_titik', 'menunggu'
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .execute(&d.pool)
    .await
    .unwrap();
    let baru = id_json(&absen(&d, &d.mhs, "masuk", LAT_JAUH, LON, 5.0).await);
    let besok = tgl(&d, 1).await;
    let izin = id_json(&ajukan_lokasi(&d, &d.mhs, isian_lokasi(&besok)).await);
    let sakit = id_json(&ajukan_sakit(&d, &d.mhs, "sakit", &tgl(&d, -1).await).await);

    let a = antrean(&d, &d.mentor).await.json();
    assert_eq!(a["total"], 4, "{a}");
    assert_eq!(a["tenggat_presensi_hari_kerja"], 3);
    let jenis_tahap = |id: &str| {
        let t = a["tugas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()
            .clone();
        (
            t["jenis"].as_str().unwrap().to_string(),
            t["tahap"].as_str().unwrap().to_string(),
            t["sebagai"].as_str().unwrap().to_string(),
            t["judul"].as_str().unwrap().to_string(),
        )
    };
    assert_eq!(
        jenis_tahap(&baru),
        (
            "presensi".into(),
            "normal".into(),
            "mentor_mitra".into(),
            "Absen masuk di luar titik".into()
        )
    );
    assert_eq!(
        jenis_tahap(&izin),
        (
            "izin".into(),
            "normal".into(),
            "mentor_mitra".into(),
            "Izin lokasi lain".into()
        )
    );
    assert_eq!(jenis_tahap(&sakit).3, "Izin sakit");
    let lama = a["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["jenis"] == "presensi" && t["id"] != baru.as_str())
        .unwrap()
        .clone();
    assert_eq!(lama["tahap"], "lewat_tenggat");
    assert!(lama["umur_hari"].as_i64().unwrap() >= 10);
    assert_eq!(lama["status_label"], "Menunggu konfirmasi Mentor");

    // Dosen dan Mentor mitra lain tidak melihat tugas ini; Dosen tidak punya aksi atasnya.
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
    assert_eq!(antrean(&d, &d.mentor_lain).await.json()["total"], 0);

    // Mentor diganti oleh PIC (modul Mitra): antrean ikut pindah dan Mentor lama tidak berwenang lagi.
    let mitra_a = mitra_penempatan(&d).await;
    let (baru_id, mentor_baru) = pengguna_dengan_sesi(
        &d.pool,
        "mentor3@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra_a))],
    )
    .await;
    sqlx::query("UPDATE penempatan SET mentor_id = $2 WHERE berkas_id = $1 AND status = 'aktif'")
        .bind(d.berkas)
        .bind(baru_id)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(antrean(&d, &d.mentor).await.json()["total"], 0);
    assert_eq!(antrean(&d, &mentor_baru).await.json()["total"], 4);
    assert_eq!(
        aksi_presensi(&d, &d.mentor, &baru, json!({ "aksi": "konfirmasi" }))
            .await
            .status,
        403
    );
    assert_eq!(
        aksi_izin(&d, &d.mentor, &izin, json!({ "aksi": "setujui" }))
            .await
            .status,
        403
    );
    // Keputusan menghapus tugas dari antrean.
    assert_eq!(
        aksi_presensi(&d, &mentor_baru, &baru, json!({ "aksi": "konfirmasi" }))
            .await
            .status,
        200
    );
    assert_eq!(
        aksi_izin(&d, &mentor_baru, &izin, json!({ "aksi": "setujui" }))
            .await
            .status,
        200
    );
    assert_eq!(antrean(&d, &mentor_baru).await.json()["total"], 2);
}

#[sqlx::test]
async fn izin_lokasi_lain_diajukan_sebelum_hari_kerja_dan_divalidasi_server(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let hari_ini = tgl(&d, 0).await;
    // Tanggal tidak sah: hari ini, lampau, terlalu jauh, atau format salah. Tidak ada izin yang tersimpan.
    for tanggal in [
        hari_ini.clone(),
        tgl(&d, -1).await,
        tgl(&d, 31).await,
        "17-11-2026".into(),
        "besok".into(),
    ] {
        let r = ajukan_lokasi(&d, &d.mhs, isian_lokasi(&tanggal)).await;
        assert_eq!(r.status, 422, "{tanggal}: {:?}", r.json());
    }
    let besok = tgl(&d, 1).await;
    for (kolom, nilai) in [
        ("keterangan", json!("   ")),
        ("lokasi_nama", json!("")),
        ("latitude", json!(91)),
        ("longitude", json!(-181)),
        ("radius_m", json!(5)),
        ("radius_m", json!(5001)),
    ] {
        let mut salah = isian_lokasi(&besok);
        salah[kolom] = nilai;
        let r = ajukan_lokasi(&d, &d.mhs, salah.clone()).await;
        assert_eq!(r.status, 422, "{kolom}: {:?}", r.json());
    }
    // Status tidak pernah dikirim klien.
    let mut dengan_status = isian_lokasi(&besok);
    dengan_status["status"] = json!("disetujui");
    let r = ajukan_lokasi(&d, &d.mhs, dengan_status).await;
    assert!(r.status == 400 || r.status == 422);
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM izin_presensi").await,
        "0"
    );

    // Sah: tanggal besok dan paling jauh 30 hari ke depan.
    let r = ajukan_lokasi(&d, &d.mhs, isian_lokasi(&besok)).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["status"], "diajukan");
    assert_eq!(r.json()["jenis"], "lokasi_lain");
    assert_eq!(r.json()["ada_bukti"], false);
    assert_eq!(
        ajukan_lokasi(&d, &d.mhs, isian_lokasi(&tgl(&d, 30).await))
            .await
            .status,
        201
    );
    // Satu izin per hari: 409.
    assert_eq!(
        ajukan_lokasi(&d, &d.mhs, isian_lokasi(&besok)).await.status,
        409
    );
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM riwayat_status WHERE entitas = 'izin_presensi' AND aksi = 'ajukan'").await,
        "2"
    );
    // Hanya mahasiswa pemilik; tidak ada input atas nama.
    for (nama, sesi) in [
        ("mahasiswa lain", &d.mhs_lain),
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
        ("pic", &d.pic),
        ("staf", &d.staf),
        ("kaprodi", &d.kaprodi),
    ] {
        let r = ajukan_lokasi(&d, sesi, isian_lokasi(&tgl(&d, 2).await)).await;
        assert_eq!(r.status, 403, "{nama}");
    }
    // Izin muncul di kalender pemilik dan Mentor.
    let k = kalender(&d, &d.mentor, &format!("?bulan={}", &besok[..7]))
        .await
        .json();
    assert!(!k["izin"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn izin_lokasi_lain_hanya_untuk_hari_kerja_menurut_la(pool: PgPool) {
    let d = dunia(pool).await;
    let hari_ini = hari_wib_ini(&d.pool).await;
    // Jadwal hanya hari ini (dalam pekan): besok bukan hari kerja, tujuh hari lagi hari kerja yang sama.
    la_berlaku(
        &d,
        Some(json!([{ "hari": hari_ini, "mulai": "08:00", "selesai": "17:00" }])),
        true,
    )
    .await;
    let r = ajukan_lokasi(&d, &d.mhs, isian_lokasi(&tgl(&d, 1).await)).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("bukan hari kerja"));
    let r = ajukan_lokasi(&d, &d.mhs, isian_lokasi(&tgl(&d, 7).await)).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
}

#[sqlx::test]
async fn izin_sakit_dan_izin_wajib_bukti_tanggal_sah_dan_belum_absen(pool: PgPool) {
    let d = dunia_absen(pool).await;
    // Bukti: kosong, bukan PDF atau gambar, dan lebih dari 5 MB ditolak; jenis asing ditolak.
    let q = |jenis: &str, t: &str| format!("jenis={jenis}&tanggal={t}&keterangan=Demam");
    let hari_ini = tgl(&d, 0).await;
    assert_eq!(
        ajukan_bukti(&d, &d.mhs, &q("sakit", &hari_ini), b"")
            .await
            .status,
        422
    );
    assert_eq!(
        ajukan_bukti(&d, &d.mhs, &q("sakit", &hari_ini), b"bukan berkas")
            .await
            .status,
        422
    );
    let besar = [PDF.to_vec(), vec![0u8; 5 * 1024 * 1024]].concat();
    assert_eq!(
        ajukan_bukti(&d, &d.mhs, &q("sakit", &hari_ini), &besar)
            .await
            .status,
        413
    );
    let r = ajukan_bukti(&d, &d.mhs, &q("demam", &hari_ini), PDF).await;
    assert!(r.status == 400 || r.status == 422);
    assert_eq!(
        ajukan_bukti(
            &d,
            &d.mhs,
            &format!("jenis=sakit&tanggal={hari_ini}&keterangan=%20"),
            PDF
        )
        .await
        .status,
        422
    );
    // Tanggal: besok dan 4 hari lalu ditolak; hari ini dan 3 hari lalu sah.
    for t in [tgl(&d, 1).await, tgl(&d, -4).await] {
        let r = ajukan_sakit(&d, &d.mhs, "sakit", &t).await;
        assert_eq!(r.status, 422, "{t}: {:?}", r.json());
    }
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM izin_presensi").await,
        "0"
    );
    let r = ajukan_sakit(&d, &d.mhs, "sakit", &hari_ini).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["ada_bukti"], true);
    assert_eq!(r.json()["status"], "diajukan");
    let kunci: String = skalar(&d.pool, "SELECT kunci_bukti FROM izin_presensi").await;
    assert!(kunci.starts_with(&format!("presensi-izin/{}/", d.berkas)) && kunci.ends_with(".pdf"));
    assert_eq!(d.toko.ambil(&kunci).await.unwrap().to_vec(), PDF.to_vec());
    assert_eq!(
        ajukan_sakit(&d, &d.mhs, "izin", &tgl(&d, -3).await)
            .await
            .status,
        201
    );
    // Satu izin per hari, dan hari yang sudah punya presensi tidak bisa diberi izin.
    assert_eq!(
        ajukan_sakit(&d, &d.mhs, "izin", &hari_ini).await.status,
        409
    );
    let kemarin = tgl(&d, -2).await;
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m, hasil, konfirmasi)
         SELECT $1, id, $2::text::date, 'masuk', 'x', -6.1, 106.8, 5, 'sesuai_titik', 'tidak_perlu'
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .bind(&kemarin)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = ajukan_sakit(&d, &d.mhs, "sakit", &kemarin).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("sudah absen"));
    // Hanya mahasiswa pemilik.
    for sesi in [&d.mhs_lain, &d.mentor, &d.dosen, &d.pic, &d.staf] {
        assert_eq!(
            ajukan_sakit(&d, sesi, "sakit", &tgl(&d, -1).await)
                .await
                .status,
            403
        );
    }
}

#[sqlx::test]
async fn mentor_memutuskan_izin_dan_yang_ditolak_boleh_diajukan_lagi(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let hari_ini = tgl(&d, 0).await;
    let sakit = id_json(&ajukan_sakit(&d, &d.mhs, "sakit", &hari_ini).await);
    // Menolak wajib beralasan.
    let r = aksi_izin(&d, &d.mentor, &sakit, json!({ "aksi": "tolak" })).await;
    assert_eq!(r.status, 422);
    let r = aksi_izin(
        &d,
        &d.mentor,
        &sakit,
        json!({ "aksi": "tolak", "alasan": "Bukti tidak terbaca" }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditolak");
    // Final: tidak bisa diputuskan lagi.
    assert_eq!(
        aksi_izin(&d, &d.mentor, &sakit, json!({ "aksi": "setujui" }))
            .await
            .status,
        409
    );
    // Yang ditolak boleh diajukan ulang untuk hari yang sama, lalu disetujui.
    let ulang = id_json(&ajukan_sakit(&d, &d.mhs, "sakit", &hari_ini).await);
    let r = aksi_izin(&d, &d.mentor, &ulang, json!({ "aksi": "setujui" })).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "disetujui");
    assert_eq!(
        aksi_izin(
            &d,
            &d.mentor,
            &ulang,
            json!({ "aksi": "tolak", "alasan": "x" })
        )
        .await
        .status,
        409
    );
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM riwayat_status WHERE entitas = 'izin_presensi' AND peran = 'mentor_mitra'").await,
        "2"
    );
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM jejak_audit WHERE entitas = 'izin_presensi' AND aksi IN ('setujui_izin_presensi', 'tolak_izin_presensi')").await,
        "2"
    );
    // Izin sakit yang disetujui menutup absen hari itu.
    let r = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("izin sakit"));
    // Peran salah dan di luar cakupan: 403 (tidak ada keputusan atas nama Mentor).
    let lain = id_json(&ajukan_sakit(&d, &d.mhs, "izin", &tgl(&d, -1).await).await);
    for (nama, sesi) in [
        ("dosen", &d.dosen),
        ("pic", &d.pic),
        ("staf", &d.staf),
        ("kepala", &d.kepala),
        ("kaprodi", &d.kaprodi),
        ("mahasiswa pemilik", &d.mhs),
        ("mentor mitra lain", &d.mentor_lain),
        ("kaprodi prodi lain", &d.kaprodi_lain),
    ] {
        let r = aksi_izin(&d, sesi, &lain, json!({ "aksi": "setujui" })).await;
        assert_eq!(r.status, 403, "{nama}: {:?}", r.json());
    }
    assert_eq!(
        aksi_izin(
            &d,
            &d.mentor,
            &Uuid::new_v4().to_string(),
            json!({ "aksi": "setujui" })
        )
        .await
        .status,
        404
    );
    let r = aksi_izin(
        &d,
        &d.mentor,
        &lain,
        json!({ "aksi": "setujui", "status": "disetujui" }),
    )
    .await;
    assert!(r.status == 400 || r.status == 422);
    assert_eq!(
        skalar(
            &d.pool,
            &format!("SELECT status::text FROM izin_presensi WHERE id = '{lain}'")
        )
        .await,
        "diajukan"
    );
}

#[sqlx::test]
async fn izin_lokasi_lain_yang_disetujui_mentor_dipakai_saat_absen(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let mhs = id_pengguna(&d.pool, "mhs@uji.test").await;
    // Izin untuk hari ini disisipkan langsung (API mewajibkan diajukan sebelum harinya); keputusannya lewat API.
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, lokasi_nama, latitude, longitude,
                                    radius_m, diajukan_oleh)
         SELECT $1, id, 'lokasi_lain', (now() AT TIME ZONE 'Asia/Jakarta')::date, 'Kunjungan klien', 'Kantor klien',
                -6.2, 106.8, 200, $2
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif' RETURNING id",
    )
    .bind(d.berkas)
    .bind(mhs)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    // Belum diputuskan: pembandingnya masih titik biasa.
    let belum = absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await;
    assert_eq!(belum.json()["hasil"], "sesuai_titik", "{:?}", belum.json());
    assert_eq!(belum.json()["memakai_izin_lokasi"], false);
    let r = aksi_izin(&d, &d.mentor, &id.to_string(), json!({ "aksi": "setujui" })).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    // Sesudah disetujui, pulang dibandingkan dengan lokasi izin.
    let r = absen(&d, &d.mhs, "pulang", -6.2, 106.8, 5.0).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["hasil"], "sesuai_titik");
    assert_eq!(r.json()["memakai_izin_lokasi"], true);
}

#[sqlx::test]
async fn bukti_izin_hanya_untuk_mentor_dosen_dan_biro_dengan_audit(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let sakit = id_json(&ajukan_sakit(&d, &d.mhs, "sakit", &tgl(&d, 0).await).await);
    let lokasi = id_json(&ajukan_lokasi(&d, &d.mhs, isian_lokasi(&tgl(&d, 1).await)).await);
    let rute = format!("/api/presensi/izin/{sakit}/bukti");
    for (nama, sesi) in [
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
        ("staf", &d.staf),
        ("kepala", &d.kepala),
    ] {
        let r = foto_get(&d, sesi, &rute).await;
        assert_eq!(r.status, 200, "{nama}: {:?}", r.json());
        assert_eq!(r.json()["berlaku_detik"], 300);
        assert!(r.json()["nama"].as_str().unwrap().ends_with("-sakit.pdf"));
    }
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM jejak_audit WHERE aksi = 'lihat_bukti_izin_presensi'"
        )
        .await,
        "4"
    );
    // Bukti sakit adalah data kesehatan: pemilik sendiri, Kaprodi, PIC, dan Mentor mitra lain 403.
    for (nama, sesi) in [
        ("mahasiswa pemilik", &d.mhs),
        ("mahasiswa lain", &d.mhs_lain),
        ("kaprodi", &d.kaprodi),
        ("pic", &d.pic),
        ("mentor mitra lain", &d.mentor_lain),
        ("biro it", &d.biro_it),
    ] {
        assert_eq!(foto_get(&d, sesi, &rute).await.status, 403, "{nama}");
    }
    // Izin Lokasi Lain tidak punya bukti.
    assert_eq!(
        foto_get(&d, &d.mentor, &format!("/api/presensi/izin/{lokasi}/bukti"))
            .await
            .status,
        404
    );
    assert_eq!(
        foto_get(
            &d,
            &d.mentor,
            &format!("/api/presensi/izin/{}/bukti", Uuid::new_v4())
        )
        .await
        .status,
        404
    );
}

// ---------------------------------------------------------------- presensi (irisan E): masa simpan dan jam logbook

use immersion_backend::jobs::presensi::{hapus_kedaluwarsa, HasilPenghapusan};

/// Berkas uji masuk status akhir (`direkognisi` atau `ditutup`) `hari` hari yang lalu menurut riwayat.
async fn catat_status_akhir(d: &Dunia, ke: &str, hari: i32) {
    sqlx::query(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, waktu)
         VALUES ('berkas_immersion', $1, 'berjalan', $2, 'uji', now() - ($3::int * interval '1 day'))",
    )
    .bind(d.berkas)
    .bind(ke)
    .bind(hari)
    .execute(&d.pool)
    .await
    .unwrap();
}

async fn jalankan_penghapusan(d: &Dunia, masa: u32) -> HasilPenghapusan {
    hapus_kedaluwarsa(&d.pool, &d.toko, masa).await.unwrap()
}

#[sqlx::test]
async fn foto_dan_bukti_dihapus_setelah_masa_simpan_sejak_rekognisi_dan_idempoten(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let presensi_id = id_json(&absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await);
    let izin_id = id_json(&ajukan_sakit(&d, &d.mhs, "sakit", &tgl(&d, -1).await).await);
    let kunci_foto: String = skalar(&d.pool, "SELECT kunci_foto FROM presensi").await;
    let kunci_bukti: String = skalar(&d.pool, "SELECT kunci_bukti FROM izin_presensi").await;

    // Berkas masih berjalan (belum direkognisi): tidak ada yang dihapus.
    assert_eq!(
        jalankan_penghapusan(&d, 365).await,
        HasilPenghapusan::default()
    );
    assert!(d.toko.ambil(&kunci_foto).await.is_ok());
    // Direkognisi 364 hari lalu: masih dalam masa simpan 365 hari.
    catat_status_akhir(&d, "direkognisi", 364).await;
    assert_eq!(
        jalankan_penghapusan(&d, 365).await,
        HasilPenghapusan::default()
    );
    assert!(d.toko.ambil(&kunci_foto).await.is_ok() && d.toko.ambil(&kunci_bukti).await.is_ok());
    // Direkognisi 366 hari lalu: melewati masa simpan 365 hari, jadi dihapus.
    catat_status_akhir(&d, "direkognisi", 366).await;
    assert_eq!(
        jalankan_penghapusan(&d, 365).await,
        HasilPenghapusan { foto: 1, bukti: 1 }
    );
    assert!(
        d.toko.ambil(&kunci_foto).await.is_err(),
        "objek foto harus terhapus"
    );
    assert!(
        d.toko.ambil(&kunci_bukti).await.is_err(),
        "objek bukti harus terhapus"
    );

    // Baris tetap ada; hanya penandanya yang terisi, dan kalender menunjukkannya.
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM presensi WHERE foto_dihapus_pada IS NOT NULL"
        )
        .await,
        "1"
    );
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM izin_presensi WHERE bukti_dihapus_pada IS NOT NULL"
        )
        .await,
        "1"
    );
    let k = kalender(&d, &d.mentor, "").await.json();
    assert_eq!(k["presensi"][0]["foto_tersedia"], false);
    assert_eq!(k["presensi"][0]["hasil"], "sesuai_titik");
    // Izin bertanggal kemarin, jadi pada tanggal 1 ada di kalender bulan sebelumnya.
    let kemarin = tgl(&d, -1).await;
    let k = kalender(&d, &d.mentor, &format!("?bulan={}", &kemarin[..7]))
        .await
        .json();
    assert_eq!(k["izin"][0]["ada_bukti"], false);
    // Foto dan bukti yang sudah dihapus dijawab 410 dengan penjelasan.
    let r = foto_get(&d, &d.mentor, &format!("/api/presensi/{presensi_id}/foto")).await;
    assert_eq!(r.status, 410, "{:?}", r.json());
    let r = foto_get(
        &d,
        &d.mentor,
        &format!("/api/presensi/izin/{izin_id}/bukti"),
    )
    .await;
    assert_eq!(r.status, 410, "{:?}", r.json());
    assert_eq!(r.json()["kode"], "sudah_dihapus");
    // Audit tercatat atas nama sistem.
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM jejak_audit WHERE aksi IN ('hapus_foto_presensi', 'hapus_bukti_izin_presensi') AND pelaku_id IS NULL").await,
        "2"
    );
    // Idempoten: putaran berikutnya tidak menghapus atau mengaudit lagi.
    assert_eq!(
        jalankan_penghapusan(&d, 365).await,
        HasilPenghapusan::default()
    );
    assert_eq!(
        skalar(&d.pool, "SELECT count(*)::text FROM jejak_audit WHERE aksi IN ('hapus_foto_presensi', 'hapus_bukti_izin_presensi')").await,
        "2"
    );
    // Penanda tidak bisa diubah lagi dan baris tidak bisa dihapus (pagar basis data).
    assert!(sqlx::query("UPDATE presensi SET foto_dihapus_pada = NULL")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(
        sqlx::query("UPDATE izin_presensi SET bukti_dihapus_pada = NULL")
            .execute(&d.pool)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn berkas_ditutup_tanpa_rekognisi_juga_memulai_masa_simpan_dan_objek_hilang_tetap_ditandai(
    pool: PgPool,
) {
    let d = dunia_absen(pool).await;
    assert_eq!(absen(&d, &d.mhs, "masuk", LAT, LON, 5.0).await.status, 201);
    let kunci: String = skalar(&d.pool, "SELECT kunci_foto FROM presensi").await;
    catat_status_akhir(&d, "ditutup", 31).await;
    // Objek sudah hilang lebih dulu (mis. putaran sebelumnya gagal menandai): tetap ditandai tanpa galat.
    d.toko.hapus(&kunci).await.unwrap();
    assert_eq!(
        jalankan_penghapusan(&d, 30).await,
        HasilPenghapusan { foto: 1, bukti: 0 }
    );
    assert_eq!(
        skalar(
            &d.pool,
            "SELECT count(*)::text FROM presensi WHERE foto_dihapus_pada IS NOT NULL"
        )
        .await,
        "1"
    );
}

fn masa_simpan(env: &[(&str, &str)]) -> Result<u32, String> {
    let konfig = immersion_backend::config::Konfigurasi::dari_peta(|k| {
        let dasar = [
            ("DATABASE_URL", "postgres://x:y@127.0.0.1/z"),
            ("FRONTEND_ORIGIN", "http://localhost:5173"),
            ("APP_ENV", "development"),
            ("RATE_LIMIT_PER_MENIT", "10000"),
            ("AUTH_RATE_LIMIT_PER_MENIT", "10000"),
        ];
        env.iter()
            .chain(dasar.iter())
            .find(|(n, _)| *n == k)
            .map(|(_, v)| (*v).to_string())
    });
    konfig
        .map(|c| c.presensi_masa_simpan_hari)
        .map_err(|e| e.to_string())
}

#[test]
fn masa_simpan_dari_lingkungan_bawaan_365_dan_dibatasi_30_sampai_3650() {
    assert_eq!(masa_simpan(&[]), Ok(365));
    assert_eq!(masa_simpan(&[("PRESENSI_MASA_SIMPAN_HARI", "30")]), Ok(30));
    assert_eq!(
        masa_simpan(&[("PRESENSI_MASA_SIMPAN_HARI", "3650")]),
        Ok(3650)
    );
    for salah in ["29", "3651", "abc", "-5"] {
        let e = masa_simpan(&[("PRESENSI_MASA_SIMPAN_HARI", salah)]).unwrap_err();
        assert!(e.contains("PRESENSI_MASA_SIMPAN_HARI"), "{salah}: {e}");
    }
}

/// Presensi langsung di basis data pada `tanggal` dengan jam WIB tertentu; `konfirmasi` menentukan keabsahan.
async fn presensi_jam(d: &Dunia, tanggal: &str, jenis: &str, jam: &str, konfirmasi: &str) {
    let hasil = if konfirmasi == "tidak_perlu" {
        "sesuai_titik"
    } else {
        "di_luar_titik"
    };
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, waktu, kunci_foto, latitude, longitude, akurasi_m,
                               hasil, konfirmasi, dikonfirmasi_oleh, dikonfirmasi_pada)
         SELECT $1, id, $2::date, $3::jenis_presensi, ($2::date + $4::time) AT TIME ZONE 'Asia/Jakarta', 'presensi/x',
                -6.1, 106.8, 5, $5::hasil_presensi, $6::konfirmasi_presensi,
                CASE WHEN $6 = 'dikonfirmasi' THEN (SELECT id FROM pengguna WHERE email = 'mentor@uji.test') END,
                CASE WHEN $6 = 'dikonfirmasi' THEN now() END
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .bind(tanggal)
    .bind(jenis)
    .bind(jam)
    .bind(hasil)
    .bind(konfirmasi)
    .execute(&d.pool)
    .await
    .unwrap();
}

fn tambah_hari(tanggal: &str, n: i64) -> String {
    use chrono::{Duration, NaiveDate};
    (NaiveDate::parse_from_str(tanggal, "%Y-%m-%d").unwrap() + Duration::days(n)).to_string()
}

#[sqlx::test]
async fn jam_logbook_dihitung_dari_presensi_tervalidasi_saja(pool: PgPool) {
    let d = dunia(pool).await;
    let senin = minggu(&d.pool, 0).await;
    // Belum ada presensi: jam belum tersedia.
    let r = lihat(&d, &d.mhs, &senin).await.json();
    assert!(r["jam"].is_null());
    assert_eq!(r["jam_tersedia"], false);

    // Senin: masuk 08.00, pulang 16.30, keduanya sesuai titik = 8,5 jam.
    presensi_jam(&d, &senin, "masuk", "08:00", "tidak_perlu").await;
    presensi_jam(&d, &senin, "pulang", "16:30", "tidak_perlu").await;
    // Selasa: pulang masih menunggu Mentor, jadi tidak dihitung.
    let selasa = tambah_hari(&senin, 1);
    presensi_jam(&d, &selasa, "masuk", "08:00", "tidak_perlu").await;
    presensi_jam(&d, &selasa, "pulang", "17:00", "menunggu").await;
    // Rabu: hanya masuk, tidak dihitung.
    let rabu = tambah_hari(&senin, 2);
    presensi_jam(&d, &rabu, "masuk", "08:00", "tidak_perlu").await;
    // Kamis: dua-duanya di luar titik tetapi dikonfirmasi Mentor = 3 jam.
    let kamis = tambah_hari(&senin, 3);
    presensi_jam(&d, &kamis, "masuk", "09:00", "dikonfirmasi").await;
    presensi_jam(&d, &kamis, "pulang", "12:00", "dikonfirmasi").await;
    // Jumat: masuk ditolak Mentor, tidak dihitung walau ada pulang.
    let jumat = tambah_hari(&senin, 4);
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, waktu, kunci_foto, latitude, longitude, akurasi_m,
                               hasil, konfirmasi, dikonfirmasi_oleh, dikonfirmasi_pada, alasan)
         SELECT $1, id, $2::date, 'masuk', ($2::date + time '08:00') AT TIME ZONE 'Asia/Jakarta', 'presensi/x', -6.1, 106.8, 5,
                'di_luar_titik', 'ditolak', (SELECT id FROM pengguna WHERE email = 'mentor@uji.test'), now(), 'Bukan di lokasi kerja'
         FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .bind(&jumat)
    .execute(&d.pool)
    .await
    .unwrap();
    presensi_jam(&d, &jumat, "pulang", "17:00", "tidak_perlu").await;

    // Total 8,5 + 3 = 11,5 jam; semua pembaca yang berhak melihat angka yang sama.
    for (nama, sesi) in [
        ("mahasiswa", &d.mhs),
        ("mentor", &d.mentor),
        ("dosen", &d.dosen),
    ] {
        let r = lihat(&d, sesi, &senin).await;
        assert_eq!(r.status, 200, "{nama}");
        assert_eq!(r.json()["jam"], 11.5, "{nama}: {:?}", r.json());
        assert_eq!(r.json()["jam_tersedia"], true);
    }
    // Minggu lain tanpa presensi tetap belum tersedia, dan konfirmasi Mentor yang menyusul menambah jam.
    let lalu = lihat(&d, &d.mhs, &tambah_hari(&senin, -7)).await.json();
    assert!(lalu["jam"].is_null() && lalu["jam_tersedia"] == false);
    sqlx::query(
        "UPDATE presensi SET konfirmasi = 'dikonfirmasi', dikonfirmasi_oleh = (SELECT id FROM pengguna WHERE email = 'mentor@uji.test'),
                dikonfirmasi_pada = now() WHERE tanggal = $1::date AND jenis = 'pulang'",
    )
    .bind(&selasa)
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(lihat(&d, &d.mhs, &senin).await.json()["jam"], 20.5);
}

/// Pembimbing diganti lewat aksi Staf Biro (bukan SQL): logbook yang sudah dikonfirmasi Mentor dan laporan yang sudah
/// diperiksa Mentor pindah ke antrean dosen baru, dosen lama kehilangan akses, dan umur tugas tidak direset.
#[sqlx::test]
async fn antrean_logbook_dan_laporan_ikut_pindah_saat_pembimbing_diganti(pool: PgPool) {
    let d = dunia(pool).await;
    let (logbook, m) = diajukan(&d).await;
    assert_eq!(
        aksi(&d, &d.mentor, &logbook, "konfirmasi").await.status,
        200
    );
    let laporan = laporan_diunggah(&d).await;
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &laporan, "periksa", None)
            .await
            .status,
        200
    );
    sqlx::query(
        "UPDATE logbook SET status_sejak = now() - interval '9 days' WHERE id = $1::text::uuid",
    )
    .bind(&logbook)
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 2);

    let (baru_pengguna, dosen_baru) = pengguna_dengan_sesi(
        &d.pool,
        "dosen.baru@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(d.prodi), None)],
    )
    .await;
    let baru: Uuid = sqlx::query_scalar(
        "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('D9', 'Dosen Baru', $1, $2) RETURNING id",
    )
    .bind(d.prodi)
    .bind(baru_pengguna)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(antrean(&d, &dosen_baru).await.json()["total"], 0);

    let r = panggil(
        &d.pool,
        "POST",
        "/api/pembimbing",
        &d.staf,
        Some(json!({ "aksi": "ganti_pembimbing", "berkas_ids": [d.berkas], "dosen_id": baru, "alasan": "Dosen lama cuti" })),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());

    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
    let a = antrean(&d, &dosen_baru).await.json();
    assert_eq!(a["total"], 2);
    // Terlama lebih dulu; umurnya dihitung sejak masuk status, bukan sejak dosen diganti.
    assert_eq!(a["tugas"][0]["id"], logbook.as_str());
    assert_eq!(a["tugas"][0]["umur_hari"], 9);
    let pesan: String = sqlx::query_scalar(
        "SELECT pesan FROM antrean_notifikasi WHERE jenis = 'pembimbing_ditunjuk' AND penerima_pengguna_id = $1",
    )
    .bind(baru_pengguna)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(pesan.contains("2 logbook atau laporan menunggu"), "{pesan}");

    // Dosen lama tidak berwenang lagi; dosen baru menyelesaikan keduanya.
    assert_eq!(aksi(&d, &d.dosen, &logbook, "validasi").await.status, 403);
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &laporan, "terima", None)
            .await
            .status,
        403
    );
    assert_eq!(lihat(&d, &d.dosen, &m).await.status, 403);
    assert_eq!(
        aksi(&d, &dosen_baru, &logbook, "validasi").await.status,
        200
    );
    assert_eq!(
        aksi_laporan(&d, &dosen_baru, &laporan, "terima", None)
            .await
            .status,
        200
    );
    assert_eq!(antrean(&d, &dosen_baru).await.json()["total"], 0);
}

/// Mentor diganti lewat aksi PIC (bukan SQL): logbook, laporan, absen di luar titik, dan izin yang menunggu pindah ke
/// Mentor baru; Mentor lama kehilangan akses; umur tugas tidak direset.
#[sqlx::test]
async fn semua_antrean_mentor_ikut_pindah_saat_pic_mengganti_mentor(pool: PgPool) {
    let d = dunia(pool).await;
    let (logbook, m) = diajukan(&d).await;
    laporan_diunggah(&d).await;
    let absen = sisip_presensi(&d, 1, "masuk", "di_luar_titik")
        .await
        .unwrap();
    let pen = penempatan_aktif(&d).await;
    sqlx::query(
        "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, kunci_bukti, diajukan_oleh)
         SELECT $1, $2, 'sakit', current_date, 'Demam', 'izin/acak', id FROM pengguna WHERE email = 'mhs@uji.test'",
    )
    .bind(d.berkas)
    .bind(pen)
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE logbook SET status_sejak = now() - interval '9 days' WHERE id = $1::text::uuid",
    )
    .bind(&logbook)
    .execute(&d.pool)
    .await
    .unwrap();
    let jenis = |v: &Value| {
        let mut j: Vec<String> = v["tugas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["jenis"].as_str().unwrap().to_string())
            .collect();
        j.sort();
        j
    };
    let semua = ["izin", "laporan", "logbook", "presensi"];
    assert_eq!(jenis(&antrean(&d, &d.mentor).await.json()), semua);

    let mitra_a = mitra_penempatan(&d).await;
    let (baru, mentor_baru) = pengguna_dengan_sesi(
        &d.pool,
        "mentor.baru@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra_a))],
    )
    .await;
    assert_eq!(antrean(&d, &mentor_baru).await.json()["total"], 0);
    let r = panggil(
        &d.pool,
        "POST",
        "/api/penempatan/mentor",
        &d.pic,
        Some(json!({ "aksi": "ganti_mentor", "penempatan_ids": [pen], "mentor_id": baru, "alasan": "Rotasi tim" })),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());

    assert_eq!(antrean(&d, &d.mentor).await.json()["total"], 0);
    let a = antrean(&d, &mentor_baru).await.json();
    assert_eq!(jenis(&a), semua);
    let tugas_logbook = a["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["jenis"] == "logbook")
        .unwrap();
    assert_eq!(tugas_logbook["umur_hari"], 9);
    let pesan: String = sqlx::query_scalar(
        "SELECT pesan FROM antrean_notifikasi WHERE jenis = 'mentor_ditunjuk' AND penerima_pengguna_id = $1",
    )
    .bind(baru)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(pesan.contains("4 tugas menunggu"), "{pesan}");

    // Mentor lama tidak berwenang atas apa pun; Mentor baru bisa bertindak.
    assert_eq!(
        aksi(&d, &d.mentor, &logbook, "konfirmasi").await.status,
        403
    );
    assert_eq!(lihat(&d, &d.mentor, &m).await.status, 403);
    let putus = |sesi: &Sesi| {
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        let pool = d.pool.clone();
        async move {
            panggil(
                &pool,
                "POST",
                &format!("/api/presensi/{absen}/aksi"),
                &sesi,
                Some(json!({ "aksi": "konfirmasi" })),
            )
            .await
        }
    };
    assert_eq!(putus(&d.mentor).await.status, 403);
    let r = putus(&mentor_baru).await;
    assert_eq!(r.status, 200, "{}", r.json());
    assert_eq!(
        aksi(&d, &mentor_baru, &logbook, "konfirmasi").await.status,
        200
    );
}

/// Prompt R4: dosen dengan peran di dua prodi, lalu peran di prodi mahasiswa dicabut. Peran di prodi lain tidak
/// memberinya akses lagi ke berkas itu, walau ia masih tercatat sebagai pembimbingnya.
#[sqlx::test]
async fn dosen_yang_perannya_di_prodi_mahasiswa_dicabut_kehilangan_akses_walau_masih_dosen_di_prodi_lain(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let (logbook, m) = diajukan(&d).await;
    assert_eq!(
        aksi(&d, &d.mentor, &logbook, "konfirmasi").await.status,
        200
    );
    let laporan = laporan_diunggah(&d).await;
    assert_eq!(
        aksi_laporan(&d, &d.mentor, &laporan, "periksa", None)
            .await
            .status,
        200
    );
    // Peran kedua di prodi lain.
    let dosen: Uuid = sqlx::query_scalar(
        "SELECT dn.pengguna_id FROM berkas_immersion b JOIN dosen dn ON dn.id = b.dosen_pembimbing_id WHERE b.id = $1",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id)
         SELECT $1, 'dosen_pembimbing', id FROM prodi WHERE id <> $2 LIMIT 1",
    )
    .bind(dosen)
    .bind(d.prodi)
    .execute(&d.pool)
    .await
    .unwrap();
    let berkas = format!("/api/berkas/{}", d.berkas);
    let lihat_berkas = || panggil(&d.pool, "GET", &berkas, &d.dosen, None);
    let jumlah = |path: &'static str, kunci: &'static str| {
        let d = &d;
        async move {
            let v = panggil(&d.pool, "GET", path, &d.dosen, None).await.json();
            match kunci {
                "" => v.as_array().map_or(0, Vec::len),
                k => v[k].as_array().map_or(0, Vec::len),
            }
        }
    };
    assert_eq!(lihat_berkas().await.status, 200);
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 2);
    assert_eq!(jumlah("/api/laporan/bimbingan", "mahasiswa").await, 1);
    assert_eq!(jumlah("/api/asesmen/berkas", "").await, 1);
    assert_eq!(jumlah("/api/inbox", "tugas").await, 0);

    // Peran di prodi mahasiswa dicabut lewat aksi Biro IT.
    let peran: Uuid = sqlx::query_scalar(
        "SELECT id FROM peran_pengguna WHERE pengguna_id = $1 AND peran = 'dosen_pembimbing' AND prodi_id = $2",
    )
    .bind(dosen)
    .bind(d.prodi)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/pengguna/peran/{peran}/cabut"),
        &d.biro_it,
        Some(json!({ "alasan": "Pindah prodi" })),
    )
    .await;
    assert_eq!(r.status, 204);

    assert_eq!(lihat_berkas().await.status, 403);
    assert_eq!(lihat(&d, &d.dosen, &m).await.status, 403);
    assert_eq!(aksi(&d, &d.dosen, &logbook, "validasi").await.status, 403);
    assert_eq!(
        aksi_laporan(&d, &d.dosen, &laporan, "terima", None)
            .await
            .status,
        403
    );
    assert_eq!(antrean(&d, &d.dosen).await.json()["total"], 0);
    assert_eq!(jumlah("/api/laporan/bimbingan", "mahasiswa").await, 0);
    assert_eq!(jumlah("/api/asesmen/berkas", "").await, 0);
    assert_eq!(status_db(&d, &logbook).await, "dikonfirmasi_mentor");
}

// ---------------------------------------------------------------- kode di layar tempat magang dan pemeriksaan acak

fn query_absen(jenis: &str, kode: &str) -> String {
    format!("jenis={jenis}&latitude={LAT}&longitude={LON}&akurasi_m=10{kode}")
}

#[sqlx::test(migrations = "./migrations")]
async fn absen_tanpa_kode_menunggu_mentor_dan_kode_salah_atau_lewat_ditolak(pool: PgPool) {
    let d = dunia_absen(pool).await;
    assert_eq!(
        kalender(&d, &d.mhs, "").await.json()["hari_ini"]["perlu_kode"],
        true
    );
    // Salah dan kedaluwarsa ditolak tanpa tercatat, sehingga mahasiswa bisa mencoba lagi dengan kode baru.
    let lama = kode_layar(&d.pool, "now() - interval '5 minutes'").await;
    for kode in ["AAAAAA", lama.as_str()] {
        let q = query_absen("masuk", &format!("&kode={kode}"));
        let r = absen_mentah(&d, &d.mhs, &q, &[], JPEG).await;
        assert_eq!(r.status, 422, "{kode}");
        assert!(r.json()["pesan"]
            .as_str()
            .unwrap()
            .contains("kode yang baru"));
    }
    assert_eq!(jumlah_presensi(&d).await, 0);

    // Lokasi "benar" saja (bisa dari aplikasi lokasi palsu) tidak lagi lolos otomatis.
    let r = absen_mentah(&d, &d.mhs, &query_absen("masuk", ""), &[], JPEG).await;
    assert_eq!(r.status, 201);
    let j = r.json();
    assert_eq!(
        (&j["hasil"], &j["konfirmasi"], &j["sebab"]),
        (
            &json!("sesuai_titik"),
            &json!("menunggu"),
            &json!("tanpa_kode")
        )
    );
    let antrean = panggil(&d.pool, "GET", "/api/pelaksanaan/antrean", &d.mentor, None)
        .await
        .json();
    assert_eq!(antrean["tugas"][0]["judul"], "Absen masuk tanpa kode");
    let url = format!("/api/presensi/{}/aksi", j["id"].as_str().unwrap());
    let r = panggil(
        &d.pool,
        "POST",
        &url,
        &d.mentor,
        Some(json!({ "aksi": "konfirmasi" })),
    )
    .await;
    assert_eq!(r.status, 200);
    let k = kalender(&d, &d.mhs, "").await.json();
    assert_eq!(k["presensi"][0]["konfirmasi"], "dikonfirmasi");

    // Dengan kode dari layar (huruf kecil dan tanda hubung boleh): lolos otomatis.
    let kode = kode_layar(&d.pool, "now()").await.to_lowercase();
    let q = query_absen("pulang", &format!("&kode={}-{}", &kode[..3], &kode[3..]));
    let r = absen_mentah(&d, &d.mhs, &q, &[], JPEG).await;
    assert_eq!(r.json()["konfirmasi"], "tidak_perlu", "{:?}", r.json());

    // Tanda kode tidak dapat diubah setelah terkirim.
    assert!(
        sqlx::query("UPDATE presensi SET kode_sah = true WHERE jenis = 'masuk'")
            .execute(&d.pool)
            .await
            .is_err()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn pemeriksaan_acak_mengirim_absen_sah_ke_mentor_dengan_sebabnya(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let kode = kode_layar(&d.pool, "now()").await;
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/presensi/berkas/{}/absen?{}",
            d.berkas,
            query_absen("masuk", &format!("&kode={kode}"))
        ))
        .header(
            "cookie",
            format!("sesi={}; csrf={}", d.mhs.token, d.mhs.csrf),
        )
        .header("x-csrf-token", d.mhs.csrf.as_str())
        .body(Body::from(JPEG.to_vec()))
        .unwrap();
    let s = status(&d.pool, &[("PRESENSI_CEK_ACAK_PERSEN", "100")]);
    let r = kirim(&bangun_router(s.dengan_penyimpanan(d.toko.clone())), req).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let j = r.json();
    assert_eq!(
        (&j["hasil"], &j["konfirmasi"], &j["sebab"]),
        (
            &json!("sesuai_titik"),
            &json!("menunggu"),
            &json!("cek_acak")
        )
    );
    let antrean = panggil(&d.pool, "GET", "/api/pelaksanaan/antrean", &d.mentor, None)
        .await
        .json();
    assert_eq!(antrean["tugas"][0]["judul"], "Absen masuk: cek foto acak");
}

#[sqlx::test(migrations = "./migrations")]
async fn kode_absen_hanya_ditampilkan_mentor_dan_pic_mitra(pool: PgPool) {
    let d = dunia_absen(pool).await;
    for s in [&d.mentor, &d.pic] {
        let r = panggil(&d.pool, "GET", "/api/presensi/kode", s, None).await;
        assert_eq!(r.status, 200);
        let j = r.json();
        assert_eq!(j["kode"].as_str().unwrap().len(), 6);
        assert!((1..=30).contains(&j["sisa_detik"].as_i64().unwrap()));
    }
    for s in [&d.mhs, &d.dosen, &d.staf] {
        let r = panggil(&d.pool, "GET", "/api/presensi/kode", s, None).await;
        assert_eq!(r.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn staf_biro_membebaskan_kode_dengan_alasan_dan_audit(pool: PgPool) {
    let d = dunia_absen(pool).await;
    let lowongan: Uuid =
        sqlx::query_scalar("SELECT lowongan_id FROM penempatan WHERE status = 'aktif' LIMIT 1")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let url = format!("/api/lowongan/{lowongan}/kode-absen");
    let isi = |wajib: bool, alasan: &str| Some(json!({ "wajib": wajib, "alasan": alasan }));
    for s in [&d.mentor, &d.mhs, &d.dosen] {
        let r = panggil(&d.pool, "PUT", &url, s, isi(false, "Tidak ada layar")).await;
        assert_eq!(r.status, 403);
    }
    let atur = |b| panggil(&d.pool, "PUT", &url, &d.staf, b);
    assert_eq!(atur(isi(false, "  ")).await.status, 422);
    assert_eq!(atur(isi(true, "Sama")).await.status, 409);
    let r = atur(isi(false, "Lokasi berpindah antar desa")).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["wajib_kode_absen"], false);
    let alasan: Option<String> =
        sqlx::query_scalar("SELECT alasan FROM jejak_audit WHERE aksi = 'atur_kode_absen'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(alasan.as_deref(), Some("Lokasi berpindah antar desa"));

    let k = kalender(&d, &d.mhs, "").await.json();
    assert_eq!(k["hari_ini"]["perlu_kode"], false);
    let r = absen_mentah(&d, &d.mhs, &query_absen("masuk", ""), &[], JPEG).await;
    assert_eq!(r.json()["konfirmasi"], "tidak_perlu");
}
