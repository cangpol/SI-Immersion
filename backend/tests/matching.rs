//! Tes M5: preferensi, rekomendasi, shortlist, keputusan PIC, penempatan, dan Learning Agreement. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use std::collections::BTreeSet;

use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    program: Uuid,
    /// Program skema lain pada periode yang sama (lowongan di sini tidak boleh dipilih mahasiswa program utama).
    program_lain: Uuid,
    ani_id: Uuid,
    ani: Sesi,
    budi: Sesi,
    staf: Sesi,
    kepala: Sesi,
    kaprodi_x: Sesi,
    pic_a: Sesi,
    l_data: Uuid,
    l_desain: Uuid,
    l_draf: Uuid,
    l_lain_program: Uuid,
    l_ditutup: Uuid,
}

async fn mitra_aktif(pool: &PgPool, nama: &str) -> Uuid {
    let m: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
    )
    .bind(nama)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, $2, (now() AT TIME ZONE 'Asia/Jakarta')::date - 30,
                 (now() AT TIME ZONE 'Asia/Jakarta')::date + 300, 'berlaku')",
    )
    .bind(m)
    .bind(format!("PKS/{nama}"))
    .execute(pool)
    .await
    .unwrap();
    m
}

async fn lowongan(
    pool: &PgPool,
    mitra: Uuid,
    program: Uuid,
    judul: &str,
    kompetensi: &str,
    status: &str,
) -> Uuid {
    let mentor = mentor_mitra(pool, mitra).await;
    sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status, mentor_id)
         VALUES ($1, $2, $3, 'Deskripsi pekerjaan', $4, 2, 'Jakarta', $5::status_lowongan, $6) RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .bind(judul)
    .bind(kompetensi)
    .bind(status)
    .bind(mentor)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Satu Mentor aktif per mitra uji (dibuat sekali); penetapan penempatan mensyaratkan Mentor pada lowongannya.
async fn mentor_mitra(pool: &PgPool, mitra: Uuid) -> Uuid {
    let email = format!("mentor-{}@uji.test", mitra.simple());
    let ada: Option<Uuid> = sqlx::query_scalar("SELECT id FROM pengguna WHERE email = $1")
        .bind(&email)
        .fetch_optional(pool)
        .await
        .unwrap();
    match ada {
        Some(id) => id,
        None => {
            let id = pengguna_dengan_sesi(
                pool,
                &email,
                "mitra",
                &[("mentor_mitra", None, Some(mitra))],
            )
            .await
            .0;
            // Nama tetap: nama tampil di LA, dan tes LA memeriksa tidak ada angka data akademik di isinya.
            sqlx::query("UPDATE pengguna SET nama = 'Mentor Uji' WHERE id = $1")
                .bind(id)
                .execute(pool)
                .await
                .unwrap();
            id
        }
    }
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'Fak 1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let cpl_id: Uuid = sqlx::query_scalar(
        "INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ($1, 'CPL-1', 'Mampu menerapkan analisis data dan pemrograman') RETURNING id",
    )
    .bind(prodi_x)
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date + 30, current_date + 395) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut program_ids = Vec::new();
    for jenis in ["internship_coop", "research_outreach"] {
        let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = $1::jenis_skema")
            .bind(jenis)
            .fetch_one(&pool)
            .await
            .unwrap();
        let aturan: Uuid = sqlx::query_scalar(
            "INSERT INTO aturan_skema (skema_id, periode_id, templat_la) VALUES ($1, $2, 'LA {{nama_mahasiswa}} di {{mitra}}') RETURNING id",
        )
        .bind(skema)
        .bind(periode)
        .fetch_one(&pool)
        .await
        .unwrap();
        // Pemetaan SKS prodi untuk skema ini sudah disahkan WR Akademik; sumber mata kuliah konversi pada LA.
        let pemetaan: Uuid = sqlx::query_scalar(
            "INSERT INTO pemetaan_sks (prodi_id, skema_id, kode_mk, nama_mk, sks, versi, disahkan_pada)
             VALUES ($1, $2, 'MK-101', 'Praktik Industri', 20, 1, now()) RETURNING id",
        )
        .bind(prodi_x)
        .bind(skema)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO pemetaan_sks_cpl (pemetaan_sks_id, cpl_id) VALUES ($1, $2)")
            .bind(pemetaan)
            .bind(cpl_id)
            .execute(&pool)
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
        program_ids.push(program);
    }
    let (program, program_lain) = (program_ids[0], program_ids[1]);

    let mitra_a = mitra_aktif(&pool, "PT Alfa").await;
    let l_data = lowongan(
        &pool,
        mitra_a,
        program,
        "Analis Data",
        "Python, SQL",
        "dipublikasikan",
    )
    .await;
    let l_desain = lowongan(
        &pool,
        mitra_a,
        program,
        "Desainer Grafis",
        "Figma, ilustrasi",
        "dipublikasikan",
    )
    .await;
    let l_draf = lowongan(&pool, mitra_a, program, "Analis Draf", "Python", "draf").await;
    let l_lain_program = lowongan(
        &pool,
        mitra_a,
        program_lain,
        "Peneliti Data",
        "Python",
        "dipublikasikan",
    )
    .await;
    let l_ditutup = lowongan(&pool, mitra_a, program, "Analis Lama", "Python", "ditutup").await;

    let (ani_id, ani) = pengguna_dengan_sesi(
        &pool,
        "ani@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let (budi_id, budi) = pengguna_dengan_sesi(
        &pool,
        "budi@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    for (id, nim) in [(ani_id, "A1"), (budi_id, "B1")] {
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
    }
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
    let (_, kaprodi_x) = pengguna_dengan_sesi(
        &pool,
        "kx@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_x), None)],
    )
    .await;
    let (_, pic_a) = pengguna_dengan_sesi(
        &pool,
        "pic-a@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_a))],
    )
    .await;
    Dunia {
        pool,
        program,
        program_lain,
        ani_id,
        ani,
        budi,
        staf,
        kepala,
        kaprodi_x,
        pic_a,
        l_data,
        l_desain,
        l_draf,
        l_lain_program,
        l_ditutup,
    }
}

/// Berkas Ani (program utama) yang diletakkan pada `status` dengan menyusuri transisi sah (pemicu basis data ikut teruji).
async fn berkas_ani(d: &Dunia, status: &str) -> Uuid {
    berkas_untuk(d, d.ani_id, status).await
}

async fn berkas_untuk(d: &Dunia, pengguna: Uuid, status: &str) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, p.periode_id, p.id FROM mahasiswa_siakad m, program p
         WHERE m.pengguna_id = $1 AND p.id = $2 RETURNING id",
    )
    .bind(pengguna)
    .bind(d.program)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let jalur = ["diajukan", "terverifikasi", "eligible", "matching"];
    if status != "draf" {
        let akhir = jalur
            .iter()
            .position(|s| *s == status)
            .expect("status uji dikenal");
        for s in &jalur[..=akhir] {
            sqlx::query(&format!(
                "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
            ))
            .bind(id)
            .execute(&d.pool)
            .await
            .unwrap();
        }
    }
    id
}

async fn simpan_pilihan(d: &Dunia, sesi: &Sesi, berkas: Uuid, ids: &[Uuid]) -> common::Respons {
    panggil(
        &d.pool,
        "PUT",
        &format!("/api/berkas/{berkas}/preferensi"),
        sesi,
        Some(json!({ "lowongan_ids": ids })),
    )
    .await
}

fn judul_daftar(j: &Value, kunci: &str) -> Vec<String> {
    j[kunci]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["judul"].as_str().unwrap().to_string())
        .collect()
}

// ============================================================ preferensi

#[sqlx::test]
async fn preferensi_maksimal_tiga_berurutan_dan_diganti_utuh(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "eligible").await;
    let extra = lowongan(
        &d.pool,
        sqlx::query_scalar("SELECT mitra_id FROM lowongan LIMIT 1")
            .fetch_one(&d.pool)
            .await
            .unwrap(),
        d.program,
        "Analis Tambahan",
        "SQL",
        "dipublikasikan",
    )
    .await;
    let extra2 = lowongan(
        &d.pool,
        sqlx::query_scalar("SELECT mitra_id FROM lowongan LIMIT 1")
            .fetch_one(&d.pool)
            .await
            .unwrap(),
        d.program,
        "Analis Tambahan 2",
        "SQL",
        "dipublikasikan",
    )
    .await;

    // Tiga pilihan, urutan sesuai yang dikirim.
    let r = simpan_pilihan(&d, &d.ani, b, &[d.l_desain, d.l_data, extra]).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(
        judul_daftar(&j, "dipilih"),
        ["Desainer Grafis", "Analis Data", "Analis Tambahan"]
    );
    assert_eq!(j["dipilih"][0]["urutan"], 1);
    assert_eq!(j["boleh_ubah"], true);
    assert_eq!(j["maks"], 3);
    // Yang tersedia: hanya Dipublikasikan di program ini (bukan draf, ditutup, atau program lain).
    let tersedia = judul_daftar(&j, "tersedia");
    assert!(
        tersedia.contains(&"Analis Data".into()) && tersedia.contains(&"Analis Tambahan 2".into())
    );
    for tak_boleh in ["Analis Draf", "Analis Lama", "Peneliti Data"] {
        assert!(!tersedia.contains(&tak_boleh.to_string()), "{tak_boleh}");
    }

    // Keempat ditolak; daftar tidak berubah. Pengulangan juga ditolak.
    let r = simpan_pilihan(&d, &d.ani, b, &[d.l_desain, d.l_data, extra, extra2]).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("maksimal 3"));
    assert_eq!(
        simpan_pilihan(&d, &d.ani, b, &[d.l_data, d.l_data])
            .await
            .status,
        422
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM preferensi WHERE berkas_id = $1")
        .bind(b)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 3);

    // Diganti utuh: mengubah urutan dan mengurangi pilihan; lalu dikosongkan.
    let r = simpan_pilihan(&d, &d.ani, b, &[d.l_data]).await;
    assert_eq!(judul_daftar(&r.json(), "dipilih"), ["Analis Data"]);
    let r = simpan_pilihan(&d, &d.ani, b, &[]).await;
    assert_eq!(r.json()["dipilih"].as_array().unwrap().len(), 0);

    let audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'simpan_preferensi'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(audit, 3);
}

#[sqlx::test]
async fn preferensi_hanya_lowongan_dipublikasikan_di_program_berkas(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "eligible").await;
    for (nama, id) in [
        ("draf", d.l_draf),
        ("ditutup", d.l_ditutup),
        ("program lain", d.l_lain_program),
        ("tidak ada", Uuid::new_v4()),
    ] {
        let r = simpan_pilihan(&d, &d.ani, b, &[d.l_data, id]).await;
        assert_eq!(r.status, 422, "{nama}");
        assert!(
            r.json()["pesan"]
                .as_str()
                .unwrap()
                .contains("tidak dapat dipilih"),
            "{nama}"
        );
    }
    // Tidak ada yang tersimpan dari percobaan gagal (atomik).
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM preferensi")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    // Body dengan field lain ditolak.
    let r = panggil(
        &d.pool,
        "PUT",
        &format!("/api/berkas/{b}/preferensi"),
        &d.ani,
        Some(json!({ "lowongan_ids": [], "status": "matching" })),
    )
    .await;
    assert!(r.status == 400 || r.status == 422);
}

#[sqlx::test]
async fn preferensi_hanya_pemilik_saat_eligible_atau_matching(pool: PgPool) {
    let d = dunia(pool).await;
    let draf = berkas_ani(&d, "draf").await;
    // Berkas masih draf: urutan salah (409).
    assert_eq!(
        simpan_pilihan(&d, &d.ani, draf, &[d.l_data]).await.status,
        409
    );

    // Pindahkan ke eligible: peran salah atau di luar cakupan ditolak 403, tanpa sesi 401.
    for s in ["diajukan", "terverifikasi", "eligible"] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(draf)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    for sesi in [&d.staf, &d.kepala, &d.kaprodi_x, &d.budi, &d.pic_a] {
        assert_eq!(
            simpan_pilihan(&d, sesi, draf, &[d.l_data]).await.status,
            403
        );
    }
    let r = common::kirim(
        &immersion_backend::app::bangun_router(common::status(&d.pool, &[])),
        axum::http::Request::put(format!("/api/berkas/{draf}/preferensi"))
            .header("content-type", "application/json")
            .body(axum::body::Body::from("{\"lowongan_ids\":[]}"))
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, 401);
    assert_eq!(
        simpan_pilihan(&d, &d.ani, draf, &[d.l_data]).await.status,
        200
    );

    // Sesudah penempatan (status lebih lanjut) preferensi terkunci.
    for s in ["matching", "diterima_mitra", "ditempatkan"] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(draf)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    assert_eq!(
        simpan_pilihan(&d, &d.ani, draf, &[d.l_desain]).await.status,
        409
    );
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/berkas/{draf}/preferensi"),
        &d.ani,
        None,
    )
    .await;
    assert_eq!(r.json()["boleh_ubah"], false);
    assert_eq!(r.json()["tersedia"].as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn peninjau_melihat_preferensi_tetapi_pic_tidak(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    simpan_pilihan(&d, &d.ani, b, &[d.l_data]).await;
    let url = format!("/api/berkas/{b}/preferensi");
    for sesi in [&d.staf, &d.kepala, &d.kaprodi_x] {
        let r = panggil(&d.pool, "GET", &url, sesi, None).await;
        assert_eq!(r.status, 200);
        assert_eq!(judul_daftar(&r.json(), "dipilih"), ["Analis Data"]);
        assert_eq!(r.json()["boleh_ubah"], false);
        assert_eq!(r.json()["tersedia"].as_array().unwrap().len(), 0);
    }
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.budi, None).await.status,
        403
    );
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.pic_a, None).await.status,
        403
    );
}

