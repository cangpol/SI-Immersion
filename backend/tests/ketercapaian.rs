//! Tes M9 irisan B: ketercapaian CPL, ambang per periode, dan rekap survei dengan pagar anonimitas. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    prodi: [Uuid; 2],
    program: Uuid,
    staf: Sesi,
    lpm: Sesi,
    kaprodi1: Sesi,
    kaprodi2: Sesi,
    dekan2: Sesi,
    wr: Sesi,
    mhs: Sesi,
    pic: Sesi,
    keuangan: Sesi,
    pengguna_nilai: Uuid,
}

type ButirUji<'a> = (&'a str, Option<i16>, Option<&'a str>, Option<&'a str>);

async fn tambah_mahasiswa(d: &Dunia, nim: &str, prodi: Uuid) -> Uuid {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif)
         VALUES ($1, $1, $2, 5, 3.5, 90, true)",
    )
    .bind(nim)
    .bind(prodi)
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT id, $2, $3 FROM mahasiswa_siakad WHERE nim = $1 RETURNING id",
    )
    .bind(nim)
    .bind(d.periode)
    .bind(d.program)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn rekognisi(d: &Dunia, berkas: Uuid, kode: &str, nilai: f64) {
    sqlx::query(
        "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu, diposting_oleh, referensi_siakad)
         VALUES ($1, $2, $2, 4, $3::float8::numeric, 'A', 4, $4, 'ref')",
    )
    .bind(berkas)
    .bind(kode)
    .bind(nilai)
    .bind(d.pengguna_nilai)
    .execute(&d.pool)
    .await
    .unwrap();
}

async fn pemetaan(d: &Dunia, prodi: Uuid, kode: &str, versi: i32, disahkan: bool, cpl: &[Uuid]) {
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO pemetaan_sks (prodi_id, skema_id, kode_mk, nama_mk, sks, versi, disahkan_pada)
         VALUES ($1, $2, $3, $3, 4, $4, CASE WHEN $5 THEN now() END) RETURNING id",
    )
    .bind(prodi)
    .bind(skema)
    .bind(kode)
    .bind(versi)
    .bind(disahkan)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    for c in cpl {
        sqlx::query("INSERT INTO pemetaan_sks_cpl (pemetaan_sks_id, cpl_id) VALUES ($1, $2)")
            .bind(id)
            .bind(c)
            .execute(&d.pool)
            .await
            .unwrap();
    }
}

async fn cpl(d: &Dunia, prodi: Uuid, kode: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ($1, $2, 'Deskripsi') RETURNING id",
    )
    .bind(prodi)
    .bind(kode)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

/// P1: CPL1 (MK1, MK2), CPL2 (MK2), CPL3 (tanpa mata kuliah). P2: CPL4 (MK1).
/// Nilai: A di P1 = 80, B di P1 = 50, C di P2 = 90.
async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for (kode, fak) in [("P1", "Fak 1"), ("P2", "Fak 2")] {
        prodi.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, $2) RETURNING id",
            )
            .bind(kode)
            .bind(fak)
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
    let sesi = |email: &'static str, peran: &'static str, prodi: Option<Uuid>| {
        let pool = pool.clone();
        async move { pengguna_dengan_sesi(&pool, email, "kampus", &[(peran, prodi, None)]).await }
    };
    let (pengguna_nilai, _) = sesi("baa@uji.test", "baa", None).await;
    let (_, staf) = sesi("staf@uji.test", "staf_biro_immersion", None).await;
    let (_, lpm) = sesi("lpm@uji.test", "lpm", None).await;
    let (_, kaprodi1) = sesi("kp1@uji.test", "kaprodi", Some(prodi[0])).await;
    let (_, kaprodi2) = sesi("kp2@uji.test", "kaprodi", Some(prodi[1])).await;
    let (_, wr) = sesi("wr@uji.test", "wr_akademik", None).await;
    let (_, mhs) = sesi("mhs@uji.test", "mahasiswa", None).await;
    let (_, keuangan) = sesi("keu@uji.test", "biro_keuangan", None).await;
    let dekan_id = pengguna_dengan_sesi(&pool, "dekan@uji.test", "kampus", &[]).await;
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, fakultas) VALUES ($1, 'dekan', 'Fak 2')",
    )
    .bind(dekan_id.0)
    .execute(&pool)
    .await
    .unwrap();
    let mitra: Uuid = sqlx::query_scalar("INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id")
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
    let d = Dunia {
        pool,
        periode,
        prodi: [prodi[0], prodi[1]],
        program,
        staf,
        lpm,
        kaprodi1,
        kaprodi2,
        dekan2: dekan_id.1,
        wr,
        mhs,
        pic,
        keuangan,
        pengguna_nilai,
    };
    let c1 = cpl(&d, d.prodi[0], "CPL1").await;
    let c2 = cpl(&d, d.prodi[0], "CPL2").await;
    let _c3 = cpl(&d, d.prodi[0], "CPL3").await;
    let c4 = cpl(&d, d.prodi[1], "CPL4").await;
    pemetaan(&d, d.prodi[0], "MK1", 1, true, &[c1]).await;
    pemetaan(&d, d.prodi[0], "MK2", 1, true, &[c1, c2]).await;
    pemetaan(&d, d.prodi[1], "MK1", 1, true, &[c4]).await;
    // Versi baru yang belum disahkan harus diabaikan.
    pemetaan(&d, d.prodi[0], "MK1", 2, false, &[c2]).await;
    for (nim, prodi, nilai) in [
        ("A", d.prodi[0], 80.0),
        ("B", d.prodi[0], 50.0),
        ("C", d.prodi[1], 90.0),
    ] {
        let b = tambah_mahasiswa(&d, nim, prodi).await;
        rekognisi(&d, b, "MK1", nilai).await;
        if prodi == d.prodi[0] {
            rekognisi(&d, b, "MK2", nilai).await;
        }
    }
    d
}

