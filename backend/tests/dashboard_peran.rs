//! Tes M12 irisan D3: dashboard Berkas Saya, Bimbingan, Mitra, dan Keuangan. Butuh PostgreSQL.
//! Angka dihitung manual dari data uji di `dunia`.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    mhs1: Sesi,
    mhs2: Sesi,
    dosen: Sesi,
    mentor1: Sesi,
    mentor2: Sesi,
    pic1: Sesi,
    bks: Sesi,
    keuangan: Sesi,
    staf: Sesi,
    lpm: Sesi,
}

async fn jalankan(pool: &PgPool, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

#[allow(clippy::too_many_arguments)]
async fn berkas(
    pool: &PgPool,
    periode: Uuid,
    program: Uuid,
    nim: &str,
    prodi: Uuid,
    status: &str,
    pengguna: Option<Uuid>,
    dosen: Option<Uuid>,
) -> Uuid {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, $1, $2, 5, 3.5, 90, true, $3)",
    )
    .bind(nim)
    .bind(prodi)
    .bind(pengguna)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, status, dosen_pembimbing_id)
         SELECT id, $2, $3, $4::text::status_berkas, $5 FROM mahasiswa_siakad WHERE nim = $1 RETURNING id",
    )
    .bind(nim)
    .bind(periode)
    .bind(program)
    .bind(status)
    .bind(dosen)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn penempatan(pool: &PgPool, berkas: Uuid, lowongan: Uuid, mentor: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai) VALUES ($1, $2, $3, current_date - 100) RETURNING id",
    )
    .bind(berkas)
    .bind(lowongan)
    .bind(mentor)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn logbook(
    pool: &PgPool,
    berkas: Uuid,
    penempatan: Uuid,
    minggu_lalu: i32,
    status: &str,
    oleh: Uuid,
) {
    sqlx::query(
        "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai, status, diajukan_pada, pertama_diajukan_pada,
                              dikonfirmasi_pada, dikonfirmasi_oleh, divalidasi_pada, divalidasi_oleh)
         SELECT $1, $2, m, $4::text::status_logbook, now(), now(),
                CASE WHEN $4 IN ('dikonfirmasi_mentor', 'divalidasi_pembimbing') THEN now() END,
                CASE WHEN $4 IN ('dikonfirmasi_mentor', 'divalidasi_pembimbing') THEN $5::uuid END,
                CASE WHEN $4 = 'divalidasi_pembimbing' THEN now() END,
                CASE WHEN $4 = 'divalidasi_pembimbing' THEN $5::uuid END
         FROM (SELECT (date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date - 7 * $3) AS m) x",
    )
    .bind(berkas)
    .bind(penempatan)
    .bind(minggu_lalu)
    .bind(status)
    .bind(oleh)
    .execute(pool)
    .await
    .unwrap();
}