#[sqlx::test]
async fn basis_data_menjaga_batas_tiga_dan_program_yang_sama(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "eligible").await;
    let kode = |e: sqlx::Error| {
        e.as_database_error()
            .and_then(|x| x.code())
            .map(|c| c.to_string())
            .unwrap_or_default()
    };

    // Urutan 4 melanggar CHECK.
    let e = sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 4)")
        .bind(b).bind(d.l_data).bind(d.program).execute(&d.pool).await.unwrap_err();
    assert_eq!(kode(e), "23514");
    // Lowongan program lain melanggar FK gabungan (lowongan, program).
    let e = sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 1)")
        .bind(b).bind(d.l_lain_program).bind(d.program).execute(&d.pool).await.unwrap_err();
    assert_eq!(kode(e), "23503");
    // Program yang tidak sama dengan program berkas melanggar FK gabungan (berkas, program).
    let e = sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 1)")
        .bind(b).bind(d.l_lain_program).bind(d.program_lain).execute(&d.pool).await.unwrap_err();
    assert_eq!(kode(e), "23503");
    // Satu lowongan dua kali dan urutan ganda ditolak.
    sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 1)")
        .bind(b).bind(d.l_data).bind(d.program).execute(&d.pool).await.unwrap();
    let e = sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 2)")
        .bind(b).bind(d.l_data).bind(d.program).execute(&d.pool).await.unwrap_err();
    assert_eq!(kode(e), "23505");
    let e = sqlx::query("INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, 1)")
        .bind(b).bind(d.l_desain).bind(d.program).execute(&d.pool).await.unwrap_err();
    assert_eq!(kode(e), "23505");
}

// ============================================================ rekomendasi

#[sqlx::test]
async fn rekomendasi_mengurutkan_berdasarkan_kecocokan_dan_menjelaskan_istilahnya(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    let isian = panggil(&d.pool, "GET", "/api/saya", &d.ani, None).await; // memastikan sesi hidup
    assert_eq!(isian.status, 200);
    sqlx::query("INSERT INTO isian_berkas (berkas_id, isi) VALUES ($1, '{\"minat\": \"analisis data dan python\", \"motivasi\": \"ingin belajar\"}')")
        .bind(b).execute(&d.pool).await.unwrap();

    let url = format!("/api/matching/berkas/{b}/rekomendasi");
    let r = panggil(&d.pool, "GET", &url, &d.staf, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["mahasiswa"], "A1");
    let daftar = j["lowongan"].as_array().unwrap();
    // Hanya lowongan Dipublikasikan di program berkas (bukan draf, ditutup, atau program lain).
    assert_eq!(daftar.len(), 2);
    assert_eq!(daftar[0]["judul"], "Analis Data");
    assert_eq!(daftar[1]["judul"], "Desainer Grafis");
    assert!(daftar[0]["skor"].as_u64().unwrap() > daftar[1]["skor"].as_u64().unwrap());
    assert!(daftar[0]["istilah_minat"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == "python"));
    assert!(daftar[0]["istilah_minat"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == "data"));
    // CPL prodi ("analisis data dan pemrograman") ikut dihitung dan dilaporkan terpisah.
    assert!(daftar[0]["istilah_cpl"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == "data"));
    assert!(daftar[0]["urutan_pilihan"].is_null());

    // Preferensi mahasiswa menambah bonus dan ditandai.
    let sebelum = daftar[1]["skor"].as_u64().unwrap();
    simpan_pilihan(&d, &d.ani, b, &[d.l_desain]).await;
    let j = panggil(&d.pool, "GET", &url, &d.staf, None).await.json();
    let desain = j["lowongan"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["judul"] == "Desainer Grafis")
        .unwrap();
    assert_eq!(desain["urutan_pilihan"], 1);
    assert_eq!(desain["skor"].as_u64().unwrap(), sebelum + 10);
    assert_eq!(j["jumlah_preferensi"], 1);
}

#[sqlx::test]
async fn rekomendasi_dan_antrean_hanya_untuk_biro_dan_hanya_berkas_matching(pool: PgPool) {
    let d = dunia(pool).await;
    let matching = berkas_ani(&d, "matching").await;
    let eligible = berkas_untuk(
        &d,
        sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'budi@uji.test'")
            .fetch_one(&d.pool)
            .await
            .unwrap(),
        "eligible",
    )
    .await;

    let url = format!("/api/matching/berkas/{matching}/rekomendasi");
    for sesi in [&d.staf, &d.kepala] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 200);
    }
    for sesi in [&d.ani, &d.budi, &d.kaprodi_x, &d.pic_a] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 403);
        assert_eq!(
            panggil(&d.pool, "GET", "/api/matching/berkas", sesi, None)
                .await
                .status,
            403
        );
    }
    // Berkas yang belum Matching: urutan salah (409). Tidak ada: 404.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/matching/berkas/{eligible}/rekomendasi"),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 409);
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/matching/berkas/{}/rekomendasi", Uuid::new_v4()),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Antrean: hanya berkas Matching, dengan pencarian dan jumlah preferensi.
    simpan_pilihan(&d, &d.ani, matching, &[d.l_data, d.l_desain]).await;
    let j = panggil(&d.pool, "GET", "/api/matching/berkas", &d.staf, None)
        .await
        .json();
    assert_eq!(j["total"], 1);
    assert_eq!(j["berkas"][0]["id"], matching.to_string());
    assert_eq!(j["berkas"][0]["jumlah_preferensi"], 2);
    assert_eq!(j["berkas"][0]["skema"], "Internship/Co-op");
    let j = panggil(
        &d.pool,
        "GET",
        "/api/matching/berkas?cari=tidak-ada",
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(j["total"], 0);
}

// ============================================================ shortlist dan keputusan PIC (irisan B)

async fn shortlist(d: &Dunia, sesi: &Sesi, berkas: Uuid, ids: &[Uuid]) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/matching/berkas/{berkas}/kandidat"),
        sesi,
        Some(json!({ "lowongan_ids": ids })),
    )
    .await
}

async fn keputusan(
    d: &Dunia,
    sesi: &Sesi,
    kandidat: Uuid,
    aksi: &str,
    alasan: Option<&str>,
) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/kandidat/{kandidat}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi, "alasan": alasan })),
    )
    .await
}

async fn kandidat_id(pool: &PgPool, berkas: Uuid, lowongan: Uuid) -> Uuid {
    sqlx::query_scalar(
        "SELECT id FROM kandidat WHERE berkas_id = $1 AND lowongan_id = $2 ORDER BY dibuat_pada DESC LIMIT 1",
    )
    .bind(berkas)
    .bind(lowongan)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn status_kandidat(pool: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM kandidat WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn status_berkas(pool: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(id)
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

/// Mitra lain dengan satu lowongan Dipublikasikan di program utama dan satu PIC-nya.
async fn mitra_b(d: &Dunia) -> (Uuid, Sesi) {
    let mitra = mitra_aktif(&d.pool, "PT Beta").await;
    let l = lowongan(
        &d.pool,
        mitra,
        d.program,
        "Analis Beta",
        "Python",
        "dipublikasikan",
    )
    .await;
    let (_, pic) = pengguna_dengan_sesi(
        &d.pool,
        "pic-b@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra))],
    )
    .await;
    (l, pic)
}

async fn hitung(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn shortlist_oleh_biro_ke_lowongan_yang_sah_dan_tidak_digandakan(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;

    // Sah: dua lowongan, kandidat berstatus diajukan, PIC mitra diberi tahu satu kali per lowongan.
    let r = shortlist(&d, &d.staf, b, &[d.l_data, d.l_desain]).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    let daftar = j["kandidat"].as_array().unwrap();
    assert_eq!(daftar.len(), 2);
    assert!(daftar
        .iter()
        .all(|k| k["status"] == "diajukan" && k["mitra"] == "PT Alfa"));
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE n.jenis = 'kandidat_baru' AND p.email = 'pic-a@uji.test'"
        )
        .await,
        2
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'kandidat' AND aksi = 'shortlist'"
        )
        .await,
        2
    );

    // Dikirim ulang: tidak digandakan dan tidak ada notifikasi baru. Kepala Biro juga berhak.
    let r = shortlist(&d, &d.kepala, b, &[d.l_data]).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["kandidat"].as_array().unwrap().len(), 2);
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM kandidat").await, 2);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'kandidat_baru'"
        )
        .await,
        2
    );
}

#[sqlx::test]
async fn shortlist_menolak_lowongan_tidak_sah_berkas_bukan_matching_dan_peran_lain(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;

    // Draf, ditutup, program lain, tidak ada, campuran, kosong, dan ganda: 422, tanpa meninggalkan apa pun.
    for ids in [
        vec![d.l_draf],
        vec![d.l_ditutup],
        vec![d.l_lain_program],
        vec![Uuid::new_v4()],
        vec![d.l_data, d.l_draf],
        vec![],
        vec![d.l_data, d.l_data],
    ] {
        assert_eq!(shortlist(&d, &d.staf, b, &ids).await.status, 422, "{ids:?}");
    }
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM kandidat").await, 0);

    // Berkas tidak ada: 404. Peran lain: 403, baik mengirim maupun melihat daftar.
    assert_eq!(
        shortlist(&d, &d.staf, Uuid::new_v4(), &[d.l_data])
            .await
            .status,
        404
    );
    let url = format!("/api/matching/berkas/{b}/kandidat");
    for sesi in [&d.ani, &d.budi, &d.kaprodi_x, &d.pic_a] {
        assert_eq!(shortlist(&d, sesi, b, &[d.l_data]).await.status, 403);
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 403);
    }
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.staf, None).await.status,
        200
    );
    let url = format!("/api/matching/berkas/{}/kandidat", Uuid::new_v4());
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.staf, None).await.status,
        404
    );

    // Berkas yang belum Matching: urutan salah (409).
    for status in ["eligible", "draf"] {
        let b = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, status).await;
        let r = shortlist(&d, &d.staf, b, &[d.l_data]).await;
        assert_eq!(r.status, 409, "{status}: {:?}", r.json());
        sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
            .bind(b)
            .execute(&d.pool)
            .await
            .unwrap();
    }
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM kandidat").await, 0);
}

#[sqlx::test]
async fn pic_menerima_kandidat_berkas_diterima_mitra_dan_kandidat_lain_ditarik(pool: PgPool) {
    let d = dunia(pool).await;
    let (l_beta, pic_b) = mitra_b(&d).await;
    let b = berkas_ani(&d, "matching").await;
    shortlist(&d, &d.staf, b, &[d.l_data, d.l_desain, l_beta]).await;
    let k_data = kandidat_id(&d.pool, b, d.l_data).await;
    let k_desain = kandidat_id(&d.pool, b, d.l_desain).await;
    let k_beta = kandidat_id(&d.pool, b, l_beta).await;

    let r = keputusan(&d, &d.pic_a, k_data, "terima", None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "diterima");
    assert_eq!(r.json()["status_berkas"], "diterima_mitra");

    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");
    assert_eq!(status_kandidat(&d.pool, k_data).await, "diterima");
    assert_eq!(status_kandidat(&d.pool, k_desain).await, "ditarik");
    assert_eq!(status_kandidat(&d.pool, k_beta).await, "ditarik");

    // Riwayat dan audit: berkas lewat mesin status, kandidat lewat tabel transisinya.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion' AND aksi = 'terima_kandidat'
               AND dari_status = 'matching' AND ke_status = 'diterima_mitra'"
        )
        .await,
        1
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'kandidat' AND aksi IN ('terima', 'tarik')"
        )
        .await,
        3
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM jejak_audit WHERE entitas = 'kandidat' AND aksi = 'terima' AND peran = 'pic_mitra'"
        )
        .await,
        1
    );
    // Kepala Biro diberi tahu bahwa ada penempatan yang menunggu ditetapkan.
    assert!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi
             WHERE jenis = 'menunggu_tindakan' AND penerima_peran = 'kepala_biro_immersion'"
        )
        .await
            >= 1
    );

    // Putusan ulang atau pada kandidat yang sudah ditarik: 409.
    assert_eq!(
        keputusan(&d, &d.pic_a, k_data, "terima", None).await.status,
        409
    );
    assert_eq!(
        keputusan(&d, &d.pic_a, k_desain, "tolak", Some("x"))
            .await
            .status,
        409
    );
    assert_eq!(
        keputusan(&d, &pic_b, k_beta, "terima", None).await.status,
        409
    );
    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");
}

#[sqlx::test]
async fn penolakan_wajib_beralasan_dan_berkas_tetap_matching(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    shortlist(&d, &d.staf, b, &[d.l_data, d.l_desain]).await;
    let k_data = kandidat_id(&d.pool, b, d.l_data).await;
    let k_desain = kandidat_id(&d.pool, b, d.l_desain).await;

    for alasan in [None, Some("   ")] {
        let r = keputusan(&d, &d.pic_a, k_data, "tolak", alasan).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
        assert!(r.json()["pesan"].as_str().unwrap().contains("Alasan"));
    }
    assert_eq!(status_kandidat(&d.pool, k_data).await, "diajukan");

    let r = keputusan(&d, &d.pic_a, k_data, "tolak", Some("Kuota magang penuh")).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status_berkas"], "matching");
    assert_eq!(status_kandidat(&d.pool, k_data).await, "ditolak");
    assert_eq!(status_kandidat(&d.pool, k_desain).await, "diajukan");
    assert_eq!(status_berkas(&d.pool, b).await, "matching");
    let alasan: Option<String> = sqlx::query_scalar("SELECT alasan FROM kandidat WHERE id = $1")
        .bind(k_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(alasan.as_deref(), Some("Kuota magang penuh"));
    assert_eq!(
        keputusan(&d, &d.pic_a, k_data, "tolak", Some("lagi"))
            .await
            .status,
        409
    );

    // Setelah ditolak, Biro boleh mengajukan lowongan itu lagi (kandidat baru).
    assert_eq!(shortlist(&d, &d.staf, b, &[d.l_data]).await.status, 200);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM kandidat WHERE status = 'diajukan'"
        )
        .await,
        2
    );
}

