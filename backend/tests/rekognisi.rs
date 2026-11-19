//! Tes M8 irisan C: kesiapan dan posting rekognisi 40 SKS lewat SiakadSink. Aksi `rekognisi` (sah, urutan salah 409,
//! peran salah 403, prasyarat 422), posting atomik (sink gagal = tidak ada yang berubah), dan penguncian nilai
//! terposting. Butuh PostgreSQL.

mod common;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use common::{http::minta, kirim, pengguna_dengan_sesi, status, Respons, Sesi};
use immersion_backend::{
    app::bangun_router,
    integrations::siakad_sink::{EksporBerkas, HasilSink, PaketRekognisi, SiakadSink},
};
use serde_json::json;
use sqlx::{types::Uuid, PgPool};

#[derive(Default)]
struct SinkUji {
    paket: Mutex<Vec<PaketRekognisi>>,
    gagal: AtomicBool,
}

impl SiakadSink for SinkUji {
    fn kirim<'a>(&'a self, paket: &'a PaketRekognisi) -> HasilSink<'a> {
        Box::pin(async move {
            if self.gagal.load(Ordering::SeqCst) {
                return Err("SIAKAD tidak terjangkau".to_string());
            }
            self.paket.lock().unwrap().push(paket.clone());
            Ok(format!("uji-{}.csv", paket.nim))
        })
    }
}

struct Dunia {
    pool: PgPool,
    sink: Arc<SinkUji>,
    berkas: Uuid,
    mhs: Sesi,
    mhs_lain: Sesi,
    dosen: Sesi,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    staf: Sesi,
    kepala: Sesi,
    keuangan: Sesi,
    baa: Sesi,
}

const JALUR: [&str; 10] = [
    "diajukan",
    "terverifikasi",
    "eligible",
    "matching",
    "diterima_mitra",
    "ditempatkan",
    "la_lengkap",
    "berjalan",
    "selesai",
    "dinilai",
];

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
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('Angkatan 2026', current_date - 60, current_date + 300) RETURNING id",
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
    let mitra: Uuid = sqlx::query_scalar("INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id")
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
    let lowongan: Uuid = sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status)
         VALUES ($1, $2, 'Analis', 'Deskripsi', 'SQL', 5, 'Jakarta', 'dipublikasikan') RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (mentor_id, _) = pengguna_dengan_sesi(
        &pool,
        "mentor@uji.test",
        "mitra",
        &[("mentor_mitra", None, Some(mitra))],
    )
    .await;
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
    for (nim, id) in [("M1", mhs_id), ("M2", mhs2_id)] {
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
    let berkas: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, $2, $3 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
    )
    .bind(mhs_id)
    .bind(periode)
    .bind(program)
    .fetch_one(&pool)
    .await
    .unwrap();
    for s in &JALUR[..8] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(berkas)
        .execute(&pool)
        .await
        .unwrap();
    }
    let penempatan: Uuid = sqlx::query_scalar(
        "INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai, tanggal_selesai)
         VALUES ($1, $2, $3, current_date - 35, current_date + 200) RETURNING id",
    )
    .bind(berkas)
    .bind(lowongan)
    .bind(mentor_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    // LA berlaku dengan 10 mata kuliah x 4 SKS = 40. Pagar status LA dimatikan sebentar (pemilik skema) karena tes ini
    // bukan tentang tanda tangan.
    let mk: Vec<_> = (1..=10)
        .map(|i| json!({ "kode": format!("MK{i:02}"), "nama": format!("Mata Kuliah {i}"), "sks": 4 }))
        .collect();
    sqlx::query("ALTER TABLE learning_agreement DISABLE TRIGGER la_jaga_status")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO learning_agreement (penempatan_id, versi, status, isi, hash_isi, cpl, mata_kuliah, berlaku_pada)
         VALUES ($1, 1, 'berlaku', 'Isi LA', sha256('x'::bytea), '[]'::jsonb, $2, now())",
    )
    .bind(penempatan)
    .bind(serde_json::Value::Array(mk))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("ALTER TABLE learning_agreement ENABLE TRIGGER la_jaga_status")
        .execute(&pool)
        .await
        .unwrap();

    let (keu_id, keuangan) = pengguna_dengan_sesi(
        &pool,
        "keu@uji.test",
        "kampus",
        &[("biro_keuangan", None, None)],
    )
    .await;
    let komponen: Uuid = sqlx::query_scalar(
        "INSERT INTO komponen_biaya (program_id, nama, jumlah, dibuat_oleh) VALUES ($1, 'Asuransi', 500000, $2) RETURNING id",
    )
    .bind(program)
    .bind(keu_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tagihan (berkas_id, komponen_id, jumlah, status, dilunasi_pada, sumber_lunas)
         VALUES ($1, $2, 500000, 'lunas', now(), 'impor')",
    )
    .bind(berkas)
    .bind(komponen)
    .execute(&pool)
    .await
    .unwrap();
    // Dua semester ditetapkan: 84 dan 76, rata-rata 80 = A-.
    let (kaprodi_id, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kp@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    for (semester, nilai, huruf) in [(1_i16, 84.0_f64, "A-"), (2, 76.0, "B+")] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO penilaian (berkas_id, semester) VALUES ($1, $2) RETURNING id",
        )
        .bind(berkas)
        .bind(semester)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id) VALUES ($1, 'Nilai Dosen', $2::float8::numeric, 1, $3)",
        )
        .bind(id)
        .bind(nilai)
        .bind(kaprodi_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE penilaian SET status = 'komponen_terisi' WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE penilaian SET status = 'ditetapkan', nilai_semester = $2::float8::numeric, nilai_huruf = $3,
                    ditetapkan_oleh = $4, ditetapkan_pada = now() WHERE id = $1",
        )
        .bind(id)
        .bind(nilai)
        .bind(huruf)
        .bind(kaprodi_id)
        .execute(&pool)
        .await
        .unwrap();
    }
    for s in &JALUR[8..] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(berkas)
        .execute(&pool)
        .await
        .unwrap();
    }
    let (_, dosen) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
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
        sink: Arc::new(SinkUji::default()),
        berkas,
        mhs,
        mhs_lain,
        dosen,
        kaprodi,
        kaprodi_lain,
        staf,
        kepala,
        keuangan,
        baa,
    }
}