/// A1 (mhs1, dinilai, dosen D, mentor 1), A2 (berjalan, dosen D, mentor 1), A3 (berjalan, dosen lain, mentor 2),
/// A4 (draf, kandidat PT Alfa), A5 (mhs2 tanpa berkas periode ini: tidak dibuat).
async fn dunia(pool: PgPool) -> Dunia {
    jalankan(
        &pool,
        "ALTER TABLE berkas_immersion DISABLE TRIGGER berkas_jaga_status",
    )
    .await;
    jalankan(&pool, "ALTER TABLE logbook DISABLE TRIGGER logbook_jaga").await;
    let prodi: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('P1', 'P1', 'Fak A') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P1', current_date - 120, current_date + 200) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode2: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P2', current_date + 201, current_date + 600) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut program = Vec::new();
    for p in [periode, periode2] {
        let aturan: Uuid = sqlx::query_scalar(
            "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
        )
        .bind(skema)
        .bind(p)
        .fetch_one(&pool)
        .await
        .unwrap();
        program.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 20, 'dibuka') RETURNING id",
            )
            .bind(p)
            .bind(skema)
            .bind(aturan)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let mut mitra = Vec::new();
    for nama in ["PT Alfa", "PT Beta"] {
        let m: Uuid = sqlx::query_scalar(
            "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
        )
        .bind(nama)
        .fetch_one(&pool)
        .await
        .unwrap();
        jalankan(
            &pool,
            &format!("INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status) VALUES ('{m}', 'PKS-{nama}', current_date - 30, current_date + 600, 'berlaku')"),
        )
        .await;
        mitra.push(m);
    }
    let sesi = |email: &'static str, peran: &'static str| {
        let pool = pool.clone();
        async move { pengguna_dengan_sesi(&pool, email, "kampus", &[(peran, None, None)]).await }
    };
    let (mhs1_id, mhs1) = sesi("mhs1@uji.test", "mahasiswa").await;
    let (mhs2_id, mhs2) = sesi("mhs2@uji.test", "mahasiswa").await;
    let (dosen_id, dosen) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi), None)],
    )
    .await;
    let (_, keuangan) = sesi("keu@uji.test", "biro_keuangan").await;
    let (_, staf) = sesi("staf@uji.test", "staf_biro_immersion").await;
    let (_, lpm) = sesi("lpm@uji.test", "lpm").await;
    let (_, bks) = sesi("bks@uji.test", "biro_kerja_sama").await;
    let (pembuat, _) = sesi("baa@uji.test", "baa").await;
    let (mentor1_id, mentor1) = pengguna_dengan_sesi(
        &pool,
        "m1@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (mentor2_id, mentor2) = pengguna_dengan_sesi(
        &pool,
        "m2@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra[1]))],
    )
    .await;
    let (_, pic1) = pengguna_dengan_sesi(
        &pool,
        "pic1@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[0]))],
    )
    .await;
    let _ = mhs2_id;
    let d1: Uuid = sqlx::query_scalar("INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ('1', 'D1', $1, $2) RETURNING id")
        .bind(prodi)
        .bind(dosen_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let d2: Uuid = sqlx::query_scalar(
        "INSERT INTO dosen (nidn, nama, prodi_id) VALUES ('2', 'D2', $1) RETURNING id",
    )
    .bind(prodi)
    .fetch_one(&pool)
    .await
    .unwrap();

    let mut lowongan = Vec::new();
    for (m, p, status, kuota) in [
        (mitra[0], program[0], "dipublikasikan", 5),
        (mitra[1], program[0], "dipublikasikan", 5),
        (mitra[0], program[1], "dipublikasikan", 7),
    ] {
        lowongan.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO lowongan (mitra_id, program_id, judul, kuota, status) VALUES ($1, $2, 'L', $3, $4::text::status_lowongan) RETURNING id",
            )
            .bind(m)
            .bind(p)
            .bind(kuota)
            .bind(status)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }

    let a1 = berkas(
        &pool,
        periode,
        program[0],
        "A1",
        prodi,
        "dinilai",
        Some(mhs1_id),
        Some(d1),
    )
    .await;
    let a2 = berkas(
        &pool,
        periode,
        program[0],
        "A2",
        prodi,
        "berjalan",
        None,
        Some(d1),
    )
    .await;
    let a3 = berkas(
        &pool,
        periode,
        program[0],
        "A3",
        prodi,
        "berjalan",
        None,
        Some(d2),
    )
    .await;
    let a4 = berkas(&pool, periode, program[0], "A4", prodi, "draf", None, None).await;
    let p1 = penempatan(&pool, a1, lowongan[0], mentor1_id).await;
    let p2 = penempatan(&pool, a2, lowongan[0], mentor1_id).await;
    penempatan(&pool, a3, lowongan[1], mentor2_id).await;

    logbook(&pool, a1, p1, 6, "divalidasi_pembimbing", mentor1_id).await;
    logbook(&pool, a1, p1, 5, "divalidasi_pembimbing", mentor1_id).await;
    logbook(&pool, a2, p2, 6, "diajukan", mentor1_id).await;
    logbook(&pool, a2, p2, 5, "dikonfirmasi_mentor", mentor1_id).await;

    jalankan(
        &pool,
        &format!(
            "INSERT INTO peringatan_tercatat (berkas_id, jenis) VALUES ('{a2}', 'logbook_telat')"
        ),
    )
    .await;
    jalankan(
        &pool,
        &format!("INSERT INTO peringatan_tercatat (berkas_id, jenis, selesai_pada) VALUES ('{a1}', 'kehadiran_rendah', now() + interval '1 second')"),
    )
    .await;

    jalankan(
        &pool,
        &format!("INSERT INTO penilaian (berkas_id, semester, status, nilai_semester, nilai_huruf, ditetapkan_oleh, ditetapkan_pada)
                  VALUES ('{a1}', 1, 'ditetapkan', 80, 'A', '{dosen_id}', now())"),
    )
    .await;
    jalankan(
        &pool,
        &format!("INSERT INTO penilaian (berkas_id, semester) VALUES ('{a1}', 2)"),
    )
    .await;
    jalankan(&pool, &format!("INSERT INTO penilaian (berkas_id, semester, status) VALUES ('{a2}', 1, 'komponen_terisi')")).await;

    for i in 1..=3 {
        sqlx::query(
            "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu, diposting_oleh, referensi_siakad)
             VALUES ($1, $2, $2, 4, 80, 'A', 4, $3, 'ref')",
        )
        .bind(a1)
        .bind(format!("MK{i}"))
        .bind(pembuat)
        .execute(&pool)
        .await
        .unwrap();
    }

    let komponen: Uuid = sqlx::query_scalar("INSERT INTO komponen_biaya (program_id, nama, jumlah, dibuat_oleh) VALUES ($1, 'SPP', 1000000, $2) RETURNING id")
        .bind(program[0])
        .bind(pembuat)
        .fetch_one(&pool)
        .await
        .unwrap();
    for (b, lunas) in [(a1, false), (a2, true)] {
        sqlx::query(
            "INSERT INTO tagihan (berkas_id, komponen_id, jumlah, status, dilunasi_pada, sumber_lunas)
             VALUES ($1, $2, 1000000, $3::text::status_tagihan, CASE WHEN $4 THEN now() END, CASE WHEN $4 THEN 'impor' END)",
        )
        .bind(b)
        .bind(komponen)
        .bind(if lunas { "lunas" } else { "belum_lunas" })
        .bind(lunas)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Kandidat PT Alfa: A4 diajukan, A2 diterima. PT Beta: A3 diterima.
    for (b, l, status) in [
        (a4, lowongan[0], "diajukan"),
        (a2, lowongan[0], "diterima"),
        (a3, lowongan[1], "diterima"),
    ] {
        // Kandidat selalu lahir berstatus diajukan; keputusan mitra menyusul (dijaga trigger basis data).
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO kandidat (berkas_id, lowongan_id, program_id, diajukan_oleh) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(b)
        .bind(l)
        .bind(program[0])
        .bind(pembuat)
        .fetch_one(&pool)
        .await
        .unwrap();
        if status != "diajukan" {
            sqlx::query("UPDATE kandidat SET status = $2::text::status_kandidat, diputuskan_oleh = $3, diputuskan_pada = now() WHERE id = $1")
                .bind(id)
                .bind(status)
                .bind(pembuat)
                .execute(&pool)
                .await
                .unwrap();
        }
    }

    Dunia {
        pool,
        periode,
        mhs1,
        mhs2,
        dosen,
        mentor1,
        mentor2,
        pic1,
        bks,
        keuangan,
        staf,
        lpm,
    }
}

async fn ambil(d: &Dunia, s: &Sesi, jalur: &str) -> Respons {
    panggil(&d.pool, "GET", &format!("/api/laporan/{jalur}"), s, None).await
}

async fn ok(d: &Dunia, s: &Sesi, jalur: &str) -> Value {
    let r = ambil(d, s, jalur).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()
}

fn nim(j: &Value) -> Vec<String> {
    j["mahasiswa"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["nim"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn berkas_saya_menghitung_logbook_nilai_sks_dan_administrasi(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.mhs1, "berkas-saya").await;
    let b = &j["berkas"];
    assert_eq!(b["status"], "dinilai");
    assert_eq!(b["status_label"], "Dinilai");
    assert_eq!(b["tahap"], 7);
    assert_eq!(b["logbook"]["divalidasi_pembimbing"], 2);
    assert_eq!(b["logbook"]["diajukan"], 0);
    // Semester 1 sudah ditetapkan (80, A); semester 2 masih dibuka dan belum punya nilai.
    assert_eq!(b["nilai"][0]["nilai"], 80.0);
    assert_eq!(b["nilai"][0]["huruf"], "A");
    assert_eq!(b["nilai"][1]["status"], "dibuka");
    assert!(b["nilai"][1]["nilai"].is_null());
    assert_eq!(b["sks_direkognisi"], 12);
    assert_eq!(b["total_sks"], 40);
    // Tagihan belum lunas: sama dengan aturan modul Keuangan.
    assert_eq!(b["keuangan"]["lunas"], false);
    assert_eq!(b["keuangan"]["belum_lunas"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn berkas_saya_kosong_bila_belum_punya_berkas_dan_hanya_mahasiswa(pool: PgPool) {
    let d = dunia(pool).await;
    assert!(ok(&d, &d.mhs2, "berkas-saya").await["berkas"].is_null());
    for s in [&d.dosen, &d.mentor1, &d.pic1, &d.keuangan, &d.staf, &d.lpm] {
        assert_eq!(ambil(&d, s, "berkas-saya").await.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn bimbingan_dosen_hanya_mahasiswa_bimbingannya(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.dosen, "bimbingan").await;
    // A1 dan A2 dibimbing dosen ini; A3 milik dosen lain; A4 masih draf.
    assert_eq!(nim(&j), vec!["A1", "A2"]);
    let (a1, a2) = (&j["mahasiswa"][0], &j["mahasiswa"][1]);
    // Dosen memvalidasi logbook yang sudah dikonfirmasi mentor: hanya A2 punya satu.
    assert_eq!(
        (
            a1["logbook_menunggu"].as_i64(),
            a2["logbook_menunggu"].as_i64()
        ),
        (Some(0), Some(1))
    );
    assert_eq!(j["logbook_menunggu"], 1);
    // Peringatan yang sudah ditutup tidak ditampilkan.
    assert!(a1["peringatan"].as_array().unwrap().is_empty());
    assert_eq!(a2["peringatan"][0], "logbook_telat");
    assert_eq!(j["dengan_peringatan"], 1);
    assert_eq!(a1["penilaian_terbuka"][0], 2);
    assert_eq!(a2["penilaian_terbuka"][0], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn bimbingan_mentor_hanya_yang_didampingi_dan_peran_lain_ditolak(pool: PgPool) {
    let d = dunia(pool).await;
    let j1 = ok(&d, &d.mentor1, "bimbingan").await;
    assert_eq!(nim(&j1), vec!["A1", "A2"]);
    // Mentor mengonfirmasi logbook berstatus diajukan: hanya A2.
    assert_eq!(j1["logbook_menunggu"], 1);
    let j2 = ok(&d, &d.mentor2, "bimbingan").await;
    assert_eq!(nim(&j2), vec!["A3"]);
    assert_eq!(j2["logbook_menunggu"], 0);
    for s in [&d.mhs1, &d.pic1, &d.keuangan, &d.lpm, &d.staf] {
        assert_eq!(ambil(&d, s, "bimbingan").await.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn mitra_pic_hanya_mitranya_dan_biro_kerja_sama_semua(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("mitra?periode_id={}", d.periode);
    let pic = ok(&d, &d.pic1, &url).await;
    assert_eq!(pic["periode_berikutnya"], "P2");
    let baris = pic["mitra"].as_array().unwrap();
    assert_eq!(baris.len(), 1);
    let alfa = &baris[0];
    assert_eq!(alfa["nama"], "PT Alfa");
    // Kandidat A4 diajukan, A2 diterima; peserta A1 (dinilai) dan A2 (berjalan); kapasitas periode berikutnya 7.
    assert_eq!(alfa["kandidat_diajukan"], 1);
    assert_eq!(alfa["kandidat_diterima"], 1);
    assert_eq!(alfa["peserta"], 2);
    assert_eq!(alfa["kapasitas_berikutnya"], 7);
    let semua = ok(&d, &d.bks, &url).await;
    let nama: Vec<&str> = semua["mitra"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["nama"].as_str().unwrap())
        .collect();
    assert_eq!(nama, vec!["PT Alfa", "PT Beta"]);
    let beta = &semua["mitra"][1];
    assert_eq!(
        (
            beta["kandidat_diterima"].as_i64(),
            beta["peserta"].as_i64(),
            beta["kapasitas_berikutnya"].as_i64()
        ),
        (Some(1), Some(1), Some(0))
    );
    for s in [&d.mhs1, &d.dosen, &d.keuangan, &d.lpm, &d.staf] {
        assert_eq!(ambil(&d, s, &url).await.status, 403);
    }
    assert_eq!(
        ambil(&d, &d.bks, &format!("mitra?periode_id={}", Uuid::new_v4()))
            .await
            .status,
        404
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn keuangan_menghitung_tagihan_dan_berkas_tertahan(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("keuangan?periode_id={}", d.periode);
    let j = ok(&d, &d.keuangan, &url).await;
    // Dua tagihan Rp1.000.000: satu lunas, satu belum.
    let p = &j["program"][0];
    assert_eq!(
        (
            p["ditagih"].as_i64(),
            p["lunas"].as_i64(),
            p["belum_lunas"].as_i64()
        ),
        (Some(2_000_000), Some(1_000_000), Some(1_000_000))
    );
    assert_eq!(p["persen_lunas"], 50.0);
    assert_eq!(p["komponen"], 1);
    // A1 sudah dinilai tetapi belum lunas: tertahan. A2 masih berjalan, jadi belum relevan.
    let tertahan = j["tertahan"].as_array().unwrap();
    assert_eq!(tertahan.len(), 1);
    assert_eq!(tertahan[0]["nim"], "A1");
    assert_eq!(tertahan[0]["belum_lunas"], 1);
    for s in [&d.staf, &d.lpm, &d.mhs1, &d.bks] {
        assert_eq!(ambil(&d, s, &url).await.status, 403);
    }
    assert_eq!(
        ambil(
            &d,
            &d.keuangan,
            &format!("keuangan?periode_id={}", Uuid::new_v4())
        )
        .await
        .status,
        404
    );
}