#[sqlx::test]
async fn keputusan_hanya_pic_mitra_pemilik_lowongan(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, pic_b) = mitra_b(&d).await;
    let b = berkas_ani(&d, "matching").await;
    shortlist(&d, &d.staf, b, &[d.l_data]).await;
    let k = kandidat_id(&d.pool, b, d.l_data).await;

    // Staf, Kepala, Kaprodi, mahasiswa, dan PIC mitra lain tidak boleh memutuskan; tidak ada input atas nama.
    for sesi in [&d.staf, &d.kepala, &d.kaprodi_x, &d.ani, &d.budi, &pic_b] {
        for aksi in ["terima", "tolak"] {
            assert_eq!(
                keputusan(&d, sesi, k, aksi, Some("alasan")).await.status,
                403,
                "{aksi}"
            );
        }
    }
    assert_eq!(
        keputusan(&d, &d.pic_a, Uuid::new_v4(), "terima", None)
            .await
            .status,
        404
    );
    assert_eq!(status_kandidat(&d.pool, k).await, "diajukan");
    assert_eq!(status_berkas(&d.pool, b).await, "matching");

    // Status tidak pernah dikirim dari klien: aksi di luar daftar ditolak, begitu pula aksi berkas milik modul.
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/kandidat/{k}/aksi"),
        &d.pic_a,
        Some(json!({ "aksi": "diterima_mitra" })),
    )
    .await;
    assert!(r.status == 422 || r.status == 400, "{}", r.status);
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{b}/aksi"),
        &d.pic_a,
        Some(json!({ "aksi": "terima_kandidat" })),
    )
    .await;
    assert!(r.status == 403 || r.status == 409, "{}", r.status);
    assert_eq!(status_berkas(&d.pool, b).await, "matching");
}

#[sqlx::test]
async fn keputusan_pada_berkas_yang_sudah_bergerak_ditolak_409(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    shortlist(&d, &d.staf, b, &[d.l_data]).await;
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    sqlx::query("UPDATE berkas_immersion SET status = 'diterima_mitra' WHERE id = $1")
        .bind(b)
        .execute(&d.pool)
        .await
        .unwrap();
    for aksi in ["terima", "tolak"] {
        assert_eq!(
            keputusan(&d, &d.pic_a, k, aksi, Some("x")).await.status,
            409
        );
    }
    assert_eq!(status_kandidat(&d.pool, k).await, "diajukan");
}

#[sqlx::test]
async fn kegagalan_di_tengah_penerimaan_membatalkan_semuanya(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    shortlist(&d, &d.staf, b, &[d.l_data, d.l_desain]).await;
    let k_data = kandidat_id(&d.pool, b, d.l_data).await;
    let k_desain = kandidat_id(&d.pool, b, d.l_desain).await;

    // Paksa mesin status menolak langkah terakhir: baris transisi terima_kandidat dihapus.
    sqlx::query("DELETE FROM transisi_berkas WHERE aksi = 'terima_kandidat'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = keputusan(&d, &d.pic_a, k_data, "terima", None).await;
    assert_eq!(r.status, 409, "{:?}", r.json());

    // Tidak ada yang setengah jadi: kedua kandidat masih diajukan, berkas masih Matching, tanpa riwayat baru.
    assert_eq!(status_kandidat(&d.pool, k_data).await, "diajukan");
    assert_eq!(status_kandidat(&d.pool, k_desain).await, "diajukan");
    assert_eq!(status_berkas(&d.pool, b).await, "matching");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'kandidat' AND aksi <> 'shortlist'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn pic_melihat_kandidat_tanpa_data_akademik_dan_hanya_mitranya(pool: PgPool) {
    let d = dunia(pool).await;
    let (l_beta, pic_b) = mitra_b(&d).await;
    let b = berkas_ani(&d, "matching").await;
    sqlx::query(
        "INSERT INTO isian_berkas (berkas_id, isi) VALUES ($1, '{\"minat\":\"analisis data\",\"motivasi\":\"ingin belajar\"}')",
    )
    .bind(b)
    .execute(&d.pool)
    .await
    .unwrap();
    for jenis in ["cv", "portofolio", "transkrip"] {
        sqlx::query(
            "INSERT INTO dokumen_berkas (berkas_id, jenis, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
             VALUES ($1, $2, $3, $4, 'application/pdf', 10, sha256('x'::bytea), $5)",
        )
        .bind(b)
        .bind(jenis)
        .bind(format!("kunci-{jenis}"))
        .bind(format!("{jenis}.pdf"))
        .bind(d.ani_id)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    shortlist(&d, &d.staf, b, &[d.l_data, l_beta]).await;

    let r = panggil(&d.pool, "GET", "/api/matching/kandidat", &d.pic_a, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    let daftar = j["kandidat"].as_array().unwrap();
    assert_eq!(daftar.len(), 1, "hanya kandidat lowongan mitra sendiri");
    let k = &daftar[0];
    assert_eq!(k["mahasiswa"], "A1");
    assert_eq!(k["prodi"], "Prodi X");
    assert_eq!(k["minat"], "analisis data");
    assert_eq!(k["lowongan"], "Analis Data");
    // Tidak ada IPK, SKS, nilai, atau NIM, baik sebagai kunci maupun nilai.
    let teks = j.to_string().to_lowercase();
    for terlarang in ["ipk", "sks", "nilai", "nim", "3.5", "\"90\""] {
        assert!(!teks.contains(terlarang), "bocor: {terlarang} di {teks}");
    }
    // Dokumen yang ditawarkan hanya CV dan portofolio.
    let mut jenis: Vec<&str> = k["dokumen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["jenis"].as_str().unwrap())
        .collect();
    jenis.sort();
    assert_eq!(jenis, ["cv", "portofolio"]);

    let r = panggil(&d.pool, "GET", "/api/matching/kandidat", &pic_b, None).await;
    assert_eq!(r.json()["kandidat"].as_array().unwrap().len(), 1);
    assert_eq!(r.json()["kandidat"][0]["lowongan"], "Analis Beta");

    for sesi in [&d.staf, &d.ani, &d.kaprodi_x] {
        assert_eq!(
            panggil(&d.pool, "GET", "/api/matching/kandidat", sesi, None)
                .await
                .status,
            403
        );
    }
}

#[sqlx::test]
async fn pic_hanya_mengunduh_cv_dan_portofolio_kandidat_mitranya(pool: PgPool) {
    use common::{http::minta, kirim, status};
    use immersion_backend::{app::bangun_router, integrations::penyimpanan::Penyimpanan};

    let d = dunia(pool).await;
    let (l_beta, pic_b) = mitra_b(&d).await;
    let b = berkas_ani(&d, "matching").await;
    let b_budi = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "matching").await;
    let mut dok = std::collections::HashMap::new();
    for (berkas, jenis) in [
        (b, "cv"),
        (b, "portofolio"),
        (b, "transkrip"),
        (b_budi, "cv"),
    ] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO dokumen_berkas (berkas_id, jenis, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
             VALUES ($1, $2, $3, $4, 'application/pdf', 10, sha256('x'::bytea), $5) RETURNING id",
        )
        .bind(berkas)
        .bind(jenis)
        .bind(format!("kunci-{berkas}-{jenis}"))
        .bind(format!("{jenis}.pdf"))
        .bind(d.ani_id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
        dok.insert((berkas == b, jenis), id);
    }
    let router = bangun_router(status(&d.pool, &[]).dengan_penyimpanan(Penyimpanan::memori()));
    let unduh = |sesi: &Sesi, id: Uuid| {
        let router = router.clone();
        let req = minta("GET", &format!("/api/dokumen/{id}/unduh"), Some(sesi), None);
        async move { kirim(&router, req).await.status }
    };

    // Sebelum shortlist: PIC tidak boleh membuka dokumen mahasiswa mana pun.
    assert_eq!(unduh(&d.pic_a, dok[&(true, "cv")]).await, 403);

    shortlist(&d, &d.staf, b, &[d.l_data, l_beta]).await;
    assert_eq!(unduh(&d.pic_a, dok[&(true, "cv")]).await, 200);
    assert_eq!(unduh(&d.pic_a, dok[&(true, "portofolio")]).await, 200);
    assert_eq!(unduh(&pic_b, dok[&(true, "cv")]).await, 200);
    // Dokumen lain dan berkas yang tidak dishortlist: 403.
    assert_eq!(unduh(&d.pic_a, dok[&(true, "transkrip")]).await, 403);
    assert_eq!(unduh(&d.pic_a, dok[&(false, "cv")]).await, 403);
    // Pembukaan tercatat di audit dengan peran PIC Mitra.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'unduh_dokumen' AND peran = 'pic_mitra'"
        )
        .await,
        3
    );

    // Kandidat ditolak: akses PIC mitra itu dicabut; mitra lain yang masih diajukan tetap bisa.
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    keputusan(&d, &d.pic_a, k, "tolak", Some("Tidak sesuai")).await;
    assert_eq!(unduh(&d.pic_a, dok[&(true, "cv")]).await, 403);
    assert_eq!(unduh(&pic_b, dok[&(true, "cv")]).await, 200);
    // Mahasiswa lain tetap 403.
    assert_eq!(unduh(&d.budi, dok[&(true, "cv")]).await, 403);
}

#[sqlx::test]
async fn basis_data_menjaga_kandidat_walau_aplikasi_dilewati(pool: PgPool) {
    let d = dunia(pool).await;
    let b = berkas_ani(&d, "matching").await;
    let staf_id = id_pengguna(&d.pool, "staf@uji.test").await;
    let tambah = |lowongan: Uuid, program: Uuid, status: &'static str| {
        let pool = d.pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO kandidat (berkas_id, lowongan_id, program_id, status, diajukan_oleh, diputuskan_pada)
                 VALUES ($1, $2, $3, $4::status_kandidat, $5, CASE WHEN $4 = 'diajukan' THEN NULL ELSE now() END)",
            )
            .bind(b)
            .bind(lowongan)
            .bind(program)
            .bind(status)
            .bind(staf_id)
            .execute(&pool)
            .await
        }
    };
    assert!(tambah(d.l_data, d.program, "diajukan").await.is_ok());
    // Ganda untuk pasangan yang sama, program tidak sama, dan kandidat baru yang sudah berstatus akhir.
    assert!(tambah(d.l_data, d.program, "diajukan").await.is_err());
    assert!(tambah(d.l_lain_program, d.program_lain, "diajukan")
        .await
        .is_err());
    assert!(tambah(d.l_lain_program, d.program, "diajukan")
        .await
        .is_err());
    assert!(tambah(d.l_desain, d.program, "diterima").await.is_err());

    // Dua kandidat diterima untuk satu berkas ditolak, begitu pula perpindahan yang tidak terdaftar.
    assert!(tambah(d.l_desain, d.program, "diajukan").await.is_ok());
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    let k2 = kandidat_id(&d.pool, b, d.l_desain).await;
    let ubah = |id: Uuid, ke: &'static str| {
        let pool = d.pool.clone();
        async move {
            sqlx::query(
                "UPDATE kandidat SET status = $2::status_kandidat, diputuskan_pada = now() WHERE id = $1",
            )
            .bind(id)
            .bind(ke)
            .execute(&pool)
            .await
        }
    };
    assert!(ubah(k, "diterima").await.is_ok());
    assert!(ubah(k2, "diterima").await.is_err());
    // Kandidat yang sudah diputuskan tidak bisa dikembalikan, diganti, atau diubah diam-diam.
    assert!(ubah(k, "diajukan").await.is_err());
    assert!(ubah(k, "ditolak").await.is_err());
    assert!(
        sqlx::query("UPDATE kandidat SET alasan = 'ubah diam-diam' WHERE id = $1")
            .bind(k)
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE kandidat SET lowongan_id = $2 WHERE id = $1")
            .bind(k2)
            .bind(d.l_data)
            .execute(&d.pool)
            .await
            .is_err()
    );
}

// ============================================================ catatan CPL dan penetapan penempatan (irisan C)

async fn catat_cpl(
    d: &Dunia,
    sesi: &Sesi,
    berkas: Uuid,
    sesuai: bool,
    catatan: Option<&str>,
) -> common::Respons {
    panggil(
        &d.pool,
        "PUT",
        &format!("/api/matching/berkas/{berkas}/catatan-cpl"),
        sesi,
        Some(json!({ "sesuai": sesuai, "catatan": catatan })),
    )
    .await
}

async fn tetapkan(d: &Dunia, sesi: &Sesi, berkas: Uuid) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/matching/berkas/{berkas}/penempatan"),
        sesi,
        None,
    )
    .await
}

/// Berkas milik `pengguna` yang sudah Matching, dishortlist ke `lowongan`, dan diterima PIC mitra Alfa.
async fn diterima_mitra(d: &Dunia, pengguna: Uuid, lowongan: Uuid) -> Uuid {
    let b = berkas_untuk(d, pengguna, "matching").await;
    assert_eq!(shortlist(d, &d.staf, b, &[lowongan]).await.status, 200);
    let k = kandidat_id(&d.pool, b, lowongan).await;
    assert_eq!(keputusan(d, &d.pic_a, k, "terima", None).await.status, 200);
    b
}

async fn kaprodi_y(d: &Dunia) -> Sesi {
    let prodi_y: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('Y', 'Prodi Y', 'Fak 1') RETURNING id",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    pengguna_dengan_sesi(
        &d.pool,
        "ky@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_y), None)],
    )
    .await
    .1
}

async fn mahasiswa_baru(d: &Dunia, email: &str, nim: &str) -> (Uuid, Sesi) {
    let (id, sesi) =
        pengguna_dengan_sesi(&d.pool, email, "kampus", &[("mahasiswa", None, None)]).await;
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         SELECT $1, $1, prodi_id, 5, 3.5, 90, true, $2 FROM mahasiswa_siakad WHERE nim = 'A1'",
    )
    .bind(nim)
    .bind(id)
    .execute(&d.pool)
    .await
    .unwrap();
    (id, sesi)
}

