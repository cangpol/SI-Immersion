//! Tes M8 Asesmen, irisan B: penilaian per semester. Aksi `tetapkan` (sah, urutan salah 409, peran salah 403, di luar
//! cakupan 403), siapa mengisi komponen, bobot per skema, koreksi sebagai versi baru, tampilan per peran, dan pagar
//! basis data. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    /// Program internship (Mitra 70, Dosen 30).
    berkas: Uuid,
    /// Program riset (Mitra 30, Dosen 70).
    berkas_riset: Uuid,
    berkas_draf: Uuid,
    mhs: Sesi,
    mhs_lain: Sesi,
    mentor: Sesi,
    dosen: Sesi,
    dosen_lain: Sesi,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    staf: Sesi,
    kepala: Sesi,
    baa: Sesi,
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

fn rubrik(mitra: f64, dosen: f64) -> Value {
    json!({ "komponen": [
        { "nama": "Nilai Mitra", "bobot": mitra, "penilai": "mentor" },
        { "nama": "Nilai Dosen", "bobot": dosen, "penilai": "dosen" },
    ]})
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for kode in ["P1", "P2"] {
        prodi.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, 'Fak 1') RETURNING id",
            )
            .bind(kode)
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
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, 'PKS/1', current_date - 90, current_date + 300, 'berlaku')",
    )
    .bind(mitra)
    .execute(&pool)
    .await
    .unwrap();
    let mut program = Vec::new();
    for (jenis, bobot_mitra, bobot_dosen) in [
        ("internship_coop", 70.0, 30.0),
        ("research_outreach", 30.0, 70.0),
    ] {
        let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = $1::jenis_skema")
            .bind(jenis)
            .fetch_one(&pool)
            .await
            .unwrap();
        let aturan: Uuid = sqlx::query_scalar(
            "INSERT INTO aturan_skema (skema_id, periode_id, rubrik) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(skema)
        .bind(periode)
        .bind(rubrik(bobot_mitra, bobot_dosen))
        .fetch_one(&pool)
        .await
        .unwrap();
        program.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 20, 'dibuka') RETURNING id",
            )
            .bind(periode)
            .bind(skema)
            .bind(aturan)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let mut lowongan = Vec::new();
    for p in &program {
        lowongan.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status)
                 VALUES ($1, $2, 'Analis', 'Deskripsi', 'SQL', 5, 'Jakarta', 'dipublikasikan') RETURNING id",
            )
            .bind(mitra)
            .bind(p)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let (mentor_id, mentor) = pengguna_dengan_sesi(
        &pool,
        "mentor@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra))],
    )
    .await;
    let (dosen_id, dosen) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
    )
    .await;
    let (dosen2_id, dosen_lain) = pengguna_dengan_sesi(
        &pool,
        "dosen2@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
    )
    .await;
    let mut dosen_baris = Vec::new();
    for (nidn, id) in [("D1", dosen_id), ("D2", dosen2_id)] {
        dosen_baris.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ($1, $1, $2, $3) RETURNING id",
            )
            .bind(nidn)
            .bind(prodi[0])
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }

    let (mhs_id, mhs) = pengguna_dengan_sesi(
        &pool,
        "mhs@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let (mhs2_id, mhs_lain) = pengguna_dengan_sesi(
        &pool,
        "mhs2@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let (mhs3_id, _) = pengguna_dengan_sesi(
        &pool,
        "mhs3@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let mut berkas = Vec::new();
    // (pengguna, nim, indeks program, berjalan?)
    for (id, nim, prog, berjalan) in [
        (mhs_id, "M1", 0, true),
        (mhs2_id, "M2", 1, true),
        (mhs3_id, "M3", 0, false),
    ] {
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
        let b: Uuid = sqlx::query_scalar(
            "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, dosen_pembimbing_id)
             SELECT m.id, $2, $3, $4 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
        )
        .bind(id)
        .bind(periode)
        .bind(program[prog])
        .bind(dosen_baris[0])
        .fetch_one(&pool)
        .await
        .unwrap();
        if berjalan {
            for s in JALUR {
                sqlx::query(&format!(
                    "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
                ))
                .bind(b)
                .execute(&pool)
                .await
                .unwrap();
            }
            sqlx::query(
                "INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai, tanggal_selesai)
                 VALUES ($1, $2, $3, current_date - 35, current_date + 200)",
            )
            .bind(b)
            .bind(lowongan[prog])
            .bind(mentor_id)
            .execute(&pool)
            .await
            .unwrap();
        }
        berkas.push(b);
    }
    let (_, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kp@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    let (_, kaprodi_lain) = pengguna_dengan_sesi(
        &pool,
        "kp2@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[1]), None)],
    )
    .await;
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
    let (_, baa) =
        pengguna_dengan_sesi(&pool, "baa@uji.test", "kampus", &[("baa", None, None)]).await;
    Dunia {
        pool,
        berkas: berkas[0],
        berkas_riset: berkas[1],
        berkas_draf: berkas[2],
        mhs,
        mhs_lain,
        mentor,
        dosen,
        dosen_lain,
        kaprodi,
        kaprodi_lain,
        staf,
        kepala,
        baa,
    }
}

async fn isi(
    d: &Dunia,
    sesi: &Sesi,
    berkas: Uuid,
    semester: i16,
    komponen: &str,
    skor: f64,
) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/asesmen/berkas/{berkas}/penilaian/{semester}/nilai"),
        sesi,
        Some(json!({ "komponen": komponen, "skor": skor })),
    )
    .await
}