async fn ambil(d: &Dunia, s: &Sesi, tambahan: &str) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/outcome/cpl?periode_id={}{tambahan}", d.periode),
        s,
        None,
    )
    .await
}

fn baris<'a>(j: &'a Value, kode: &str) -> &'a Value {
    j["baris"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kode"] == kode)
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn ketercapaian_dihitung_dari_rekognisi_dan_pemetaan_yang_disahkan(pool: PgPool) {
    let d = dunia(pool).await;
    let r = ambil(&d, &d.staf, "").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["ambang"], 55.0);
    assert_eq!(j["baris"].as_array().unwrap().len(), 4);
    // CPL1: A=80 tercapai, B=50 tidak. Pemetaan versi 2 yang belum disahkan tidak mengubah apa pun.
    let c1 = baris(&j, "CPL1");
    assert_eq!(
        (c1["peserta"].as_i64(), c1["tercapai"].as_i64()),
        (Some(2), Some(1))
    );
    assert_eq!(c1["persen"], 50.0);
    assert_eq!(c1["rata_nilai"], 65.0);
    let c2 = baris(&j, "CPL2");
    assert_eq!(
        (c2["peserta"].as_i64(), c2["tercapai"].as_i64()),
        (Some(2), Some(1))
    );
    // CPL tanpa data: kosong, bukan 0%.
    let c3 = baris(&j, "CPL3");
    assert_eq!(c3["peserta"], 0);
    assert!(c3["persen"].is_null());
    assert!(c3["rata_nilai"].is_null());
    assert_eq!(baris(&j, "CPL4")["persen"], 100.0);
}