#[sqlx::test]
async fn catatan_cpl_hanya_kaprodi_prodi_mahasiswa_saat_diterima_mitra(pool: PgPool) {
    let d = dunia(pool).await;
    let ky = kaprodi_y(&d).await;

    // Berkas yang baru Matching (belum diterima mitra): urutan salah, 409.
    let awal = berkas_ani(&d, "matching").await;
    assert_eq!(
        catat_cpl(&d, &d.kaprodi_x, awal, true, None).await.status,
        409
    );
    // Belum ada kandidat yang diterima: tidak ada lowongan untuk dinilai.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/matching/berkas/{awal}/catatan-cpl"),
        &d.kaprodi_x,
        None,
    )
    .await;
    assert_eq!(r.json()["lowongan"], Value::Null);
    assert_eq!(r.json()["ada"], false);
    sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
        .bind(awal)
        .execute(&d.pool)
        .await
        .unwrap();

    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    let url = format!("/api/matching/berkas/{b}/catatan-cpl");
    let r = panggil(&d.pool, "GET", &url, &d.kaprodi_x, None).await;
    assert_eq!(r.json()["ada"], false);
    // Kaprodi melihat lowongan yang diterima mitra sebagai bahan penilaian CPL, sebelum menulis catatan.
    let lowongan = &r.json()["lowongan"];
    assert_eq!(lowongan["judul"], "Analis Data");
    assert_eq!(lowongan["mitra"], "PT Alfa");
    assert_eq!(lowongan["kompetensi"], "Python, SQL");
    assert_eq!(lowongan["lokasi"], "Jakarta");
    assert_eq!(lowongan["deskripsi"], "Deskripsi pekerjaan");

    // Peran dan cakupan: Staf, Kepala, PIC, mahasiswa, dan Kaprodi prodi lain tidak boleh menulis.
    for sesi in [&d.staf, &d.kepala, &d.pic_a, &d.ani, &d.budi, &ky] {
        assert_eq!(catat_cpl(&d, sesi, b, true, None).await.status, 403);
    }
    // Tidak sesuai wajib dijelaskan.
    for catatan in [None, Some("  ")] {
        let r = catat_cpl(&d, &d.kaprodi_x, b, false, catatan).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM catatan_cpl").await, 0);

    let r = catat_cpl(
        &d,
        &d.kaprodi_x,
        b,
        false,
        Some("Tidak relevan dengan CPL-1"),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["sesuai"], false);
    // Diperbarui sampai ditetapkan: baris tetap satu, audit mencatat nilai lama dan baru.
    let r = catat_cpl(&d, &d.kaprodi_x, b, true, Some("Sesuai setelah diskusi")).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["sesuai"], true);
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM catatan_cpl").await, 1);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'catat_cpl' AND peran = 'kaprodi'
               AND (nilai_lama IS NULL) = false"
        )
        .await,
        1
    );

    // Melihat: Kaprodi prodinya, Staf, dan Kepala boleh; PIC, mahasiswa, dan Kaprodi lain 403.
    for sesi in [&d.kaprodi_x, &d.staf, &d.kepala] {
        let r = panggil(&d.pool, "GET", &url, sesi, None).await;
        assert_eq!(r.status, 200);
        assert_eq!(r.json()["catatan"], "Sesuai setelah diskusi");
    }
    for sesi in [&d.pic_a, &d.ani, &ky] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 403);
    }
    let tidak_ada = format!("/api/matching/berkas/{}/catatan-cpl", Uuid::new_v4());
    assert_eq!(
        panggil(&d.pool, "GET", &tidak_ada, &d.staf, None)
            .await
            .status,
        404
    );

    // Basis data: catatan hanya untuk kandidat yang diterima pada lowongan yang sama.
    let k_lain = kandidat_id(&d.pool, b, d.l_data).await;
    assert!(sqlx::query(
        "INSERT INTO catatan_cpl (berkas_id, lowongan_id, kandidat_id, sesuai, dibuat_oleh)
         VALUES ($1, $2, $3, true, $4)",
    )
    .bind(b)
    .bind(d.l_desain)
    .bind(k_lain)
    .bind(id_pengguna(&d.pool, "staf@uji.test").await)
    .execute(&d.pool)
    .await
    .is_err());
}

#[sqlx::test]
async fn kepala_menetapkan_penempatan_dari_periode_dan_lowongan(pool: PgPool) {
    let d = dunia(pool).await;
    let mentor: Uuid = sqlx::query_scalar("SELECT mentor_id FROM lowongan WHERE id = $1")
        .bind(d.l_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;

    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["status_berkas"], "ditempatkan");
    assert_eq!(j["lowongan_penuh"], false, "kuota 2, baru terisi 1");
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");

    // Mentor dari lowongan, tanggal dari periode (mulai periode ada di masa depan, selesai = tutup periode).
    let (mulai, selesai, mentor_id, status): (String, String, Option<Uuid>, String) =
        sqlx::query_as(
            "SELECT p.tanggal_mulai::text, p.tanggal_selesai::text, p.mentor_id, p.status::text
             FROM penempatan p WHERE p.berkas_id = $1",
        )
        .bind(b)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let (buka, tutup): (String, String) =
        sqlx::query_as("SELECT tanggal_buka::text, tanggal_tutup::text FROM periode")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(mulai, buka);
    assert_eq!(selesai, tutup);
    assert_eq!(mentor_id, Some(mentor));
    assert_eq!(status, "aktif");
    assert_eq!(j["tanggal_mulai"].as_str(), Some(buka.as_str()));

    // Riwayat, audit, dan notifikasi.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion'
               AND aksi = 'tetapkan_penempatan' AND dari_status = 'diterima_mitra' AND ke_status = 'ditempatkan'"
        )
        .await,
        1
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM jejak_audit WHERE entitas = 'penempatan' AND aksi = 'tetapkan_penempatan'
               AND peran = 'kepala_biro_immersion'"
        )
        .await,
        1
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE n.jenis = 'penempatan_ditetapkan' AND p.email = 'pic-a@uji.test'"
        )
        .await,
        1
    );
    // Mahasiswa diberi tahu lewat notifikasi workflow.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE p.email = 'ani@uji.test' AND n.jenis = 'status_berubah' AND n.pesan LIKE '%Ditempatkan%'"
        )
        .await,
        1
    );
    // Lowongan kuota 2 tetap Dipublikasikan.
    let l: String = sqlx::query_scalar("SELECT status::text FROM lowongan WHERE id = $1")
        .bind(d.l_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(l, "dipublikasikan");

    // Penetapan ulang: berkas sudah ditempatkan, 409; tidak ada penempatan kedua.
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 409);
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM penempatan").await, 1);
}

#[sqlx::test]
async fn penetapan_menolak_syarat_yang_belum_terpenuhi_dan_peran_lain(pool: PgPool) {
    let d = dunia(pool).await;
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;

    // Peran lain: 403 (Staf tidak menetapkan atas nama Kepala). Berkas tidak ada: 404.
    for sesi in [&d.staf, &d.kaprodi_x, &d.pic_a, &d.ani, &d.budi] {
        assert_eq!(tetapkan(&d, sesi, b).await.status, 403);
    }
    assert_eq!(tetapkan(&d, &d.kepala, Uuid::new_v4()).await.status, 404);

    // Tanpa catatan CPL, lalu catatan "tidak sesuai": 422 dengan pesan yang menunjukkan langkah berikutnya.
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("Kaprodi"));
    catat_cpl(&d, &d.kaprodi_x, b, false, Some("Tidak relevan")).await;
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("Tidak relevan"));
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;

    // Templat LA kosong: 422.
    sqlx::query("UPDATE aturan_skema SET templat_la = NULL")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("templat"));
    sqlx::query("UPDATE aturan_skema SET templat_la = '   '")
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 422);
    sqlx::query("UPDATE aturan_skema SET templat_la = 'LA {{nama_mahasiswa}}'")
        .execute(&d.pool)
        .await
        .unwrap();

    // Lowongan ditutup setelah diterima: 422. Periode sudah berakhir: 422.
    sqlx::query("UPDATE lowongan SET status = 'ditutup' WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 422);
    sqlx::query("UPDATE lowongan SET status = 'dipublikasikan' WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE periode SET tanggal_buka = current_date - 400, tanggal_tutup = current_date - 5",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 422);
    sqlx::query(
        "UPDATE periode SET tanggal_buka = current_date + 30, tanggal_tutup = current_date + 395",
    )
    .execute(&d.pool)
    .await
    .unwrap();

    // Tidak ada yang berubah selama semua penolakan itu.
    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM penempatan").await, 0);
    // Setelah semua syarat terpenuhi, berhasil.
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 200);

    // Berkas yang belum diterima mitra: 409.
    let matching = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "matching").await;
    assert_eq!(tetapkan(&d, &d.kepala, matching).await.status, 409);
}

#[sqlx::test]
async fn kuota_terisi_membuat_lowongan_penuh_dan_menolak_penempatan_berikutnya(pool: PgPool) {
    let d = dunia(pool).await;
    let (cici, _) = mahasiswa_baru(&d, "cici@uji.test", "C1").await;
    sqlx::query("UPDATE lowongan SET kuota = 1 WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    // Dua mahasiswa diterima mitra di lowongan berkuota 1 (kuota baru diperiksa saat penetapan).
    let b1 = diterima_mitra(&d, d.ani_id, d.l_data).await;
    let b2 = diterima_mitra(&d, id_pengguna(&d.pool, "budi@uji.test").await, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b1, true, None).await;
    catat_cpl(&d, &d.kaprodi_x, b2, true, None).await;

    let r = tetapkan(&d, &d.kepala, b1).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["lowongan_penuh"], true);
    let l: String = sqlx::query_scalar("SELECT status::text FROM lowongan WHERE id = $1")
        .bind(d.l_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(l, "penuh");
    // Perpindahan lowongan dicatat sebagai tindakan sistem.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'lowongan' AND aksi = 'penuhi'
               AND dari_status = 'dipublikasikan' AND ke_status = 'penuh' AND pelaku_id IS NULL"
        )
        .await,
        1
    );

    // Penempatan berikutnya di lowongan penuh: 422, berkas tetap Diterima Mitra.
    let r = tetapkan(&d, &d.kepala, b2).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("Kuota"));
    assert_eq!(status_berkas(&d.pool, b2).await, "diterima_mitra");
    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM penempatan").await, 1);

    // Lowongan penuh tidak muncul lagi sebagai rekomendasi maupun pilihan preferensi.
    let b3 = berkas_untuk(&d, cici, "matching").await;
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/matching/berkas/{b3}/rekomendasi"),
        &d.staf,
        None,
    )
    .await;
    assert!(!judul_daftar(&r.json(), "lowongan").contains(&"Analis Data".to_string()));
    assert_eq!(shortlist(&d, &d.staf, b3, &[d.l_data]).await.status, 422);
}

#[sqlx::test]
async fn basis_data_menolak_dua_penempatan_aktif_untuk_satu_berkas(pool: PgPool) {
    let d = dunia(pool).await;
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 200);

    // Lewat aplikasi: 409. Lewat SQL langsung: ditolak indeks unik penempatan aktif.
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 409);
    let kedua = sqlx::query(
        "INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date)",
    )
    .bind(b)
    .bind(d.l_desain)
    .execute(&d.pool)
    .await;
    assert!(kedua.is_err());
    // Yang sudah ditutup tidak menghalangi penempatan aktif baru.
    sqlx::query(
        "UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE berkas_id = $1",
    )
    .bind(b)
    .execute(&d.pool)
    .await
    .unwrap();
    assert!(sqlx::query(
        "INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date)",
    )
    .bind(b)
    .bind(d.l_desain)
    .execute(&d.pool)
    .await
    .is_ok());
}

#[sqlx::test]
async fn kegagalan_workflow_saat_penetapan_membatalkan_penempatan_dan_lowongan(pool: PgPool) {
    let d = dunia(pool).await;
    sqlx::query("UPDATE lowongan SET kuota = 1 WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;

    sqlx::query("DELETE FROM transisi_berkas WHERE aksi = 'tetapkan_penempatan'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 409, "{:?}", r.json());

    assert_eq!(hitung(&d.pool, "SELECT count(*) FROM penempatan").await, 0);
    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");
    let l: String = sqlx::query_scalar("SELECT status::text FROM lowongan WHERE id = $1")
        .bind(d.l_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(l, "dipublikasikan");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas IN ('penempatan', 'lowongan')"
        )
        .await,
        0
    );
}

// ============================================================ Learning Agreement (irisan D)

const TEMPLAT_LENGKAP: &str = "LA {{nama_mahasiswa}} ({{nim}}) prodi {{prodi}} skema {{skema}} di {{mitra}} sebagai {{lowongan}}, {{lokasi}}. \
Periode {{periode}}: {{tanggal_mulai}} s.d. {{tanggal_selesai}}. Mentor: {{mentor}}.\nCPL:\n{{cpl}}\nMata kuliah:\n{{mata_kuliah}}";

/// Berkas `pengguna` yang sudah Ditempatkan (LA Draf v1 dibuat sistem saat penetapan).
async fn ditempatkan(d: &Dunia, pengguna: Uuid, lowongan: Uuid) -> Uuid {
    let b = diterima_mitra(d, pengguna, lowongan).await;
    assert_eq!(catat_cpl(d, &d.kaprodi_x, b, true, None).await.status, 200);
    let r = tetapkan(d, &d.kepala, b).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    b
}

async fn la_dari(pool: &PgPool, berkas: Uuid) -> Uuid {
    sqlx::query_scalar(
        "SELECT la.id FROM learning_agreement la JOIN penempatan p ON p.id = la.penempatan_id
         WHERE p.berkas_id = $1 ORDER BY la.versi DESC LIMIT 1",
    )
    .bind(berkas)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn status_la(pool: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM learning_agreement WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn ttd(d: &Dunia, sesi: &Sesi, la: Uuid, setuju: Option<bool>) -> common::Respons {
    let body = match setuju {
        Some(s) => json!({ "setuju_data_pribadi": s, "setuju_lokasi": s }),
        None => json!({}),
    };
    panggil(
        &d.pool,
        "POST",
        &format!("/api/la/{la}/tandatangani"),
        sesi,
        Some(body),
    )
    .await
}

/// Tiga tanda tangan sah berurutan: mahasiswa, PIC mitra Alfa, Kaprodi prodi X.
async fn tandatangani_semua(d: &Dunia, mahasiswa: &Sesi, la: Uuid) {
    for (sesi, setuju) in [
        (mahasiswa, Some(true)),
        (&d.pic_a, None),
        (&d.kaprodi_x, None),
    ] {
        let r = ttd(d, sesi, la, setuju).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
    }
}

async fn la_json(d: &Dunia, sesi: &Sesi, berkas: Uuid) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/berkas/{berkas}/la"),
        sesi,
        None,
    )
    .await
}

#[sqlx::test]
async fn la_draf_dibuat_otomatis_dari_templat_tanpa_data_akademik(pool: PgPool) {
    let d = dunia(pool).await;
    sqlx::query("UPDATE aturan_skema SET templat_la = $1")
        .bind(TEMPLAT_LENGKAP)
        .execute(&d.pool)
        .await
        .unwrap();
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;

    let r = la_json(&d, &d.ani, b).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["ada"], true);
    let la = &j["terbaru"];
    assert_eq!(la["versi"], 1);
    assert_eq!(la["status"], "draf");
    assert_eq!(la["giliran"], "mahasiswa");
    assert_eq!(la["boleh_tandatangani"], true);
    assert_eq!(la["tanda_tangan"].as_array().unwrap().len(), 0);
    let isi = la["isi"].as_str().unwrap();
    for harus in [
        "LA A1 (A1)",
        "Prodi X",
        "Internship/Co-op",
        "PT Alfa",
        "Analis Data",
        "Jakarta",
        "CPL-1: Mampu menerapkan analisis data dan pemrograman",
        "MK-101 Praktik Industri (20 SKS)",
        "Mentor Uji",
    ] {
        assert!(isi.contains(harus), "tidak memuat {harus:?}: {isi}");
    }
    assert!(!isi.contains("{{"), "isian mentah tersisa: {isi}");
    // Data akademik (IPK, SKS lulus) tidak pernah masuk ke LA.
    for terlarang in ["3.5", "3,5", "ipk", "sks lulus", "90"] {
        assert!(
            !isi.to_lowercase().contains(terlarang),
            "bocor {terlarang}: {isi}"
        );
    }
    // Tanggal gaya Indonesia dari periode: "17 Nov 2026".
    let (h, bln, thn): (i32, i32, i32) = sqlx::query_as(
        "SELECT EXTRACT(DAY FROM tanggal_buka)::int, EXTRACT(MONTH FROM tanggal_buka)::int,
                EXTRACT(YEAR FROM tanggal_buka)::int FROM periode",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let bulan = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ][(bln - 1) as usize];
    assert!(isi.contains(&format!("{h} {bulan} {thn}")), "{isi}");

    // Hash isi tersimpan dan cocok dengan hitungan basis data.
    let hash_db: String = sqlx::query_scalar(
        "SELECT encode(sha256(convert_to(isi, 'UTF8')), 'hex') FROM learning_agreement",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(la["hash_isi"], hash_db);

    // Pihak yang bukan gilirannya melihat LA tetapi tidak boleh menandatangani.
    let r = la_json(&d, &d.pic_a, b).await;
    assert_eq!(r.json()["terbaru"]["boleh_tandatangani"], false);

    // Dibuat sistem, tercatat di riwayat, dan mahasiswa diberi tahu.
    let dibuat_oleh: Option<Uuid> =
        sqlx::query_scalar("SELECT dibuat_oleh FROM learning_agreement")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert!(dibuat_oleh.is_none());
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'learning_agreement' AND aksi = 'buat'
               AND dari_status IS NULL AND ke_status = 'draf'"
        )
        .await,
        1
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE n.jenis = 'la_siap' AND p.email = 'ani@uji.test'"
        )
        .await,
        1
    );
}

