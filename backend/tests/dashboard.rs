//! Tes M12 irisan D2: dashboard Operasional (Biro) dan Prodi (Kaprodi). Butuh PostgreSQL.
//! Angka dihitung manual dari data uji di `dunia`.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    staf: Sesi,
    kepala: Sesi,
    kaprodi1: Sesi,
    kaprodi2: Sesi,
    lpm: Sesi,
    wr: Sesi,
    mhs: Sesi,
}

async fn jalankan(pool: &PgPool, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

async fn berkas(
    pool: &PgPool,
    periode: Uuid,
    program: Uuid,
    nim: &str,
    prodi: Uuid,
    status: &str,
) -> Uuid {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif)
         VALUES ($1, $1, $2, 5, 3.5, 90, true)",
    )
    .bind(nim)
    .bind(prodi)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, status)
         SELECT id, $2, $3, $4::text::status_berkas FROM mahasiswa_siakad WHERE nim = $1 RETURNING id",
    )
    .bind(nim)
    .bind(periode)
    .bind(program)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// P1: A1 direkognisi, A2 berjalan, A3 diajukan, A4 terverifikasi, A5 draf, G1 eligible (masuk paket disusun),
/// L1 la_lengkap. P2: B1 selesai, G2 eligible. Kuota program 8.
async fn dunia(pool: PgPool) -> Dunia {
    // Data uji ditanam langsung: pagar status berkas dimatikan hanya di basis data uji ini.
    jalankan(
        &pool,
        "ALTER TABLE berkas_immersion DISABLE TRIGGER berkas_jaga_status",
    )
    .await;
    let mut prodi = Vec::new();
    for (kode, fak) in [("P1", "Fak A"), ("P2", "Fak B")] {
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
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date - 120, current_date + 300) RETURNING id",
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
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 8, 'dibuka') RETURNING id",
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
    let (staf_id, staf) = sesi("staf@uji.test", "staf_biro_immersion", None).await;
    let (_, kepala) = sesi("kepala@uji.test", "kepala_biro_immersion", None).await;
    let (_, kaprodi1) = sesi("kp1@uji.test", "kaprodi", Some(prodi[0])).await;
    let (_, kaprodi2) = sesi("kp2@uji.test", "kaprodi", Some(prodi[1])).await;
    let (_, lpm) = sesi("lpm@uji.test", "lpm", None).await;
    let (_, wr) = sesi("wr@uji.test", "wr_akademik", None).await;
    let (_, mhs) = sesi("mhs@uji.test", "mahasiswa", None).await;
    let mitra: Uuid = sqlx::query_scalar("INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id")
        .fetch_one(&pool)
        .await
        .unwrap();
    jalankan(
        &pool,
        &format!("INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status) VALUES ('{mitra}', 'PKS-1', current_date - 30, current_date + 300, 'berlaku')"),
    )
    .await;
    let lowongan: Uuid = sqlx::query_scalar("INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'L', 5) RETURNING id")
        .bind(mitra)
        .bind(program)
        .fetch_one(&pool)
        .await
        .unwrap();

    let a1 = berkas(&pool, periode, program, "A1", prodi[0], "direkognisi").await;
    let a2 = berkas(&pool, periode, program, "A2", prodi[0], "berjalan").await;
    berkas(&pool, periode, program, "A3", prodi[0], "diajukan").await;
    berkas(&pool, periode, program, "A4", prodi[0], "terverifikasi").await;
    berkas(&pool, periode, program, "A5", prodi[0], "draf").await;
    let g1 = berkas(&pool, periode, program, "G1", prodi[0], "eligible").await;
    berkas(&pool, periode, program, "L1", prodi[0], "la_lengkap").await;
    let b1 = berkas(&pool, periode, program, "B1", prodi[1], "selesai").await;
    berkas(&pool, periode, program, "G2", prodi[1], "eligible").await;

    for b in [a1, a2, b1] {
        sqlx::query("INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date - 100)")
            .bind(b)
            .bind(lowongan)
            .execute(&pool)
            .await
            .unwrap();
    }

    // Kasus: tiga terbuka, belum ditriase, satu sudah dieskalasi.
    for (b, jenis) in [(a1, "mitra"), (a1, "akademik"), (b1, "mitra")] {
        sqlx::query("INSERT INTO kasus (berkas_id, jenis, judul, uraian) VALUES ($1, $2::text::jenis_kasus, 'J', 'U')")
            .bind(b)
            .bind(jenis)
            .execute(&pool)
            .await
            .unwrap();
    }
    jalankan(
        &pool,
        "UPDATE kasus SET tingkat = 2 WHERE id = (SELECT id FROM kasus LIMIT 1)",
    )
    .await;

    // Paket eligibility yang masih disusun berisi G1.
    let paket: Uuid = sqlx::query_scalar("INSERT INTO paket_gate (jenis, periode_id, disusun_oleh) VALUES ('eligibility', $1, $2) RETURNING id")
        .bind(periode)
        .bind(staf_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun) VALUES ($1, $2, $3, 'eligible')")
        .bind(paket)
        .bind(g1)
        .bind(periode)
        .execute(&pool)
        .await
        .unwrap();

    Dunia {
        pool,
        periode,
        staf,
        kepala,
        kaprodi1,
        kaprodi2,
        lpm,
        wr,
        mhs,
    }
}

async fn ambil(d: &Dunia, s: &Sesi, jalur: &str, periode: Uuid) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/laporan/{jalur}?periode_id={periode}"),
        s,
        None,
    )
    .await
}