async fn panggil(
    d: &Dunia,
    metode: &str,
    path: &str,
    sesi: &Sesi,
    body: Option<serde_json::Value>,
) -> Respons {
    let router = bangun_router(status(&d.pool, &[]).dengan_siakad_sink(d.sink.clone()));
    kirim(&router, minta(metode, path, Some(sesi), body)).await
}

async fn posting(d: &Dunia, sesi: &Sesi) -> Respons {
    panggil(
        d,
        "POST",
        &format!("/api/asesmen/berkas/{}/rekognisi/posting", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn lihat(d: &Dunia, sesi: &Sesi) -> Respons {
    panggil(
        d,
        "GET",
        &format!("/api/asesmen/berkas/{}/rekognisi", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn jumlah(d: &Dunia, tabel: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {tabel}"))
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn status_berkas(d: &Dunia) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn posting_sah_menyimpan_40_sks_mengirim_ke_sink_dan_mengunci(pool: PgPool) {
    let d = dunia(pool).await;
    let r = lihat(&d, &d.baa).await;
    assert_eq!(r.json()["siap"], true, "{:?}", r.json());
    assert_eq!(r.json()["nilai_akhir"], 80.0);
    assert_eq!(r.json()["boleh_posting"], true);
    let r = posting(&d, &d.baa).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["sks_direkognisi"], 40);
    assert_eq!(r.json()["rekognisi"].as_array().unwrap().len(), 10);
    assert_eq!(r.json()["rekognisi"][0]["nilai_huruf"], "A-");
    assert_eq!(status_berkas(&d).await, "direkognisi");
    // Sink menerima tepat satu paket: 10 mata kuliah, nilai akhir 80.
    let paket = d.sink.paket.lock().unwrap().clone();
    assert_eq!(paket.len(), 1);
    assert_eq!(
        (
            paket[0].nim.as_str(),
            paket[0].baris.len(),
            paket[0].nilai_akhir
        ),
        ("M1", 10, 80.0)
    );
    // Kedua penilaian terposting, riwayat, audit, dan pemberitahuan tercatat.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM penilaian WHERE status = 'terposting'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas_id = $1 AND ke_status = 'direkognisi'",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM jejak_audit WHERE aksi = 'posting_rekognisi'"
        )
        .fetch_one(&d.pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'nilai_terposting'"
        )
        .fetch_one(&d.pool)
        .await
        .unwrap(),
        1
    );
    // Posting ulang: urutan salah 409, dan sink tidak dipanggil lagi.
    assert_eq!(posting(&d, &d.baa).await.status, 409);
    assert_eq!(d.sink.paket.lock().unwrap().len(), 1);
    assert_eq!(jumlah(&d, "rekognisi").await, 10);
    // Mahasiswa melihat SKS yang sudah direkognisi.
    assert_eq!(lihat(&d, &d.mhs).await.json()["sks_direkognisi"], 40);
}

#[sqlx::test(migrations = "./migrations")]
async fn nilai_terposting_tidak_bisa_diubah_oleh_siapa_pun(pool: PgPool) {
    let d = dunia(pool).await;
    assert_eq!(posting(&d, &d.baa).await.status, 200);
    // Basis data: tidak ada UPDATE/DELETE pada rekognisi, penilaian, dan skor, dan tidak ada skor baru.
    for sql in [
        "UPDATE rekognisi SET nilai_huruf = 'A'",
        "UPDATE rekognisi SET sks = 1",
        "DELETE FROM rekognisi",
        "UPDATE penilaian SET nilai_semester = 100",
        "UPDATE penilaian SET status = 'ditetapkan'",
        "DELETE FROM penilaian",
        "UPDATE nilai_komponen SET skor = 100",
    ] {
        assert!(sqlx::query(sql).execute(&d.pool).await.is_err(), "{sql}");
    }
    let e = sqlx::query(
        "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id)
         SELECT p.id, 'X', 100, 1, p.ditetapkan_oleh FROM penilaian p LIMIT 1",
    )
    .execute(&d.pool)
    .await
    .unwrap_err()
    .to_string();
    assert!(e.contains("Koreksi Nilai"), "{e}");
    // API: pengisian skor dan penetapan ditolak (berkas sudah direkognisi / penilaian sudah terposting).
    let p: Uuid = sqlx::query_scalar("SELECT id FROM penilaian WHERE semester = 1")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let r = panggil(
        &d,
        "POST",
        &format!("/api/asesmen/penilaian/{p}/aksi"),
        &d.kaprodi,
        Some(json!({ "aksi": "tetapkan" })),
    )
    .await;
    assert_eq!(r.status, 409);
    let r = panggil(
        &d,
        "POST",
        &format!("/api/asesmen/berkas/{}/penilaian/1/nilai", d.berkas),
        &d.dosen,
        Some(json!({ "komponen": "X", "skor": 100 })),
    )
    .await;
    assert!(matches!(r.status.as_u16(), 403 | 409 | 422), "{}", r.status);
    assert_ne!(r.status.as_u16(), 200);
    // Nilai di rekognisi tetap seperti saat diposting.
    let huruf: Vec<String> = sqlx::query_scalar("SELECT DISTINCT nilai_huruf FROM rekognisi")
        .fetch_all(&d.pool)
        .await
        .unwrap();
    assert_eq!(huruf, vec!["A-".to_string()]);
}

#[sqlx::test(migrations = "./migrations")]
async fn prasyarat_belum_terpenuhi_ditolak_422_dengan_semua_alasan(pool: PgPool) {
    let d = dunia(pool).await;
    // Belum lunas + SKS bukan 40 + semester 2 belum ditetapkan, sekaligus.
    sqlx::query("ALTER TABLE tagihan DISABLE TRIGGER tagihan_dijaga")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE tagihan SET status = 'belum_lunas', dilunasi_pada = NULL, sumber_lunas = NULL",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query("ALTER TABLE tagihan ENABLE TRIGGER tagihan_dijaga")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE learning_agreement DISABLE TRIGGER la_jaga_status")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE learning_agreement SET status = 'diarsipkan'")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE learning_agreement ENABLE TRIGGER la_jaga_status")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE nilai_komponen DISABLE TRIGGER nilai_komponen_append_only")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM nilai_komponen WHERE penilaian_id IN (SELECT id FROM penilaian WHERE semester = 2)")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE nilai_komponen ENABLE TRIGGER nilai_komponen_append_only")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE penilaian DISABLE TRIGGER penilaian_dijaga")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM penilaian WHERE semester = 2")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE penilaian ENABLE TRIGGER penilaian_dijaga")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = posting(&d, &d.baa).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    let teks = r.json().to_string();
    for kata in ["semester 2", "belum lunas", "Learning Agreement"] {
        assert!(teks.contains(kata), "{kata}: {teks}");
    }
    assert_eq!(r.json()["kode"], "prasyarat_belum_terpenuhi");
    // Tidak ada yang berubah, sink tidak dipanggil, tampilan menunjukkan alasannya.
    assert_eq!(status_berkas(&d).await, "dinilai");
    assert_eq!(jumlah(&d, "rekognisi").await, 0);
    assert!(d.sink.paket.lock().unwrap().is_empty());
    let r = lihat(&d, &d.baa).await;
    assert_eq!(r.json()["siap"], false);
    assert_eq!(r.json()["boleh_posting"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn total_sks_harus_tepat_40(pool: PgPool) {
    let d = dunia(pool).await;
    sqlx::query("ALTER TABLE learning_agreement DISABLE TRIGGER la_jaga_status")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE learning_agreement SET status = 'diarsipkan'")
        .execute(&d.pool)
        .await
        .unwrap();
    let mk: Vec<_> = (1..=9)
        .map(|i| json!({ "kode": format!("MK{i}"), "nama": "X", "sks": 4 }))
        .collect();
    sqlx::query(
        "INSERT INTO learning_agreement (penempatan_id, versi, status, isi, hash_isi, cpl, mata_kuliah, alasan_amandemen, berlaku_pada)
         SELECT penempatan_id, 2, 'berlaku', 'Isi', sha256('y'::bytea), '[]'::jsonb, $1, 'amandemen', now() FROM learning_agreement LIMIT 1",
    )
    .bind(serde_json::Value::Array(mk))
    .execute(&d.pool)
    .await
    .unwrap();
    sqlx::query("ALTER TABLE learning_agreement ENABLE TRIGGER la_jaga_status")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = posting(&d, &d.baa).await;
    assert_eq!(r.status, 422);
    assert!(r.json().to_string().contains("36 SKS"), "{:?}", r.json());
}

#[sqlx::test(migrations = "./migrations")]
async fn aksi_rekognisi_hanya_baa_dan_hanya_dari_status_dinilai(pool: PgPool) {
    let d = dunia(pool).await;
    for sesi in [
        &d.kaprodi,
        &d.staf,
        &d.kepala,
        &d.keuangan,
        &d.dosen,
        &d.mhs,
    ] {
        assert_eq!(posting(&d, sesi).await.status, 403);
    }
    // Endpoint aksi umum tidak membuka jalan ke aksi ini (satu pintu).
    let r = panggil(
        &d,
        "POST",
        &format!("/api/berkas/{}/aksi", d.berkas),
        &d.baa,
        Some(json!({ "aksi": "rekognisi" })),
    )
    .await;
    assert_ne!(r.status.as_u16(), 200, "{:?}", r.json());
    assert_eq!(status_berkas(&d).await, "dinilai");
    // Berkas yang belum dinilai: urutan salah 409. (Mundurkan lewat pemilik skema, hanya untuk tes.)
    sqlx::query("ALTER TABLE berkas_immersion DISABLE TRIGGER USER")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE berkas_immersion SET status = 'berjalan'")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE berkas_immersion ENABLE TRIGGER USER")
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(posting(&d, &d.baa).await.status, 409);
    assert_eq!(jumlah(&d, "rekognisi").await, 0);
    assert_eq!(posting(&d, &d.baa).await.status, 409);
    let r = panggil(
        &d,
        "POST",
        &format!("/api/asesmen/berkas/{}/rekognisi/posting", Uuid::new_v4()),
        &d.baa,
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn sink_gagal_membatalkan_seluruh_posting(pool: PgPool) {
    let d = dunia(pool).await;
    d.sink.gagal.store(true, Ordering::SeqCst);
    let r = posting(&d, &d.baa).await;
    assert_eq!(r.status, 503);
    assert_eq!(status_berkas(&d).await, "dinilai");
    assert_eq!(jumlah(&d, "rekognisi").await, 0);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM penilaian WHERE status = 'ditetapkan'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        jumlah(&d, "jejak_audit WHERE aksi = 'posting_rekognisi'").await,
        0
    );
    // Setelah SIAKAD pulih, posting yang sama berhasil.
    d.sink.gagal.store(false, Ordering::SeqCst);
    assert_eq!(posting(&d, &d.baa).await.status, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn ekspor_berkas_menulis_csv_untuk_baa(pool: PgPool) {
    let d = dunia(pool).await;
    let folder = std::env::temp_dir().join(format!("ekspor-uji-{}", Uuid::new_v4()));
    let router = bangun_router(
        status(&d.pool, &[]).dengan_siakad_sink(Arc::new(EksporBerkas {
            folder: folder.clone(),
        })),
    );
    let r = kirim(
        &router,
        minta(
            "POST",
            &format!("/api/asesmen/berkas/{}/rekognisi/posting", d.berkas),
            Some(&d.baa),
            None,
        ),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let berkas = folder.join("rekognisi-Angkatan_2026-M1.csv");
    let isi = std::fs::read_to_string(&berkas).unwrap();
    let baris: Vec<&str> = isi.lines().collect();
    assert_eq!(baris[0], "nim,kode_mk,nama_mk,sks,nilai_huruf,bobot_mutu");
    assert_eq!(baris.len(), 11);
    assert!(
        baris[1].starts_with("M1,MK01,Mata Kuliah 1,4,A-,3,70"),
        "{}",
        baris[1]
    );
    let ref_db: String = sqlx::query_scalar("SELECT DISTINCT referensi_siakad FROM rekognisi")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(ref_db, "rekognisi-Angkatan_2026-M1.csv");
    std::fs::remove_dir_all(folder).ok();
}

#[sqlx::test(migrations = "./migrations")]
async fn cakupan_baca_dan_daftar_kerja(pool: PgPool) {
    let d = dunia(pool).await;
    for (sesi, kode) in [
        (&d.mhs, 200),
        (&d.mhs_lain, 403),
        (&d.kaprodi, 200),
        (&d.kaprodi_lain, 403),
        (&d.staf, 200),
        (&d.kepala, 200),
        (&d.baa, 200),
        (&d.dosen, 403),
        (&d.keuangan, 403),
    ] {
        assert_eq!(lihat(&d, sesi).await.status, kode);
    }
    // Hanya BAA yang melihat tombol posting.
    assert_eq!(lihat(&d, &d.staf).await.json()["boleh_posting"], false);
    let daftar = |q: &'static str| panggil(&d, "GET", q, &d.baa, None);
    let r = daftar("/api/asesmen/rekognisi").await;
    assert_eq!(r.json().as_array().unwrap().len(), 1);
    assert_eq!(r.json()[0]["siap"], true);
    assert_eq!(
        daftar("/api/asesmen/rekognisi?tampil=terposting")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar("/api/asesmen/rekognisi?tampil=aneh").await.status,
        422
    );
    for sesi in [&d.kaprodi, &d.mhs, &d.keuangan] {
        assert_eq!(
            panggil(&d, "GET", "/api/asesmen/rekognisi", sesi, None)
                .await
                .status,
            403
        );
    }
    posting(&d, &d.baa).await;
    assert_eq!(
        daftar("/api/asesmen/rekognisi")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar("/api/asesmen/rekognisi?tampil=terposting")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