#[sqlx::test]
async fn templat_asing_atau_pemetaan_belum_disahkan_menggagalkan_penetapan_utuh(pool: PgPool) {
    let d = dunia(pool).await;
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;

    // Isian yang tidak dikenal: 422 dan menyebut isiannya, bukan LA dengan {{...}} mentah.
    sqlx::query("UPDATE aturan_skema SET templat_la = 'LA {{nama_mahasiswa}} bergaji {{gaji}}'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("{{gaji}}"));

    // Pemetaan SKS yang belum disahkan: tidak ada mata kuliah konversi.
    sqlx::query("UPDATE aturan_skema SET templat_la = 'LA {{nama_mahasiswa}}'")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE pemetaan_sks SET disahkan_pada = NULL")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("Pemetaan SKS"));

    // Tidak ada yang setengah jadi: penempatan, LA, riwayat, dan status berkas tidak berubah.
    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");
    for sql in [
        "SELECT count(*) FROM penempatan",
        "SELECT count(*) FROM learning_agreement",
        "SELECT count(*) FROM riwayat_status WHERE entitas IN ('penempatan', 'learning_agreement')",
    ] {
        assert_eq!(hitung(&d.pool, sql).await, 0, "{sql}");
    }

    // Setelah diperbaiki, penetapan berhasil dan LA pertama terbentuk bersamanya.
    sqlx::query("UPDATE pemetaan_sks SET disahkan_pada = now()")
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 200);
    assert_eq!(
        hitung(&d.pool, "SELECT count(*) FROM learning_agreement").await,
        1
    );
}

#[sqlx::test]
async fn la_hanya_bisa_ditandatangani_berurutan_lalu_berkas_la_lengkap(pool: PgPool) {
    let d = dunia(pool).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari(&d.pool, b).await;

    // Di luar urutan: Kaprodi atau PIC sebelum gilirannya, 409. Tidak ada yang berubah.
    for sesi in [&d.kaprodi_x, &d.pic_a] {
        let r = ttd(&d, sesi, la, None).await;
        assert_eq!(r.status, 409, "{:?}", r.json());
        assert!(r.json()["pesan"].as_str().unwrap().contains("Mahasiswa"));
    }
    assert_eq!(status_la(&d.pool, la).await, "draf");
    // Mahasiswa wajib menyetujui pemrosesan data pribadi: 422, tanpa tanda tangan.
    for setuju in [None, Some(false)] {
        assert_eq!(ttd(&d, &d.ani, la, setuju).await.status, 422);
    }
    // Persetujuan lokasi (UU 27/2022) wajib terpisah dari persetujuan data pribadi: salah satunya saja, 422.
    for body in [
        json!({ "setuju_data_pribadi": true }),
        json!({ "setuju_data_pribadi": true, "setuju_lokasi": false }),
        json!({ "setuju_lokasi": true }),
    ] {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/la/{la}/tandatangani"),
            &d.ani,
            Some(body),
        )
        .await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    assert_eq!(
        hitung(&d.pool, "SELECT count(*) FROM tanda_tangan_la").await,
        0
    );

    // 1. Mahasiswa.
    let r = ttd(&d, &d.ani, la, Some(true)).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ttd_mahasiswa");
    assert_eq!(r.json()["berlaku"], false);
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");
    // Mahasiswa dan Kaprodi tidak bisa mengulang atau melompat; PIC mitra diberi tahu.
    assert_eq!(ttd(&d, &d.ani, la, Some(true)).await.status, 409);
    assert_eq!(ttd(&d, &d.kaprodi_x, la, None).await.status, 409);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE n.jenis = 'la_menunggu_tanda_tangan' AND p.email = 'pic-a@uji.test'"
        )
        .await,
        1
    );

    // 2. PIC mitra. Kaprodi diberi tahu.
    let r = ttd(&d, &d.pic_a, la, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ttd_mitra");
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");
    assert_eq!(ttd(&d, &d.pic_a, la, None).await.status, 409);
    assert_eq!(ttd(&d, &d.ani, la, Some(true)).await.status, 409);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
             WHERE n.jenis = 'la_menunggu_tanda_tangan' AND p.email = 'kx@uji.test'"
        )
        .await,
        1
    );

    // 3. Kaprodi: LA Berlaku dan berkas LA Lengkap dalam satu langkah.
    let r = ttd(&d, &d.kaprodi_x, la, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "berlaku");
    assert_eq!(r.json()["berlaku"], true);
    assert_eq!(r.json()["status_berkas"], "la_lengkap");
    assert_eq!(status_la(&d.pool, la).await, "berlaku");
    assert_eq!(status_berkas(&d.pool, b).await, "la_lengkap");
    // Sesudah selesai, siapa pun yang menandatangani lagi: 409.
    for sesi in [&d.ani, &d.pic_a, &d.kaprodi_x] {
        assert_eq!(ttd(&d, sesi, la, Some(true)).await.status, 409);
    }

    // Tiga tanda tangan: urutan, peran, penandatangan, dan hash yang sama dengan isi LA.
    let baris: Vec<(i16, String, bool, bool)> = sqlx::query_as(
        "SELECT t.urutan, t.peran::text, t.persetujuan_data_pribadi, t.hash_isi = la.hash_isi
         FROM tanda_tangan_la t JOIN learning_agreement la ON la.id = t.la_id ORDER BY t.urutan",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        baris,
        [
            (1, "mahasiswa".to_string(), true, true),
            (2, "pic_mitra".to_string(), false, true),
            (3, "kaprodi".to_string(), false, true)
        ]
    );
    let r = la_json(&d, &d.ani, b).await.json();
    assert_eq!(r["terbaru"]["status"], "berlaku");
    assert_eq!(r["terbaru"]["giliran"], Value::Null);
    assert_eq!(r["terbaru"]["tanda_tangan"].as_array().unwrap().len(), 3);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion' AND aksi = 'tandatangani_la'
               AND dari_status = 'ditempatkan' AND ke_status = 'la_lengkap'"
        )
        .await,
        1
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'learning_agreement' AND aksi = 'tandatangani'"
        )
        .await,
        3
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM jejak_audit WHERE entitas = 'learning_agreement' AND aksi = 'tandatangani'"
        )
        .await,
        3
    );
}

#[sqlx::test]
async fn penandatangan_hanya_tiga_pihak_la_ini(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, pic_b) = mitra_b(&d).await;
    let ky = kaprodi_y(&d).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari(&d.pool, b).await;

    // Staf, Kepala, mahasiswa lain, PIC mitra lain, dan Kaprodi prodi lain: 403, di setiap giliran.
    for status_tujuan in ["draf", "ttd_mahasiswa", "ttd_mitra"] {
        if status_tujuan == "ttd_mahasiswa" {
            assert_eq!(ttd(&d, &d.ani, la, Some(true)).await.status, 200);
        }
        if status_tujuan == "ttd_mitra" {
            assert_eq!(ttd(&d, &d.pic_a, la, None).await.status, 200);
        }
        for sesi in [&d.staf, &d.kepala, &d.budi, &pic_b, &ky] {
            assert_eq!(
                ttd(&d, sesi, la, Some(true)).await.status,
                403,
                "{status_tujuan}"
            );
        }
        assert_eq!(status_la(&d.pool, la).await, status_tujuan);
    }
    assert_eq!(
        ttd(&d, &d.kaprodi_x, Uuid::new_v4(), None).await.status,
        404
    );
    // Status tidak pernah dikirim dari klien: bidang itu ditolak dan status LA tidak berubah.
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/la/{la}/tandatangani"),
        &d.kaprodi_x,
        Some(json!({ "status": "berlaku" })),
    )
    .await;
    assert!(r.status == 400 || r.status == 422, "{}", r.status);
    assert_eq!(status_la(&d.pool, la).await, "ttd_mitra");
}

#[sqlx::test]
async fn kegagalan_pada_tanda_tangan_terakhir_membatalkan_semuanya(pool: PgPool) {
    let d = dunia(pool).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari(&d.pool, b).await;
    assert_eq!(ttd(&d, &d.ani, la, Some(true)).await.status, 200);
    assert_eq!(ttd(&d, &d.pic_a, la, None).await.status, 200);

    sqlx::query("DELETE FROM transisi_berkas WHERE aksi = 'tandatangani_la'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = ttd(&d, &d.kaprodi_x, la, None).await;
    assert_eq!(r.status, 409, "{:?}", r.json());

    assert_eq!(status_la(&d.pool, la).await, "ttd_mitra");
    assert_eq!(
        hitung(&d.pool, "SELECT count(*) FROM tanda_tangan_la").await,
        2
    );
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'learning_agreement' AND ke_status = 'berlaku'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn penempatan_ditutup_menolak_tanda_tangan(pool: PgPool) {
    let d = dunia(pool).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari(&d.pool, b).await;
    sqlx::query(
        "UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE berkas_id = $1",
    )
    .bind(b)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = ttd(&d, &d.ani, la, Some(true)).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(status_la(&d.pool, la).await, "draf");
}

#[sqlx::test]
async fn basis_data_menjaga_urutan_isi_dan_tanda_tangan_la(pool: PgPool) {
    let d = dunia(pool).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari(&d.pool, b).await;
    let ani = id_pengguna(&d.pool, "ani@uji.test").await;
    let pic = id_pengguna(&d.pool, "pic-a@uji.test").await;
    let masuk = |urutan: i16, peran: &'static str, orang: Uuid, setuju: bool, hash_benar: bool| {
        let pool = d.pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi, persetujuan_lokasi)
                 SELECT id, $2, $3, $4::peran, CASE WHEN $6 THEN hash_isi ELSE sha256('lain'::bytea) END, $5, $5
                 FROM learning_agreement WHERE id = $1",
            )
            .bind(la)
            .bind(urutan)
            .bind(orang)
            .bind(peran)
            .bind(setuju)
            .bind(hash_benar)
            .execute(&pool)
            .await
        }
    };
    // Di luar urutan, tanpa persetujuan, hash salah, atau peran tidak cocok dengan urutan: ditolak basis data.
    assert!(masuk(2, "pic_mitra", pic, false, true).await.is_err());
    assert!(masuk(3, "kaprodi", pic, false, true).await.is_err());
    assert!(masuk(1, "mahasiswa", ani, false, true).await.is_err());
    assert!(masuk(1, "mahasiswa", ani, true, false).await.is_err());
    assert!(masuk(1, "pic_mitra", ani, true, true).await.is_err());
    assert!(masuk(1, "mahasiswa", ani, true, true).await.is_ok());

    // Status tidak boleh melompat atau berubah tanpa tanda tangannya; isi LA beku.
    let ubah = |sql: &'static str| {
        let pool = d.pool.clone();
        async move { sqlx::query(sql).bind(la).execute(&pool).await }
    };
    assert!(ubah(
        "UPDATE learning_agreement SET status = 'berlaku', berlaku_pada = now() WHERE id = $1"
    )
    .await
    .is_err());
    assert!(
        ubah("UPDATE learning_agreement SET status = 'ttd_mitra' WHERE id = $1")
            .await
            .is_err()
    );
    assert!(
        ubah("UPDATE learning_agreement SET isi = 'diubah diam-diam' WHERE id = $1")
            .await
            .is_err()
    );
    assert!(
        ubah("UPDATE learning_agreement SET status = 'ttd_mahasiswa' WHERE id = $1")
            .await
            .is_ok()
    );
    // Tanda tangan urutan 3 sebelum urutan 2, dan perubahan atau penghapusan tanda tangan: ditolak.
    assert!(masuk(3, "kaprodi", pic, false, true).await.is_err());
    assert!(
        ubah("UPDATE tanda_tangan_la SET persetujuan_data_pribadi = false WHERE la_id = $1")
            .await
            .is_err()
    );
    assert!(ubah("DELETE FROM tanda_tangan_la WHERE la_id = $1")
        .await
        .is_err());
    // Hanya satu LA yang berjalan per penempatan.
    let kedua = sqlx::query(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah, alasan_amandemen)
         SELECT penempatan_id, 2, 'isi', sha256('isi'::bytea), '[]', '[]', 'uji' FROM learning_agreement WHERE id = $1",
    )
    .bind(la)
    .execute(&d.pool)
    .await;
    assert!(kedua.is_err());
}