#[sqlx::test(migrations = "./migrations")]
async fn ambang_per_periode_mengubah_hasil_dan_hanya_biro_yang_mengubahnya(pool: PgPool) {
    let d = dunia(pool).await;
    async fn ubah(d: &Dunia, s: &Sesi, ambang: f64) -> Respons {
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/periode/{}", d.periode),
            s,
            Some(json!({ "nama": "P", "tanggal_buka": "2026-01-01", "tanggal_tutup": "2026-12-31", "ambang_cpl": ambang })),
        )
        .await
    }
    assert_eq!(ubah(&d, &d.kaprodi1, 85.0).await.status, 403);
    assert_eq!(ubah(&d, &d.staf, 150.0).await.status, 422);
    let r = ubah(&d, &d.staf, 85.0).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["ambang_cpl"], 85.0);
    let j = ambil(&d, &d.staf, "").await.json();
    assert_eq!(j["ambang"], 85.0);
    // Tidak ada yang mencapai 85 di P1: 0%, bukan kosong.
    assert_eq!(baris(&j, "CPL1")["tercapai"], 0);
    assert_eq!(baris(&j, "CPL1")["persen"], 0.0);
    assert_eq!(baris(&j, "CPL4")["persen"], 100.0);
    // Perubahan tercatat di audit dengan nilai lama dan baru.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'ubah_periode' AND nilai_baru->>'ambang_cpl' = '85.0'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn cakupan_kaprodi_dekan_dan_peran_lain(pool: PgPool) {
    let d = dunia(pool).await;
    // Kaprodi hanya prodinya.
    let j = ambil(&d, &d.kaprodi1, "").await.json();
    assert!(j["baris"]
        .as_array()
        .unwrap()
        .iter()
        .all(|b| b["prodi"] == "P1"));
    assert_eq!(j["baris"].as_array().unwrap().len(), 3);
    let j = ambil(&d, &d.kaprodi2, "").await.json();
    assert!(j["baris"]
        .as_array()
        .unwrap()
        .iter()
        .all(|b| b["prodi"] == "P2"));
    // Meminta prodi lain tidak membuka datanya: hasil kosong, bukan 403 yang membocorkan keberadaan.
    let j = ambil(&d, &d.kaprodi1, &format!("&prodi_id={}", d.prodi[1]))
        .await
        .json();
    assert_eq!(j["baris"].as_array().unwrap().len(), 0);
    // Dekan hanya fakultasnya.
    let j = ambil(&d, &d.dekan2, "").await.json();
    assert_eq!(j["baris"].as_array().unwrap().len(), 1);
    assert_eq!(j["baris"][0]["prodi"], "P2");
    // Peran tingkat universitas melihat semuanya, dan dapat menyaring.
    for s in [&d.lpm, &d.wr] {
        assert_eq!(
            ambil(&d, s, "").await.json()["baris"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
    }
    let j = ambil(&d, &d.staf, &format!("&prodi_id={}", d.prodi[1]))
        .await
        .json();
    assert_eq!(j["baris"].as_array().unwrap().len(), 1);
    // Peran tanpa urusan dengan CPL ditolak.
    for s in [&d.mhs, &d.pic, &d.keuangan] {
        assert_eq!(ambil(&d, s, "").await.status, 403);
    }
    // Pemilih periode: pembaca laporan dan dashboard boleh membaca daftar periode; peran lain tetap tidak.
    for (sesi, status) in [
        (&d.lpm, 200),
        (&d.dekan2, 200),
        (&d.kaprodi1, 200),
        // Dashboard Mitra dan Keuangan juga memilih periode.
        (&d.pic, 200),
        (&d.keuangan, 200),
        (&d.mhs, 403),
    ] {
        assert_eq!(
            panggil(&d.pool, "GET", "/api/periode", sesi, None)
                .await
                .status,
            status
        );
    }
    // Periode tidak ada.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/outcome/cpl?periode_id={}", Uuid::new_v4()),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

// ---------------------------------------------------------------------------------------------------------------
// Rekap survei

async fn instrumen(d: &Dunia, jenis: &str, pertanyaan: Vec<Value>) -> (String, Vec<String>) {
    let r = panggil(
        &d.pool,
        "POST",
        "/api/outcome/survei/instrumen",
        &d.staf,
        Some(json!({ "periode_id": d.periode, "jenis": jenis, "judul": "Survei uji" })),
    )
    .await;
    let id = r.json()["id"].as_str().unwrap().to_string();
    let mut ids = Vec::new();
    for q in pertanyaan {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/outcome/survei/instrumen/{id}/pertanyaan"),
            &d.staf,
            Some(q),
        )
        .await;
        assert_eq!(r.status, 201, "{:?}", r.json());
        ids.push(r.json()["id"].as_str().unwrap().to_string());
    }
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/survei/instrumen/{id}/aksi"),
        &d.staf,
        Some(json!({ "aksi": "buka" })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    (id, ids)
}

/// Satu responden: berkas baru, jawaban lengkap. `butir` = (pertanyaan, skala, pilihan, teks).
async fn responden(d: &Dunia, instrumen: &str, nomor: usize, butir: &[ButirUji<'_>]) {
    let berkas = tambah_mahasiswa(d, &format!("R{nomor}"), d.prodi[0]).await;
    let jawaban: Uuid = sqlx::query_scalar(
        "INSERT INTO jawaban_survei (instrumen_id, berkas_id, responden_id, peran)
         VALUES ($1::text::uuid, $2, $3, 'mahasiswa') RETURNING id",
    )
    .bind(instrumen)
    .bind(berkas)
    .bind(d.pengguna_nilai)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    for (q, skala, pilihan, teks) in butir {
        sqlx::query("INSERT INTO jawaban_butir (jawaban_id, pertanyaan_id, skala, pilihan, teks) VALUES ($1, $2::text::uuid, $3, $4, $5)")
            .bind(jawaban)
            .bind(q)
            .bind(skala)
            .bind(pilihan)
            .bind(teks)
            .execute(&d.pool)
            .await
            .unwrap();
    }
}

async fn rekap(d: &Dunia, s: &Sesi, id: &str) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/outcome/survei/rekap?instrumen_id={id}"),
        s,
        None,
    )
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn rekap_disembunyikan_di_bawah_lima_responden_lalu_dibuka(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, q) = instrumen(
        &d,
        "mahasiswa",
        vec![
            json!({ "teks": "Puas?", "tipe": "skala" }),
            json!({ "teks": "Saran", "tipe": "teks", "wajib": false }),
            json!({ "teks": "Mentor?", "tipe": "skala", "wajib": false }),
        ],
    )
    .await;
    for n in 1..=4 {
        responden(
            &d,
            &id,
            n,
            &[
                (&q[0], Some(n as i16), None, None),
                (&q[1], None, None, Some("rahasia-saran")),
            ],
        )
        .await;
    }
    // Empat responden: hanya jumlahnya, tanpa angka apa pun.
    let r = rekap(&d, &d.staf, &id).await;
    assert_eq!(r.status, 200);
    let j = r.json();
    assert_eq!(
        (j["responden"].as_i64(), j["cukup"].as_bool()),
        (Some(4), Some(false))
    );
    assert_eq!(j["minimal"], 5);
    assert_eq!(j["pertanyaan"].as_array().unwrap().len(), 0);

    responden(
        &d,
        &id,
        5,
        &[
            (&q[0], Some(5), None, None),
            (&q[1], None, None, Some("rahasia-saran")),
            (&q[2], Some(2), None, None),
        ],
    )
    .await;
    let r = rekap(&d, &d.lpm, &id).await;
    let teks = String::from_utf8_lossy(&r.body).to_string();
    // Teks bebas tidak pernah keluar.
    assert!(!teks.contains("rahasia-saran"), "{teks}");
    let j = r.json();
    assert_eq!(j["cukup"], true);
    let p = j["pertanyaan"].as_array().unwrap();
    assert_eq!(p[0]["jumlah"], 5);
    assert_eq!(p[0]["rata"], 3.0);
    assert_eq!(
        p[0]["sebaran"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["jumlah"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [1, 1, 1, 1, 1]
    );
    // Teks bebas: hanya jumlah, tanpa sebaran.
    assert_eq!(p[1]["jumlah"], 5);
    assert_eq!(p[1]["sebaran"].as_array().unwrap().len(), 0);
    // Pertanyaan yang hanya dijawab satu orang tetap disembunyikan walau instrumennya cukup.
    assert_eq!(p[2]["jumlah"], 1);
    assert_eq!(p[2]["cukup"], false);
    assert!(p[2]["rata"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn tracer_menghitung_persen_bekerja_atau_lanjut_studi(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, q) = instrumen(
        &d,
        "tracer",
        vec![json!({ "teks": "Status?", "tipe": "pilihan", "opsi": ["Bekerja", "Lanjut studi", "Mencari"], "opsi_positif": ["Bekerja", "Lanjut studi"] })],
    )
    .await;
    for (n, p) in ["Bekerja", "Bekerja", "Bekerja", "Lanjut studi", "Mencari"]
        .iter()
        .enumerate()
    {
        responden(&d, &id, n, &[(&q[0], None, Some(p), None)]).await;
    }
    let j = rekap(&d, &d.wr, &id).await.json();
    let p = &j["pertanyaan"][0];
    assert_eq!(p["persen_positif"], 80.0);
    let sebaran: Vec<(String, i64)> = p["sebaran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["label"].as_str().unwrap().to_string(),
                s["jumlah"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sebaran,
        [
            ("Bekerja".to_string(), 3),
            ("Lanjut studi".to_string(), 1),
            ("Mencari".to_string(), 1)
        ]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn rekap_hanya_untuk_peran_berwenang(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, _) = instrumen(
        &d,
        "mahasiswa",
        vec![json!({ "teks": "Puas?", "tipe": "skala" })],
    )
    .await;
    for s in [&d.staf, &d.lpm, &d.wr] {
        assert_eq!(rekap(&d, s, &id).await.status, 200);
    }
    for s in [&d.mhs, &d.pic, &d.kaprodi1, &d.keuangan] {
        assert_eq!(rekap(&d, s, &id).await.status, 403);
    }
    assert_eq!(
        rekap(&d, &d.staf, &Uuid::new_v4().to_string()).await.status,
        404
    );
    // Pimpinan membaca daftar instrumen tanpa hak mengubahnya.
    let daftar = panggil(&d.pool, "GET", "/api/outcome/survei/instrumen", &d.wr, None).await;
    assert_eq!(daftar.status, 200);
    assert_eq!(daftar.json()[0]["boleh_ubah"], false);
    assert_eq!(
        daftar.json()[0]["aksi_tersedia"].as_array().unwrap().len(),
        0
    );
}