async fn lihat(d: &Dunia, sesi: &Sesi, berkas: Uuid) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/asesmen/berkas/{berkas}/penilaian"),
        sesi,
        None,
    )
    .await
}

async fn tetapkan(d: &Dunia, sesi: &Sesi, id: &str) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/asesmen/penilaian/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": "tetapkan" })),
    )
    .await
}

async fn daftar_penilaian(d: &Dunia, sesi: &Sesi, q: &str) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/asesmen/penilaian{q}"),
        sesi,
        None,
    )
    .await
}

/// Mengisi kedua komponen semester 1 sehingga penilaian lengkap; mengembalikan id penilaian.
async fn lengkapi(d: &Dunia, berkas: Uuid, mitra: f64, dosen: f64) -> String {
    assert_eq!(
        isi(d, &d.dosen, berkas, 1, "Nilai Dosen", dosen)
            .await
            .status,
        200
    );
    let r = isi(d, &d.mentor, berkas, 1, "Nilai Mitra", mitra).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()["semester"][0]["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn alur_lengkap_dari_dibuka_sampai_ditetapkan(pool: PgPool) {
    let d = dunia(pool).await;
    let r = isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 70.0).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["semester"][0]["status"], "dibuka");
    assert_eq!(r.json()["semester"][0]["lengkap"], false);
    // Belum lengkap: Kaprodi belum bisa menetapkan (urutan salah 409).
    let id = r.json()["semester"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(tetapkan(&d, &d.kaprodi, &id).await.status, 409);
    let r = isi(&d, &d.mentor, d.berkas, 1, "Nilai Mitra", 90.0).await;
    assert_eq!(r.json()["semester"][0]["status"], "komponen_terisi");
    // Kaprodi diberi tahu sekali.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'penilaian_lengkap'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    // Aksi hanya tampak bagi Kaprodi prodinya.
    assert_eq!(
        lihat(&d, &d.kaprodi, d.berkas).await.json()["semester"][0]["aksi_tersedia"][0],
        "tetapkan"
    );
    assert_eq!(
        lihat(&d, &d.staf, d.berkas).await.json()["semester"][0]["aksi_tersedia"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let r = tetapkan(&d, &d.kaprodi, &id).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let s = &r.json()["semester"][0];
    assert_eq!(s["status"], "ditetapkan");
    // 90 x 70% + 70 x 30% = 84, huruf A- (>= 80).
    assert_eq!(s["nilai_semester"], 84.0);
    assert_eq!(s["nilai_huruf"], "A-");
    // Ulang: sudah ditetapkan.
    assert_eq!(tetapkan(&d, &d.kaprodi, &id).await.status, 409);
    // Notifikasi ke mahasiswa dan BAA, riwayat dan audit tercatat.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'nilai_ditetapkan'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 2);
    let riwayat: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas = 'penilaian' AND entitas_id = $1",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(riwayat, 3);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'tetapkan_nilai_semester'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
    // Semester 2 berdiri sendiri.
    assert_eq!(
        lihat(&d, &d.dosen, d.berkas).await.json()["semester"][1]["status"],
        "dibuka"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_penilai_komponen_yang_mengisi(pool: PgPool) {
    let d = dunia(pool).await;
    // Komponen dosen oleh Mentor, dan komponen mentor oleh Dosen: ditolak.
    assert_eq!(
        isi(&d, &d.mentor, d.berkas, 1, "Nilai Dosen", 80.0)
            .await
            .status,
        403
    );
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Mitra", 80.0)
            .await
            .status,
        403
    );
    // Dosen lain (bukan pembimbing berkas) dan peran lain: 403. Mahasiswa pemilik tidak menilai dirinya.
    for sesi in [
        &d.dosen_lain,
        &d.mhs,
        &d.staf,
        &d.kaprodi,
        &d.baa,
        &d.kepala,
    ] {
        assert_eq!(
            isi(&d, sesi, d.berkas, 1, "Nilai Dosen", 80.0).await.status,
            403
        );
    }
    // Validasi isian.
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Tidak Ada", 80.0)
            .await
            .status,
        422
    );
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 100.5)
            .await
            .status,
        422
    );
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", -1.0)
            .await
            .status,
        422
    );
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 3, "Nilai Dosen", 80.0)
            .await
            .status,
        422
    );
    // Berkas yang belum berjalan: urutan salah 409.
    assert_eq!(
        isi(&d, &d.dosen, d.berkas_draf, 1, "Nilai Dosen", 80.0)
            .await
            .status,
        409
    );
    // Tidak ada penilaian yang terbentuk dari percobaan gagal.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM nilai_komponen")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn tetapkan_hanya_kaprodi_prodi_mahasiswa(pool: PgPool) {
    let d = dunia(pool).await;
    let id = lengkapi(&d, d.berkas, 90.0, 70.0).await;
    for sesi in [
        &d.dosen,
        &d.mentor,
        &d.baa,
        &d.staf,
        &d.kepala,
        &d.mhs,
        &d.kaprodi_lain,
    ] {
        assert_eq!(tetapkan(&d, sesi, &id).await.status, 403);
    }
    assert_eq!(
        tetapkan(&d, &d.kaprodi, &Uuid::new_v4().to_string())
            .await
            .status,
        404
    );
    // Tidak ada yang berubah akibat percobaan ditolak.
    let st: String = sqlx::query_scalar("SELECT status::text FROM penilaian WHERE id = $1")
        .bind(id.parse::<Uuid>().unwrap())
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(st, "komponen_terisi");
    assert_eq!(tetapkan(&d, &d.kaprodi, &id).await.status, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn bobot_mengikuti_rubrik_skema_dan_huruf_mengikuti_skala(pool: PgPool) {
    let d = dunia(pool).await;
    // Skor sama (Mitra 90, Dosen 70): internship 84, riset 76.
    let a = lengkapi(&d, d.berkas, 90.0, 70.0).await;
    let b = lengkapi(&d, d.berkas_riset, 90.0, 70.0).await;
    assert_eq!(
        tetapkan(&d, &d.kaprodi, &a).await.json()["semester"][0]["nilai_semester"],
        84.0
    );
    let r = tetapkan(&d, &d.kaprodi, &b).await;
    assert_eq!(r.json()["semester"][0]["nilai_semester"], 76.0);
    assert_eq!(r.json()["semester"][0]["nilai_huruf"], "B+");
    // Batas skala: tepat 85 = A.
    let h: String = sqlx::query_scalar(
        "SELECT huruf FROM skala_nilai WHERE batas_min <= 85 ORDER BY batas_min DESC LIMIT 1",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(h, "A");
}

#[sqlx::test(migrations = "./migrations")]
async fn koreksi_menjadi_versi_baru_dan_nilai_ditetapkan_terkunci(pool: PgPool) {
    let d = dunia(pool).await;
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 70.0)
            .await
            .status,
        200
    );
    let r = isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 80.0).await;
    let komp = r.json()["semester"][0]["komponen"]
        .as_array()
        .unwrap()
        .clone();
    let dosen = komp.iter().find(|k| k["nama"] == "Nilai Dosen").unwrap();
    assert_eq!(
        (dosen["skor"].as_f64(), dosen["versi"].as_i64()),
        (Some(80.0), Some(2))
    );
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM nilai_komponen WHERE komponen = 'Nilai Dosen'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        isi(&d, &d.mentor, d.berkas, 1, "Nilai Mitra", 90.0)
            .await
            .status,
        200
    );
    let id = lihat(&d, &d.kaprodi, d.berkas).await.json()["semester"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Koreksi masih boleh selama komponen_terisi.
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 75.0)
            .await
            .status,
        200
    );
    assert_eq!(tetapkan(&d, &d.kaprodi, &id).await.status, 200);
    // Setelah ditetapkan: API menolak (409) dan basis data juga.
    assert_eq!(
        isi(&d, &d.dosen, d.berkas, 1, "Nilai Dosen", 100.0)
            .await
            .status,
        409
    );
    let pid: Uuid = id.parse().unwrap();
    let e = sqlx::query(
        "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id)
         SELECT $1, 'Nilai Dosen', 100, 99, penilai_id FROM nilai_komponen WHERE penilaian_id = $1 LIMIT 1",
    )
    .bind(pid)
    .execute(&d.pool)
    .await
    .unwrap_err()
    .to_string();
    assert!(e.contains("Koreksi Nilai"), "{e}");
    for sql in [
        "UPDATE penilaian SET nilai_semester = 100 WHERE id = $1",
        "UPDATE penilaian SET nilai_huruf = 'E' WHERE id = $1",
        "UPDATE penilaian SET status = 'komponen_terisi' WHERE id = $1",
        "DELETE FROM penilaian WHERE id = $1",
        "UPDATE nilai_komponen SET skor = 100 WHERE penilaian_id = $1",
        "DELETE FROM nilai_komponen WHERE penilaian_id = $1",
    ] {
        assert!(
            sqlx::query(sql).bind(pid).execute(&d.pool).await.is_err(),
            "{sql}"
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn tampilan_dibatasi_menurut_peran_dan_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = lengkapi(&d, d.berkas, 90.0, 70.0).await;
    // Pembaca penuh melihat rincian dan pratinjau nilai.
    let r = lihat(&d, &d.dosen, d.berkas).await;
    assert_eq!(
        r.json()["semester"][0]["komponen"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(r.json()["semester"][0]["nilai_semester"], 84.0);
    assert_eq!(r.json()["semester"][0]["komponen"][1]["boleh_diisi"], true);
    // Mentor hanya komponennya sendiri, tanpa nilai.
    let r = lihat(&d, &d.mentor, d.berkas).await;
    let komp = r.json()["semester"][0]["komponen"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(komp.len(), 1);
    assert_eq!(komp[0]["nama"], "Nilai Mitra");
    assert!(r.json()["semester"][0]["nilai_semester"].is_null());
    // Mahasiswa: tanpa rincian dan tanpa nilai sebelum ditetapkan.
    let r = lihat(&d, &d.mhs, d.berkas).await;
    assert_eq!(
        r.json()["semester"][0]["komponen"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert!(r.json()["semester"][0]["nilai_semester"].is_null());
    tetapkan(&d, &d.kaprodi, &id).await;
    let r = lihat(&d, &d.mhs, d.berkas).await;
    assert_eq!(r.json()["semester"][0]["nilai_semester"], 84.0);
    assert_eq!(r.json()["semester"][0]["nilai_huruf"], "A-");
    assert_eq!(
        r.json()["semester"][0]["komponen"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    // Di luar cakupan.
    for sesi in [&d.mhs_lain, &d.kaprodi_lain, &d.dosen_lain] {
        assert_eq!(lihat(&d, sesi, d.berkas).await.status, 403);
    }
    for sesi in [&d.staf, &d.kepala, &d.baa, &d.kaprodi] {
        assert_eq!(lihat(&d, sesi, d.berkas).await.status, 200);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn daftar_penilaian_menurut_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    lengkapi(&d, d.berkas, 90.0, 70.0).await;
    assert_eq!(
        daftar_penilaian(&d, &d.kaprodi, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar_penilaian(&d, &d.kaprodi, "?status=komponen_terisi")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar_penilaian(&d, &d.kaprodi, "?status=ditetapkan")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar_penilaian(&d, &d.kaprodi_lain, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar_penilaian(&d, &d.staf, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar_penilaian(&d, &d.kaprodi, "?status=aneh")
            .await
            .status,
        422
    );
    for sesi in [&d.mhs, &d.dosen, &d.mentor] {
        assert_eq!(daftar_penilaian(&d, sesi, "").await.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn daftar_berkas_asesmen_menurut_peran(pool: PgPool) {
    let d = dunia(pool).await;
    lengkapi(&d, d.berkas, 90.0, 70.0).await;
    let jumlah = |r: Respons| r.json().as_array().map_or(usize::MAX, Vec::len);
    // Berkas draf tidak termasuk; dua berkas berjalan.
    assert_eq!(jumlah(ambil_berkas(&d, &d.dosen).await), 2);
    assert_eq!(jumlah(ambil_berkas(&d, &d.dosen_lain).await), 0);
    assert_eq!(jumlah(ambil_berkas(&d, &d.mentor).await), 2);
    assert_eq!(jumlah(ambil_berkas(&d, &d.kaprodi).await), 2);
    assert_eq!(jumlah(ambil_berkas(&d, &d.kaprodi_lain).await), 0);
    assert_eq!(jumlah(ambil_berkas(&d, &d.mhs).await), 1);
    assert_eq!(jumlah(ambil_berkas(&d, &d.staf).await), 2);
    assert_eq!(jumlah(ambil_berkas(&d, &d.baa).await), 2);
    let r = ambil_berkas(&d, &d.mhs).await;
    assert_eq!(r.json()[0]["semester_1"], "komponen_terisi");
    assert_eq!(r.json()[0]["semester_2"], "belum_dimulai");
    // Peran tanpa urusan asesmen ditolak.
    let (_, keu) = pengguna_dengan_sesi(
        &d.pool,
        "keu@uji.test",
        "kampus",
        &[("biro_keuangan", None, None)],
    )
    .await;
    assert_eq!(ambil_berkas(&d, &keu).await.status, 403);
}

async fn ambil_berkas(d: &Dunia, sesi: &Sesi) -> Respons {
    panggil(&d.pool, "GET", "/api/asesmen/berkas", sesi, None).await
}