#[sqlx::test]
async fn amandemen_versi_baru_menempuh_urutan_sama_dan_arsip_saat_berlaku(pool: PgPool) {
    let d = dunia(pool).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let v1 = la_dari(&d.pool, b).await;
    let url = format!("/api/berkas/{b}/la/amandemen");
    let ajukan = |sesi: &Sesi, alasan: &str| {
        let pool = d.pool.clone();
        let url = url.clone();
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        let alasan = alasan.to_string();
        async move {
            panggil(
                &pool,
                "POST",
                &url,
                &sesi,
                Some(json!({ "alasan": alasan })),
            )
            .await
        }
    };

    // Belum LA Lengkap: urutan salah (409).
    assert_eq!(ajukan(&d.staf, "Ganti mentor").await.status, 409);
    tandatangani_semua(&d, &d.ani, v1).await;

    // Peran lain 403; alasan kosong 422.
    for sesi in [&d.kepala, &d.kaprodi_x, &d.pic_a, &d.ani] {
        assert_eq!(ajukan(sesi, "Ganti mentor").await.status, 403);
    }
    assert_eq!(ajukan(&d.staf, "   ").await.status, 422);
    assert_eq!(
        hitung(&d.pool, "SELECT count(*) FROM learning_agreement").await,
        1
    );

    // Staf membuat versi 2: Draf, versi 1 tetap Berlaku, berkas tetap LA Lengkap.
    let r = ajukan(&d.staf, "Ganti mentor").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["versi"], 2);
    assert_eq!(r.json()["status"], "draf");
    let v2 = la_dari(&d.pool, b).await;
    assert_ne!(v1, v2);
    assert_eq!(status_la(&d.pool, v1).await, "berlaku");
    assert_eq!(status_berkas(&d.pool, b).await, "la_lengkap");
    let alasan: Option<String> =
        sqlx::query_scalar("SELECT alasan_amandemen FROM learning_agreement WHERE id = $1")
            .bind(v2)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(alasan.as_deref(), Some("Ganti mentor"));
    // Amandemen kedua saat yang pertama berjalan: 409. Tampilan menunjukkan kedua versi.
    assert_eq!(ajukan(&d.staf, "Lagi").await.status, 409);
    let j = la_json(&d, &d.ani, b).await.json();
    assert_eq!(j["terbaru"]["versi"], 2);
    assert_eq!(j["terbaru"]["giliran"], "mahasiswa");
    let versi: Vec<(i64, String)> = j["versi"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["versi"].as_i64().unwrap(),
                v["status"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(versi, [(2, "draf".to_string()), (1, "berlaku".to_string())]);

    // Urutan yang sama dari awal: Kaprodi lebih dulu 409; sesudah tiga tanda tangan, v2 Berlaku dan v1 diarsipkan.
    assert_eq!(ttd(&d, &d.kaprodi_x, v2, None).await.status, 409);
    assert_eq!(ttd(&d, &d.ani, v2, Some(true)).await.status, 200);
    assert_eq!(ttd(&d, &d.pic_a, v2, None).await.status, 200);
    assert_eq!(
        status_la(&d.pool, v1).await,
        "berlaku",
        "versi lama baru diarsipkan saat versi baru Berlaku"
    );
    let r = ttd(&d, &d.kaprodi_x, v2, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status_berkas"], "la_lengkap");
    assert_eq!(status_la(&d.pool, v2).await, "berlaku");
    assert_eq!(status_la(&d.pool, v1).await, "diarsipkan");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'learning_agreement' AND aksi = 'arsipkan'
               AND pelaku_id IS NULL"
        )
        .await,
        1
    );
    // Berkas tidak berputar ulang: hanya satu transisi ke la_lengkap.
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion' AND ke_status = 'la_lengkap'"
        )
        .await,
        1
    );
    // Amandemen berikutnya dimungkinkan lagi (versi 3).
    assert_eq!(ajukan(&d.staf, "Ubah jadwal").await.json()["versi"], 3);
}

#[sqlx::test]
async fn la_hanya_dilihat_pihak_yang_berkepentingan(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, pic_b) = mitra_b(&d).await;
    let ky = kaprodi_y(&d).await;

    // Berkas yang belum ditempatkan: belum ada LA.
    let belum = berkas_ani(&d, "matching").await;
    let j = la_json(&d, &d.staf, belum).await.json();
    assert_eq!(j["ada"], false);
    sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
        .bind(belum)
        .execute(&d.pool)
        .await
        .unwrap();

    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    for sesi in [&d.ani, &d.pic_a, &d.kaprodi_x, &d.staf, &d.kepala] {
        let r = la_json(&d, sesi, b).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        assert_eq!(r.json()["ada"], true);
    }
    for sesi in [&d.budi, &pic_b, &ky] {
        assert_eq!(la_json(&d, sesi, b).await.status, 403);
    }
    assert_eq!(la_json(&d, &d.staf, Uuid::new_v4()).await.status, 404);
}

// ============================================================ pindah tempat (irisan E, fungsi domain)

use immersion_backend::{
    auth::{middleware::muat_peran, pengguna::TipeAkun, Pengguna},
    error::GalatApi,
    konteks::{KonteksPermintaan, Pelaku},
    modules::matching::pindah::{pindah_tempat, HasilPindah},
};

/// Pengguna dengan satu peran, tersimpan di basis data (riwayat dan audit memakai id-nya).
async fn pelaku(d: &Dunia, email: &str, peran: &str, prodi: Option<Uuid>) -> Pengguna {
    let (id, _) = pengguna_dengan_sesi(&d.pool, email, "kampus", &[(peran, prodi, None)]).await;
    Pengguna {
        id,
        nama: email.into(),
        email: email.into(),
        tipe: TipeAkun::Kampus,
        sesi_id: Uuid::new_v4(),
        peran: muat_peran(&d.pool, id).await.unwrap(),
    }
}

async fn pindah(
    d: &Dunia,
    p: &Pengguna,
    kondisi: &str,
    berkas: Uuid,
    alasan: &str,
) -> Result<HasilPindah, GalatApi> {
    let konteks = KonteksPermintaan {
        id_permintaan: "tes-pindah".into(),
        ip: None,
        pelaku: Some(Pelaku { pengguna_id: p.id }),
    };
    pindah_tempat(&d.pool, &konteks, p, kondisi, berkas, alasan).await
}

fn kode(e: &GalatApi) -> u16 {
    e.status().as_u16()
}

