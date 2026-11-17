//! Tes M5: preferensi, rekomendasi, shortlist, keputusan PIC, penempatan, dan Learning Agreement. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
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
    sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status)
         VALUES ($1, $2, $3, 'Deskripsi pekerjaan', $4, 2, 'Jakarta', $5::status_lowongan) RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .bind(judul)
    .bind(kompetensi)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'Fak 1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ($1, 'CPL-1', 'Mampu menerapkan analisis data dan pemrograman')")
        .bind(prodi_x)
        .execute(&pool)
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