async fn ok(d: &Dunia, s: &Sesi, jalur: &str) -> Value {
    let r = ambil(d, s, jalur, d.periode).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()
}

fn corong(j: &Value) -> Vec<(String, i64)> {
    j["corong"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["kunci"].as_str().unwrap().to_string(),
                t["jumlah"].as_i64().unwrap(),
            )
        })
        .collect()
}

fn daftar(j: &Value, kunci: &str) -> Vec<(String, i64)> {
    j[kunci]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["nama"].as_str().unwrap().to_string(),
                t["jumlah"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn operasional_menghitung_corong_kasus_kuota_dan_kesiapan_gate(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.staf, "operasional").await;
    // Mendaftar = bukan draf (8), eligible ke atas (6), ditempatkan ke atas (4), berjalan ke atas (3), selesai (2), direkognisi (1).
    let urutan: Vec<(String, i64)> = [
        ("daftar", 8),
        ("eligible", 6),
        ("ditempatkan", 4),
        ("berjalan", 3),
        ("selesai", 2),
        ("direkognisi", 1),
    ]
    .into_iter()
    .map(|(k, n)| (k.to_string(), n))
    .collect();
    assert_eq!(corong(&j), urutan);
    assert_eq!(j["kasus"]["terbuka"], 3);
    assert_eq!(j["kasus"]["eskalasi"], 1);
    assert_eq!(j["kasus"]["belum_ditriase"], 3);
    // Kuota 8, terisi = ditempatkan ke atas = 4.
    assert_eq!(j["program"][0]["kuota"], 8);
    assert_eq!(j["program"][0]["terisi"], 4);
    assert_eq!(j["program"][0]["persen"], 50.0);
    // Eligibility: G2 siap, G1 sudah di paket yang berjalan. Placement: L1 siap, belum ada paket.
    let gate = |jenis: &str| {
        j["gate"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["jenis"] == jenis)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (
            gate("eligibility")["siap_disusun"].as_i64(),
            gate("eligibility")["paket_berjalan"].as_i64()
        ),
        (Some(1), Some(1))
    );
    assert_eq!(
        (
            gate("placement")["siap_disusun"].as_i64(),
            gate("placement")["paket_berjalan"].as_i64()
        ),
        (Some(1), Some(0))
    );
    assert_eq!(gate("placement")["paket_ditetapkan"], 0);
    // Kepala Biro melihat angka yang sama.
    assert_eq!(ok(&d, &d.kepala, "operasional").await, j);
}

#[sqlx::test(migrations = "./migrations")]
async fn operasional_hanya_biro_layanan_immersion(pool: PgPool) {
    let d = dunia(pool).await;
    for s in [&d.kaprodi1, &d.lpm, &d.wr, &d.mhs] {
        assert_eq!(ambil(&d, s, "operasional", d.periode).await.status, 403);
    }
    assert_eq!(
        ambil(&d, &d.staf, "operasional", Uuid::new_v4())
            .await
            .status,
        404
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn prodi_hanya_menghitung_prodi_kaprodi(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.kaprodi1, "prodi").await;
    // P1: non-draf 6, eligible ke atas 4, ditempatkan 3, berjalan 2, selesai 1, direkognisi 1.
    let urutan: Vec<(String, i64)> = [
        ("daftar", 6),
        ("eligible", 4),
        ("ditempatkan", 3),
        ("berjalan", 2),
        ("selesai", 1),
        ("direkognisi", 1),
    ]
    .into_iter()
    .map(|(k, n)| (k.to_string(), n))
    .collect();
    assert_eq!(corong(&j), urutan);
    // Tahap 3: A3, A4, A5, G1. Tahap 4: L1. Tahap 5: A2. Tahap 7: A1.
    let tahap: Vec<(i64, i64)> = j["per_tahap"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["tahap"].as_i64().unwrap(), t["jumlah"].as_i64().unwrap()))
        .collect();
    assert_eq!(tahap, vec![(3, 4), (4, 1), (5, 1), (7, 1)]);
    assert_eq!(j["validasi_menunggu"], 1);
    assert_eq!(daftar(&j, "skema").iter().map(|s| s.1).sum::<i64>(), 6);
    // Mitra: A1 dan A2 ditempatkan di PT Alfa; B1 milik prodi lain tidak ikut.
    assert_eq!(daftar(&j, "mitra"), vec![("PT Alfa".to_string(), 2)]);

    let j2 = ok(&d, &d.kaprodi2, "prodi").await;
    assert_eq!(corong(&j2)[0].1, 2);
    assert_eq!(j2["validasi_menunggu"], 0);
    assert_eq!(daftar(&j2, "mitra"), vec![("PT Alfa".to_string(), 1)]);
    let tahap2: Vec<(i64, i64)> = j2["per_tahap"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["tahap"].as_i64().unwrap(), t["jumlah"].as_i64().unwrap()))
        .collect();
    assert_eq!(tahap2, vec![(3, 1), (6, 1)]);
}

#[sqlx::test(migrations = "./migrations")]
async fn prodi_hanya_untuk_kaprodi(pool: PgPool) {
    let d = dunia(pool).await;
    // Biro memakai dashboard Operasional; LPM dan WR memakai indikator periode, bukan dashboard Prodi.
    for s in [&d.staf, &d.kepala, &d.lpm, &d.wr, &d.mhs] {
        assert_eq!(ambil(&d, s, "prodi", d.periode).await.status, 403);
    }
    assert_eq!(
        ambil(&d, &d.kaprodi1, "prodi", Uuid::new_v4()).await.status,
        404
    );
}