async fn prodi_x(pool: &PgPool) -> Uuid {
    sqlx::query_scalar("SELECT id FROM prodi WHERE kode = 'X'")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn status_penempatan(pool: &PgPool, berkas: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT status::text FROM penempatan WHERE berkas_id = $1 ORDER BY dibuat_pada, id",
    )
    .bind(berkas)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn status_lowongan(pool: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM lowongan WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn pemilik_kasus_menutup_penempatan_dari_tiga_status_dan_berkas_kembali_matching(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let (cici, sesi_cici) = mahasiswa_baru(&d, "cici@uji.test", "C1").await;
    let px = prodi_x(&d.pool).await;
    let kaprodi = pelaku(&d, "kp@uji.test", "kaprodi", Some(px)).await;
    let kemahasiswaan = pelaku(&d, "kem@uji.test", "biro_kemahasiswaan", None).await;
    let kerja_sama = pelaku(&d, "bks@uji.test", "biro_kerja_sama", None).await;

    // (mahasiswa, status awal, jenis kasus, pemilik aksi, peran di riwayat)
    let budi_id = id_pengguna(&d.pool, "budi@uji.test").await;
    let skenario: [(Uuid, &str, &str, &Pengguna, &str); 3] = [
        (
            d.ani_id,
            "ditempatkan",
            "kasus_akademik",
            &kaprodi,
            "kaprodi",
        ),
        (
            budi_id,
            "la_lengkap",
            "kasus_nonakademik",
            &kemahasiswaan,
            "biro_kemahasiswaan",
        ),
        (
            cici,
            "intervensi",
            "kasus_mitra",
            &kerja_sama,
            "biro_kerja_sama",
        ),
    ];
    for (mhs, awal, kondisi, pemilik, peran) in skenario {
        let b = ditempatkan(&d, mhs, d.l_data).await;
        let la = la_dari_penempatan(&d.pool, b).await;
        match awal {
            "la_lengkap" | "intervensi" => {
                let sesi = if mhs == budi_id { &d.budi } else { &sesi_cici };
                tandatangani_semua(&d, sesi, la).await;
            }
            _ => {}
        }
        if awal == "intervensi" {
            for s in ["berjalan", "intervensi"] {
                sqlx::query(&format!(
                    "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
                ))
                .bind(b)
                .execute(&d.pool)
                .await
                .unwrap();
            }
        }
        assert_eq!(status_berkas(&d.pool, b).await, awal);
        let notif_sebelum = hitung(
            &d.pool,
            "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'penempatan_ditutup'",
        )
        .await;

        let h = pindah(&d, pemilik, kondisi, b, "Penempatan tidak berjalan baik")
            .await
            .unwrap_or_else(|e| panic!("{awal}/{kondisi}: {e:?}"));
        assert_eq!(h.status_berkas, "matching");
        assert!(!h.lowongan_dibuka_kembali, "kuota 2 tidak pernah penuh");

        // Berkas kembali Matching; penempatan ditutup dengan alasan; kandidat dibatalkan; LA berlaku diarsipkan.
        assert_eq!(status_berkas(&d.pool, b).await, "matching");
        let (st, alasan, waktu): (String, Option<String>, bool) = sqlx::query_as(
            "SELECT status::text, alasan_tutup, ditutup_pada IS NOT NULL FROM penempatan WHERE id = $1",
        )
        .bind(h.penempatan_id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
        assert_eq!(st, "ditutup");
        assert_eq!(alasan.as_deref(), Some("Penempatan tidak berjalan baik"));
        assert!(waktu);
        let k = kandidat_id(&d.pool, b, d.l_data).await;
        assert_eq!(status_kandidat(&d.pool, k).await, "dibatalkan");
        let la_status = status_la(&d.pool, la).await;
        match awal {
            "ditempatkan" => assert_eq!(la_status, "draf", "LA yang belum selesai dibiarkan"),
            _ => assert_eq!(la_status, "diarsipkan"),
        }

        // Riwayat berkas dengan peran pemilik kasus; riwayat penempatan dan kandidat; audit; notifikasi PIC mitra.
        assert_eq!(
            hitung(
                &d.pool,
                &format!(
                    "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion' AND entitas_id = '{b}'
                       AND aksi = 'pindah_tempat' AND ke_status = 'matching' AND peran = '{peran}'
                       AND alasan = 'Penempatan tidak berjalan baik'"
                )
            )
            .await,
            1,
            "{awal}"
        );
        assert_eq!(
            hitung(
                &d.pool,
                &format!(
                    "SELECT count(*) FROM riwayat_status WHERE entitas = 'penempatan' AND entitas_id = '{}'
                       AND aksi = 'tutup' AND dari_status = 'aktif' AND ke_status = 'ditutup'",
                    h.penempatan_id
                )
            )
            .await,
            1
        );
        assert_eq!(
            hitung(
                &d.pool,
                &format!(
                    "SELECT count(*) FROM riwayat_status WHERE entitas = 'kandidat' AND entitas_id = '{k}'
                       AND aksi = 'batalkan' AND ke_status = 'dibatalkan'"
                )
            )
            .await,
            1
        );
        assert_eq!(
            hitung(
                &d.pool,
                &format!(
                    "SELECT count(*) FROM jejak_audit WHERE entitas = 'penempatan' AND entitas_id = '{}' AND aksi = 'tutup'",
                    h.penempatan_id
                )
            )
            .await,
            1
        );
        assert_eq!(
            hitung(
                &d.pool,
                "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'penempatan_ditutup'"
            )
            .await,
            notif_sebelum + 1
        );
        assert_eq!(status_lowongan(&d.pool, d.l_data).await, "dipublikasikan");
    }
}

/// LA dari penempatan aktif berkas ini (versi terbaru).
async fn la_dari_penempatan(pool: &PgPool, berkas: Uuid) -> Uuid {
    sqlx::query_scalar(
        "SELECT la.id FROM learning_agreement la JOIN penempatan p ON p.id = la.penempatan_id
         WHERE p.berkas_id = $1 AND p.status = 'aktif' ORDER BY la.versi DESC LIMIT 1",
    )
    .bind(berkas)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn pindah_tempat_menolak_peran_salah_urutan_salah_dan_alasan_kosong(pool: PgPool) {
    let d = dunia(pool).await;
    let px = prodi_x(&d.pool).await;
    let kaprodi = pelaku(&d, "kp@uji.test", "kaprodi", Some(px)).await;
    let kerja_sama = pelaku(&d, "bks@uji.test", "biro_kerja_sama", None).await;
    let staf = pelaku(&d, "stf@uji.test", "staf_biro_immersion", None).await;
    let kepala = pelaku(&d, "kpl@uji.test", "kepala_biro_immersion", None).await;
    let mhs = pelaku(&d, "mhs@uji.test", "mahasiswa", None).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;

    // Peran tidak sesuai jenis kasus: 403 (Kaprodi bukan pemilik kasus mitra, dan sebaliknya).
    for (p, kondisi) in [
        (&kaprodi, "kasus_mitra"),
        (&kaprodi, "kasus_nonakademik"),
        (&kerja_sama, "kasus_akademik"),
        (&staf, "kasus_akademik"),
        (&kepala, "kasus_mitra"),
        (&mhs, "kasus_nonakademik"),
    ] {
        let e = pindah(&d, p, kondisi, b, "alasan").await.unwrap_err();
        assert_eq!(kode(&e), 403, "{} {kondisi}", p.email);
    }
    // Jenis kasus yang tidak dikenal: ditolak, bukan dijalankan.
    let e = pindah(&d, &kaprodi, "kasus_lain", b, "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 409);
    // Alasan kosong: 422.
    for alasan in ["", "   "] {
        let e = pindah(&d, &kaprodi, "kasus_akademik", b, alasan)
            .await
            .unwrap_err();
        assert_eq!(kode(&e), 422);
    }
    // Berkas tidak ada: 404.
    let e = pindah(&d, &kaprodi, "kasus_akademik", Uuid::new_v4(), "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 404);

    // Tidak ada yang berubah selama semua penolakan itu.
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");
    assert_eq!(status_penempatan(&d.pool, b).await, ["aktif"]);
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE aksi IN ('pindah_tempat', 'tutup', 'batalkan')"
        )
        .await,
        0
    );

    // Berkas yang belum atau tidak lagi punya penempatan: urutan salah, 409.
    let matching = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "matching").await;
    let e = pindah(&d, &kaprodi, "kasus_akademik", matching, "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 409);
    sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
        .bind(matching)
        .execute(&d.pool)
        .await
        .unwrap();
    let eligible = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "eligible").await;
    let e = pindah(&d, &kaprodi, "kasus_akademik", eligible, "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 409);
    sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
        .bind(eligible)
        .execute(&d.pool)
        .await
        .unwrap();
    let diterima = diterima_mitra(&d, id_pengguna(&d.pool, "budi@uji.test").await, d.l_data).await;
    let e = pindah(&d, &kaprodi, "kasus_akademik", diterima, "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 409);

    // Setelah ditutup sekali, menutup lagi: 409 (berkas sudah Matching).
    pindah(&d, &kaprodi, "kasus_akademik", b, "alasan")
        .await
        .unwrap();
    let e = pindah(&d, &kaprodi, "kasus_akademik", b, "alasan")
        .await
        .unwrap_err();
    assert_eq!(kode(&e), 409);
}

#[sqlx::test]
async fn slot_terlepas_membuka_lowongan_penuh_kecuali_ditutup_atau_pks_berakhir(pool: PgPool) {
    let d = dunia(pool).await;
    let px = prodi_x(&d.pool).await;
    let kaprodi = pelaku(&d, "kp@uji.test", "kaprodi", Some(px)).await;
    sqlx::query("UPDATE lowongan SET kuota = 1 WHERE id IN ($1, $2)")
        .bind(d.l_data)
        .bind(d.l_desain)
        .execute(&d.pool)
        .await
        .unwrap();

    // Penuh lalu terlepas: kembali Dipublikasikan, sebagai tindakan sistem, dan bisa dipilih mahasiswa lagi.
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    assert_eq!(status_lowongan(&d.pool, d.l_data).await, "penuh");
    let h = pindah(&d, &kaprodi, "kasus_akademik", b, "Pindah")
        .await
        .unwrap();
    assert!(h.lowongan_dibuka_kembali);
    assert_eq!(status_lowongan(&d.pool, d.l_data).await, "dipublikasikan");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'lowongan' AND aksi = 'buka_kembali'
               AND dari_status = 'penuh' AND ke_status = 'dipublikasikan' AND pelaku_id IS NULL"
        )
        .await,
        1
    );
    let b_eligible =
        berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "eligible").await;
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/berkas/{b_eligible}/preferensi"),
        &d.budi,
        None,
    )
    .await;
    assert!(judul_daftar(&r.json(), "tersedia").contains(&"Analis Data".to_string()));
    sqlx::query("DELETE FROM berkas_immersion WHERE id = $1")
        .bind(b_eligible)
        .execute(&d.pool)
        .await
        .unwrap();

    // Lowongan yang sudah ditutup tetap ditutup.
    let (cici, _) = mahasiswa_baru(&d, "cici@uji.test", "C1").await;
    let b2 = ditempatkan(&d, cici, d.l_data).await;
    sqlx::query("UPDATE lowongan SET status = 'ditutup' WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    let h = pindah(&d, &kaprodi, "kasus_akademik", b2, "Pindah lagi")
        .await
        .unwrap();
    assert!(!h.lowongan_dibuka_kembali);
    assert_eq!(status_lowongan(&d.pool, d.l_data).await, "ditutup");

    // PKS mitra sudah berakhir: lowongan Penuh tidak dipublikasikan ulang (trigger PKS), tetapi pindah tetap berhasil.
    let budi = id_pengguna(&d.pool, "budi@uji.test").await;
    let b3 = ditempatkan(&d, budi, d.l_desain).await;
    assert_eq!(status_lowongan(&d.pool, d.l_desain).await, "penuh");
    sqlx::query("UPDATE pks SET tanggal_berakhir = current_date - 1")
        .execute(&d.pool)
        .await
        .unwrap();
    let h = pindah(&d, &kaprodi, "kasus_akademik", b3, "Pindah ketiga")
        .await
        .unwrap();
    assert!(!h.lowongan_dibuka_kembali);
    assert_eq!(status_lowongan(&d.pool, d.l_desain).await, "penuh");
    assert_eq!(status_berkas(&d.pool, b3).await, "matching");
}

#[sqlx::test]
async fn berkas_bisa_ditempatkan_lagi_di_lowongan_yang_sama_dan_menandatangani_la_baru(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let px = prodi_x(&d.pool).await;
    let kaprodi = pelaku(&d, "kp@uji.test", "kaprodi", Some(px)).await;
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la_lama = la_dari_penempatan(&d.pool, b).await;
    tandatangani_semua(&d, &d.ani, la_lama).await;
    assert_eq!(status_berkas(&d.pool, b).await, "la_lengkap");

    pindah(&d, &kaprodi, "kasus_akademik", b, "Tidak cocok")
        .await
        .unwrap();
    assert_eq!(status_berkas(&d.pool, b).await, "matching");

    // Melewati lagi shortlist, keputusan mitra, catatan CPL, dan penetapan, di lowongan yang sama.
    assert_eq!(shortlist(&d, &d.staf, b, &[d.l_data]).await.status, 200);
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    assert_eq!(status_kandidat(&d.pool, k).await, "diajukan");
    assert_eq!(keputusan(&d, &d.pic_a, k, "terima", None).await.status, 200);
    // Catatan CPL lama tidak dihitung; Kaprodi harus mencatat lagi untuk kandidat yang baru.
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 422);
    assert_eq!(catat_cpl(&d, &d.kaprodi_x, b, true, None).await.status, 200);
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(status_berkas(&d.pool, b).await, "ditempatkan");

    // Tepat satu penempatan aktif; yang lama tetap ditutup. LA baru versi 1 untuk penempatan baru.
    assert_eq!(status_penempatan(&d.pool, b).await, ["ditutup", "aktif"]);
    let la_baru = la_dari_penempatan(&d.pool, b).await;
    assert_ne!(la_lama, la_baru);
    assert_eq!(status_la(&d.pool, la_baru).await, "draf");
    assert_eq!(status_la(&d.pool, la_lama).await, "diarsipkan");
    let j = la_json(&d, &d.ani, b).await.json();
    assert_eq!(j["terbaru"]["id"], la_baru.to_string());
    assert_eq!(j["terbaru"]["versi"], 1);

    // Urutan tanda tangan sama seperti berkas lain; selesai, berkas LA Lengkap lagi.
    assert_eq!(ttd(&d, &d.kaprodi_x, la_baru, None).await.status, 409);
    tandatangani_semua(&d, &d.ani, la_baru).await;
    assert_eq!(status_berkas(&d.pool, b).await, "la_lengkap");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE entitas = 'berkas_immersion' AND ke_status = 'la_lengkap'"
        )
        .await,
        2
    );
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM penempatan WHERE status = 'aktif'"
        )
        .await,
        1
    );
}

#[sqlx::test]
async fn kegagalan_di_tengah_pindah_tempat_membatalkan_semuanya(pool: PgPool) {
    let d = dunia(pool).await;
    let px = prodi_x(&d.pool).await;
    let kaprodi = pelaku(&d, "kp@uji.test", "kaprodi", Some(px)).await;
    sqlx::query("UPDATE lowongan SET kuota = 1 WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let la = la_dari_penempatan(&d.pool, b).await;
    tandatangani_semua(&d, &d.ani, la).await;

    // Langkah terakhir (membatalkan kandidat) dipaksa gagal, sesudah status berkas, penempatan, dan LA berubah.
    sqlx::query(
        "CREATE FUNCTION gagal_uji() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'gagal uji'; END $$",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TRIGGER a_gagal_uji BEFORE UPDATE ON kandidat FOR EACH ROW EXECUTE FUNCTION gagal_uji()",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    assert!(pindah(&d, &kaprodi, "kasus_akademik", b, "Pindah")
        .await
        .is_err());

    assert_eq!(status_berkas(&d.pool, b).await, "la_lengkap");
    assert_eq!(status_penempatan(&d.pool, b).await, ["aktif"]);
    assert_eq!(status_la(&d.pool, la).await, "berlaku");
    assert_eq!(status_lowongan(&d.pool, d.l_data).await, "penuh");
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    assert_eq!(status_kandidat(&d.pool, k).await, "diterima");
    assert_eq!(
        hitung(
            &d.pool,
            "SELECT count(*) FROM riwayat_status WHERE aksi IN ('pindah_tempat', 'tutup', 'batalkan', 'buka_kembali')"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn basis_data_hanya_mengizinkan_diterima_menjadi_dibatalkan(pool: PgPool) {
    let d = dunia(pool).await;
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    let k = kandidat_id(&d.pool, b, d.l_data).await;
    let ubah = |sql: &'static str| {
        let pool = d.pool.clone();
        async move { sqlx::query(sql).bind(k).execute(&pool).await }
    };
    // Keputusan lain atas kandidat yang diterima tetap dilarang.
    for sql in [
        "UPDATE kandidat SET status = 'ditolak' WHERE id = $1",
        "UPDATE kandidat SET status = 'ditarik' WHERE id = $1",
        "UPDATE kandidat SET status = 'diajukan', diputuskan_pada = NULL WHERE id = $1",
        "UPDATE kandidat SET status = 'dibatalkan', diputuskan_pada = now() - interval '1 day' WHERE id = $1",
        "UPDATE kandidat SET alasan = 'ubah diam-diam' WHERE id = $1",
    ] {
        assert!(ubah(sql).await.is_err(), "{sql}");
    }
    assert!(
        ubah("UPDATE kandidat SET status = 'dibatalkan', alasan = 'Pindah' WHERE id = $1")
            .await
            .is_ok()
    );
    // Yang sudah dibatalkan final, dan yang pernah ditolak tidak bisa dibatalkan.
    assert!(
        ubah("UPDATE kandidat SET status = 'diterima' WHERE id = $1")
            .await
            .is_err()
    );
    assert!(ubah("UPDATE kandidat SET alasan = 'lagi' WHERE id = $1")
        .await
        .is_err());
    // Berkas boleh punya kandidat diterima baru setelah yang lama dibatalkan (indeks satu-diterima).
    sqlx::query(
        "INSERT INTO kandidat (berkas_id, lowongan_id, program_id, diajukan_oleh)
         SELECT $1, $2, program_id, (SELECT id FROM pengguna WHERE email = 'staf@uji.test') FROM berkas_immersion WHERE id = $1",
    )
    .bind(b)
    .bind(d.l_desain)
    .execute(&d.pool)
    .await
    .unwrap();
    let baru = kandidat_id(&d.pool, b, d.l_desain).await;
    assert!(sqlx::query(
        "UPDATE kandidat SET status = 'diterima', diputuskan_pada = now() WHERE id = $1"
    )
    .bind(baru)
    .execute(&d.pool)
    .await
    .is_ok());
}

// ============================================================ antrean per tahap (irisan F)

async fn antrean(d: &Dunia, sesi: &Sesi, tahap: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/matching/berkas?tahap={tahap}"),
        sesi,
        None,
    )
    .await
}

fn ids(j: &Value) -> Vec<String> {
    j["berkas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn antrean_tahap_hanya_untuk_peran_yang_berhak_dan_tersaring_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, pic_b) = mitra_b(&d).await;
    let ky = kaprodi_y(&d).await;

    // Bawaan tetap shortlist: berkas Matching, hanya Staf dan Kepala (perilaku lama tidak berubah).
    let m = berkas_untuk(&d, id_pengguna(&d.pool, "budi@uji.test").await, "matching").await;
    let r = panggil(&d.pool, "GET", "/api/matching/berkas", &d.staf, None).await;
    assert_eq!(ids(&r.json()), [m.to_string()]);
    for sesi in [&d.kaprodi_x, &d.pic_a, &d.ani] {
        assert_eq!(antrean(&d, sesi, "shortlist").await.status, 403);
    }
    // Tahap tidak dikenal ditolak.
    let r = antrean(&d, &d.staf, "lain").await;
    assert!(r.status == 400 || r.status == 422, "{}", r.status);

    // Tahap penetapan: berkas Diterima Mitra dengan lowongan, mitra, dan status catatan CPL.
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    for sesi in [&d.staf, &d.kepala, &d.kaprodi_x] {
        let r = antrean(&d, sesi, "penetapan").await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        let j = r.json();
        assert_eq!(ids(&j), [b.to_string()]);
        assert_eq!(j["berkas"][0]["lowongan"], "Analis Data");
        assert_eq!(j["berkas"][0]["mitra"], "PT Alfa");
        assert_eq!(j["berkas"][0]["catatan_cpl"], Value::Null);
        assert_eq!(j["total"], 1);
    }
    // Kaprodi prodi lain tidak melihat berkas ini; PIC dan mahasiswa tidak berhak.
    assert_eq!(ids(&antrean(&d, &ky, "penetapan").await.json()).len(), 0);
    for sesi in [&d.pic_a, &d.ani] {
        assert_eq!(antrean(&d, sesi, "penetapan").await.status, 403);
    }
    catat_cpl(&d, &d.kaprodi_x, b, false, Some("Tidak relevan")).await;
    let j = antrean(&d, &d.kepala, "penetapan").await.json();
    assert_eq!(j["berkas"][0]["catatan_cpl"], false);
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;
    let j = antrean(&d, &d.kepala, "penetapan").await.json();
    assert_eq!(j["berkas"][0]["catatan_cpl"], true);
    // Pencarian bekerja.
    let r = panggil(
        &d.pool,
        "GET",
        "/api/matching/berkas?tahap=penetapan&cari=tidak-ada",
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 0);

    // Tahap LA: berkas Ditempatkan, dengan status LA dan peran yang berikutnya menandatangani.
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 200);
    assert_eq!(
        ids(&antrean(&d, &d.kepala, "penetapan").await.json()).len(),
        0,
        "yang sudah ditetapkan keluar dari tahap penetapan"
    );
    for sesi in [&d.staf, &d.kepala, &d.kaprodi_x, &d.pic_a] {
        let r = antrean(&d, sesi, "la").await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        let j = r.json();
        assert_eq!(ids(&j), [b.to_string()]);
        assert_eq!(j["berkas"][0]["la_status"], "draf");
        assert_eq!(j["berkas"][0]["la_giliran"], "mahasiswa");
        assert_eq!(j["berkas"][0]["mitra"], "PT Alfa");
    }
    // PIC mitra lain dan Kaprodi prodi lain tidak melihatnya; mahasiswa tidak berhak.
    for sesi in [&pic_b, &ky] {
        assert_eq!(ids(&antrean(&d, sesi, "la").await.json()).len(), 0);
    }
    assert_eq!(antrean(&d, &d.ani, "la").await.status, 403);
    // PIC mitra tidak boleh membuka tahap penetapan atau shortlist (tidak ada urusannya dengan CPL).
    assert_eq!(antrean(&d, &pic_b, "penetapan").await.status, 403);

    // Giliran berpindah sesuai tanda tangan; setelah selesai berkas keluar dari antrean.
    let la = la_dari(&d.pool, b).await;
    assert_eq!(ttd(&d, &d.ani, la, Some(true)).await.status, 200);
    let j = antrean(&d, &d.pic_a, "la").await.json();
    assert_eq!(j["berkas"][0]["la_giliran"], "pic_mitra");
    assert_eq!(ttd(&d, &d.pic_a, la, None).await.status, 200);
    let j = antrean(&d, &d.kaprodi_x, "la").await.json();
    assert_eq!(j["berkas"][0]["la_giliran"], "kaprodi");
    assert_eq!(ttd(&d, &d.kaprodi_x, la, None).await.status, 200);
    assert_eq!(
        antrean(&d, &d.kaprodi_x, "la").await.json()["total"],
        0,
        "LA lengkap tanpa amandemen tidak menunggu siapa pun"
    );

    // Amandemen berjalan membuat berkas La Lengkap muncul lagi.
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{b}/la/amandemen"),
        &d.staf,
        Some(json!({ "alasan": "Ganti mentor" })),
    )
    .await;
    assert_eq!(r.status, 200);
    let j = antrean(&d, &d.pic_a, "la").await.json();
    assert_eq!(ids(&j), [b.to_string()]);
    assert_eq!(j["berkas"][0]["la_status"], "draf");
    assert_eq!(j["berkas"][0]["la_giliran"], "mahasiswa");
}

#[sqlx::test]
async fn la_menyalin_jadwal_kerja_lowongan_dan_amandemen_memakai_jadwal_terkini(pool: PgPool) {
    let d = dunia(pool).await;
    let jadwal_awal = json!([{ "hari": 1, "mulai": "08:00", "selesai": "17:00" }]);
    sqlx::query("UPDATE lowongan SET jadwal_kerja = $2 WHERE id = $1")
        .bind(d.l_data)
        .bind(&jadwal_awal)
        .execute(&d.pool)
        .await
        .unwrap();
    let b = ditempatkan(&d, d.ani_id, d.l_data).await;
    let v1 = la_dari(&d.pool, b).await;
    let dari_la = |id: Uuid| {
        let pool = d.pool.clone();
        async move {
            sqlx::query_scalar::<_, Option<serde_json::Value>>(
                "SELECT jadwal_kerja FROM learning_agreement WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    // LA pertama menyalin jadwal lowongan saat dibuat.
    assert_eq!(dari_la(v1).await, Some(jadwal_awal.clone()));

    // Jadwal lowongan berubah: LA yang sudah ada tetap (beku); amandemen membawa jadwal terkini.
    let jadwal_baru = json!([{ "hari": 3, "mulai": "09:00", "selesai": "16:00" }]);
    sqlx::query("UPDATE lowongan SET jadwal_kerja = $2 WHERE id = $1")
        .bind(d.l_data)
        .bind(&jadwal_baru)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(dari_la(v1).await, Some(jadwal_awal));
    tandatangani_semua(&d, &d.ani, v1).await;
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{b}/la/amandemen"),
        &d.staf,
        Some(json!({ "alasan": "Jadwal kerja berubah" })),
    )
    .await;
    assert!(r.status == 200 || r.status == 201, "{:?}", r.json());
    let v2 = la_dari(&d.pool, b).await;
    assert_ne!(v1, v2);
    assert_eq!(dari_la(v2).await, Some(jadwal_baru));
}

#[sqlx::test]
async fn penetapan_ditolak_409_bila_lowongan_belum_punya_mentor_aktif(pool: PgPool) {
    let d = dunia(pool).await;
    let b = diterima_mitra(&d, d.ani_id, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, b, true, None).await;
    let mentor: Uuid = sqlx::query_scalar("SELECT mentor_id FROM lowongan WHERE id = $1")
        .bind(d.l_data)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let jumlah_penempatan = "SELECT count(*) FROM penempatan";

    // Tanpa Mentor sama sekali.
    sqlx::query("UPDATE lowongan SET mentor_id = NULL WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(
        pesan.contains("belum punya Mentor aktif") && pesan.contains("PIC mitra"),
        "{pesan}"
    );

    // Mentor yang perannya sudah berakhir juga tidak dihitung.
    sqlx::query("UPDATE lowongan SET mentor_id = $2 WHERE id = $1")
        .bind(d.l_data)
        .bind(mentor)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE peran_pengguna SET berlaku_mulai = now() - interval '2 days', berlaku_sampai = now() - interval '1 day' WHERE pengguna_id = $1")
        .bind(mentor)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(tetapkan(&d, &d.kepala, b).await.status, 409);
    assert_eq!(hitung(&d.pool, jumlah_penempatan).await, 0);
    assert_eq!(status_berkas(&d.pool, b).await, "diterima_mitra");

    sqlx::query("UPDATE peran_pengguna SET berlaku_sampai = NULL WHERE pengguna_id = $1")
        .bind(mentor)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = tetapkan(&d, &d.kepala, b).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
}

// ======================================================= bursa lowongan

async fn bursa(d: &Dunia, s: &Sesi, kueri: &str) -> Value {
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/lowongan/bursa{kueri}"),
        s,
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()
}

fn judul_bursa(j: &Value) -> Vec<String> {
    j["lowongan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["judul"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn bursa_hanya_lowongan_tayang_dan_menjelaskan_kapan_bisa_dipilih(pool: PgPool) {
    let d = dunia(pool).await;
    // Budi belum mendaftar: boleh melihat semua yang tayang (bukan draf atau ditutup), belum boleh memilih.
    let j = bursa(&d, &d.budi, "").await;
    assert_eq!(
        judul_bursa(&j).into_iter().collect::<BTreeSet<_>>(),
        ["Analis Data", "Desainer Grafis", "Peneliti Data"]
            .map(String::from)
            .into()
    );
    assert!(j["berkas_id"].is_null());
    assert_eq!(j["masih_memilih"], true);
    assert!(j["lowongan"][0]["alasan_belum_bisa"]
        .as_str()
        .unwrap()
        .contains("Mulai pendaftaran"));
    assert_eq!(j["pilihan_program"].as_array().unwrap().len(), 2);
    assert_eq!(bursa(&d, &d.budi, "?bisa_dipilih=true").await["total"], 0);

    // Ani Eligible: hanya lowongan program berkasnya yang bisa dipilih.
    let berkas = berkas_ani(&d, "eligible").await;
    let j = bursa(&d, &d.ani, "").await;
    assert_eq!(j["berkas_id"], berkas.to_string());
    for l in j["lowongan"].as_array().unwrap() {
        let lain = l["judul"] == "Peneliti Data";
        assert_eq!(l["alasan_belum_bisa"].is_string(), lain, "{l}");
    }
    assert_eq!(bursa(&d, &d.ani, "?bisa_dipilih=true").await["total"], 2);

    for s in [&d.staf, &d.kepala, &d.kaprodi_x, &d.pic_a] {
        let r = panggil(&d.pool, "GET", "/api/lowongan/bursa", s, None).await;
        assert_eq!(r.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn bursa_dan_preferensi_menolak_lowongan_dengan_pks_kedaluwarsa(pool: PgPool) {
    let d = dunia(pool).await;
    let berkas = berkas_ani(&d, "eligible").await;
    // PKS lewat tanggal, tetapi pekerjaan harian belum menonaktifkan mitranya.
    sqlx::query("UPDATE pks SET tanggal_berakhir = (now() AT TIME ZONE 'Asia/Jakarta')::date - 1")
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(bursa(&d, &d.ani, "").await["total"], 0);
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/berkas/{berkas}/preferensi"),
        &d.ani,
        None,
    )
    .await;
    assert!(r.json()["tersedia"].as_array().unwrap().is_empty());
    assert_eq!(
        simpan_pilihan(&d, &d.ani, berkas, &[d.l_data]).await.status,
        422
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn bursa_mencari_menyaring_mengurutkan_dan_menghitung_sisa(pool: PgPool) {
    let d = dunia(pool).await;
    let berkas = berkas_ani(&d, "matching").await;
    sqlx::query(
        "INSERT INTO isian_berkas (berkas_id, isi) VALUES ($1, '{\"minat\": \"ilustrasi figma\"}')",
    )
    .bind(berkas)
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query("UPDATE lowongan SET uang_saku = 2500000, lokasi = 'Solo' WHERE id = $1")
        .bind(d.l_data)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE lowongan SET uang_saku = 0 WHERE id = $1")
        .bind(d.l_desain)
        .execute(&d.pool)
        .await
        .unwrap();
    for (nama, terverifikasi) in [("Gerbang", true), ("Belakang", false)] {
        sqlx::query(
            "INSERT INTO titik_absen (lowongan_id, nama, latitude, longitude, radius_m, diverifikasi_oleh, diverifikasi_pada)
             VALUES ($1, $2, -7.5, 110.8, 100, CASE WHEN $3 THEN $4::uuid END, CASE WHEN $3 THEN now() END)",
        )
        .bind(d.l_data)
        .bind(nama)
        .bind(terverifikasi)
        .bind(d.ani_id)
        .execute(&d.pool)
        .await
        .unwrap();
    }

    // Minat Ani cocok dengan desain: bawaan urut kecocokan, dan istilahnya dijelaskan.
    let j = bursa(&d, &d.ani, "").await;
    assert_eq!(j["lowongan"][0]["judul"], "Desainer Grafis");
    assert_eq!(
        j["lowongan"][0]["istilah_minat"],
        json!(["figma", "ilustrasi"])
    );
    assert_eq!(j["minat_terisi"], true);
    assert_eq!(j["pilihan_lokasi"], json!(["Jakarta", "Solo"]));

    // Uang saku tertinggi dulu, yang belum diumumkan di akhir.
    assert_eq!(
        judul_bursa(&bursa(&d, &d.ani, "?urut=uang_saku").await),
        ["Analis Data", "Desainer Grafis", "Peneliti Data"]
    );
    assert_eq!(
        judul_bursa(&bursa(&d, &d.ani, "?ada_uang_saku=true").await),
        ["Analis Data"]
    );
    let data = &bursa(&d, &d.ani, "?lokasi=Solo").await["lowongan"][0].clone();
    assert_eq!(data["uang_saku"], 2_500_000);
    // Hanya titik yang sudah diverifikasi Biro.
    assert_eq!(data["titik"].as_array().unwrap().len(), 1);
    assert_eq!(data["titik"][0]["nama"], "Gerbang");
    // Semua kata harus ada, di kolom mana pun.
    assert_eq!(
        judul_bursa(&bursa(&d, &d.ani, "?cari=alfa%20PYTHON%20analis").await),
        ["Analis Data"]
    );
    assert_eq!(bursa(&d, &d.ani, "?cari=alfa%20koki").await["total"], 0);
    let kueri = format!("?program_id={}", d.program_lain);
    assert_eq!(
        judul_bursa(&bursa(&d, &d.ani, &kueri).await),
        ["Peneliti Data"]
    );
    let hal = bursa(&d, &d.ani, "?ukuran=2&halaman=2").await;
    assert_eq!(
        (hal["total"].as_i64(), judul_bursa(&hal).len()),
        (Some(3), 1)
    );

    // Sisa kuota berkurang saat mahasiswa lain ditempatkan.
    let berkas_budi =
        diterima_mitra(&d, id_pengguna(&d.pool, "budi@uji.test").await, d.l_data).await;
    catat_cpl(&d, &d.kaprodi_x, berkas_budi, true, None).await;
    assert_eq!(tetapkan(&d, &d.kepala, berkas_budi).await.status, 200);
    let data = &bursa(&d, &d.ani, "?lokasi=Solo").await["lowongan"][0].clone();
    assert_eq!(
        (data["kuota"].as_i64(), data["sisa_kuota"].as_i64()),
        (Some(2), Some(1))
    );
    // Budi sudah ditempatkan: masih bisa melihat, tetapi tidak lagi diajak memilih.
    let b = bursa(&d, &d.budi, "").await;
    assert_eq!(b["masih_memilih"], false);
    assert!(b["lowongan"][0]["alasan_belum_bisa"]
        .as_str()
        .unwrap()
        .contains("sudah lewat"));
}
