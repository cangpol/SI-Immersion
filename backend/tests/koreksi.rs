//! Tes M8 irisan D: Koreksi Nilai. Diajukan Kaprodi, diputus BAA (orang berbeda); hanya koreksi yang disetujui yang bisa
//! mengubah nilai terposting, selalu sebagai versi baru, dan dikirim ulang lewat SiakadSink. Butuh PostgreSQL.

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
use serde_json::{json, Value};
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
            Ok(format!("uji-{}-v{}.csv", paket.nim, paket.versi))
        })
    }
}

struct Dunia {
    pool: PgPool,
    sink: Arc<SinkUji>,
    berkas: Uuid,
    mhs: Sesi,
    dosen: Sesi,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    staf: Sesi,
    kepala: Sesi,
    keuangan: Sesi,
    baa: Sesi,
    /// Memegang peran Kaprodi sekaligus BAA.
    ganda: Sesi,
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
    let rubrik = json!({ "komponen": [
        { "nama": "Nilai Mitra", "bobot": 70, "penilai": "mentor" },
        { "nama": "Nilai Dosen", "bobot": 30, "penilai": "dosen" },
    ]});
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id, rubrik) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(skema)
    .bind(periode)
    .bind(rubrik)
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
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ('M1', 'M1', $1, 5, 3.5, 90, true, $2)",
    )
    .bind(prodi[0])
    .bind(mhs_id)
    .execute(&pool)
    .await
    .unwrap();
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
    .bind(Value::Array(mk))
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
    let (kaprodi_id, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kp@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    // Semester 1: Mitra 90, Dosen 70 = 84 (A-). Semester 2: Mitra 70, Dosen 90 = 76 (B+). Rata-rata 80 = A-.
    for (semester, mitra_skor, dosen_skor, nilai, huruf) in [
        (1_i16, 90.0_f64, 70.0_f64, 84.0_f64, "A-"),
        (2, 70.0, 90.0, 76.0, "B+"),
    ] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO penilaian (berkas_id, semester) VALUES ($1, $2) RETURNING id",
        )
        .bind(berkas)
        .bind(semester)
        .fetch_one(&pool)
        .await
        .unwrap();
        for (komponen, skor) in [("Nilai Mitra", mitra_skor), ("Nilai Dosen", dosen_skor)] {
            sqlx::query(
                "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id) VALUES ($1, $2, $3::float8::numeric, 1, $4)",
            )
            .bind(id)
            .bind(komponen)
            .bind(skor)
            .bind(kaprodi_id)
            .execute(&pool)
            .await
            .unwrap();
        }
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
    let (_, ganda) = pengguna_dengan_sesi(
        &pool,
        "ganda@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None), ("baa", None, None)],
    )
    .await;
    Dunia {
        pool,
        sink: Arc::new(SinkUji::default()),
        berkas,
        mhs,
        dosen,
        kaprodi,
        kaprodi_lain,
        staf,
        kepala,
        keuangan,
        baa,
        ganda,
    }
}

async fn panggil(d: &Dunia, metode: &str, path: &str, sesi: &Sesi, body: Option<Value>) -> Respons {
    let router = bangun_router(status(&d.pool, &[]).dengan_siakad_sink(d.sink.clone()));
    kirim(&router, minta(metode, path, Some(sesi), body)).await
}

async fn posting(d: &Dunia) {
    let r = panggil(
        d,
        "POST",
        &format!("/api/asesmen/berkas/{}/rekognisi/posting", d.berkas),
        &d.baa,
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
}

async fn ajukan_dengan(d: &Dunia, sesi: &Sesi, isi: Value) -> Respons {
    panggil(
        d,
        "POST",
        &format!("/api/asesmen/berkas/{}/koreksi", d.berkas),
        sesi,
        Some(isi),
    )
    .await
}

fn isi_sah() -> Value {
    json!({ "alasan": "Skor dosen semester 1 salah input", "perubahan": [{ "semester": 1, "komponen": "Nilai Dosen", "skor": 100 }, { "semester": 2, "komponen": "Nilai Mitra", "skor": 80 }] })
}

async fn ajukan(d: &Dunia) -> String {
    let r = ajukan_dengan(d, &d.kaprodi, isi_sah()).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    r.json()["id"].as_str().unwrap().to_string()
}

async fn putus(d: &Dunia, sesi: &Sesi, id: &str, aksi: &str, catatan: Option<&str>) -> Respons {
    panggil(
        d,
        "POST",
        &format!("/api/asesmen/koreksi/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi, "catatan": catatan })),
    )
    .await
}

async fn jumlah(d: &Dunia, kueri: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {kueri}"))
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn koreksi_disetujui_membuat_versi_baru_dan_memposting_ulang(pool: PgPool) {
    let d = dunia(pool).await;
    posting(&d).await;
    let r = ajukan_dengan(&d, &d.kaprodi, isi_sah()).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let id = r.json()["id"].as_str().unwrap().to_string();
    // Dampak dihitung server: semester 1 = 90 x 70% + 100 x 30% = 93; semester 2 = 80 x 70% + 90 x 30% = 83; akhir 88 = A.
    let dampak = &r.json()["dampak"];
    assert_eq!(
        (
            dampak["nilai_akhir_lama"].as_f64(),
            dampak["huruf_lama"].as_str()
        ),
        (Some(80.0), Some("A-"))
    );
    assert_eq!(
        (
            dampak["nilai_akhir_baru"].as_f64(),
            dampak["huruf_baru"].as_str()
        ),
        (Some(88.0), Some("A"))
    );
    assert_eq!(r.json()["perubahan"][0]["skor_lama"], 70.0);
    // Pengaju tidak melihat tombol putusan; BAA melihatnya.
    assert_eq!(r.json()["aksi_tersedia"].as_array().unwrap().len(), 0);
    let detail = panggil(
        &d,
        "GET",
        &format!("/api/asesmen/koreksi/{id}"),
        &d.baa,
        None,
    )
    .await;
    assert_eq!(detail.json()["aksi_tersedia"], json!(["setujui", "tolak"]));
    // Sebelum diputus, tidak ada yang berubah.
    assert_eq!(jumlah(&d, "nilai_komponen WHERE versi > 1").await, 0);

    let r = putus(&d, &d.baa, &id, "setujui", Some("Sesuai bukti dosen")).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "disetujui");
    assert_eq!(r.json()["aksi_tersedia"].as_array().unwrap().len(), 0);
    // Skor versi 2 baru; versi 1 tetap.
    let v: Vec<(i32, f64)> = sqlx::query_as(
        "SELECT n.versi, n.skor::float8 FROM nilai_komponen n JOIN penilaian p ON p.id = n.penilaian_id
         WHERE p.semester = 1 AND n.komponen = 'Nilai Dosen' ORDER BY n.versi",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(v, vec![(1, 70.0), (2, 100.0)]);
    let p: Vec<(i16, f64, String, i32)> = sqlx::query_as(
        "SELECT semester, nilai_semester::float8, nilai_huruf, versi_nilai FROM penilaian ORDER BY semester",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        p,
        vec![
            (1, 93.0, "A".to_string(), 2),
            (2, 83.0, "A-".to_string(), 2)
        ]
    );
    // Rekognisi: versi 1 tetap (A-), versi 2 untuk seluruh 10 mata kuliah (A).
    let r1: Vec<(i32, String, i64)> = sqlx::query_as(
        "SELECT versi, nilai_huruf, count(*) FROM rekognisi GROUP BY versi, nilai_huruf ORDER BY versi",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        r1,
        vec![(1, "A-".to_string(), 10), (2, "A".to_string(), 10)]
    );
    // Sink menerima paket versi 2 dengan nilai baru.
    let paket = d.sink.paket.lock().unwrap().clone();
    assert_eq!(paket.len(), 2);
    assert_eq!(
        (paket[1].versi, paket[1].nilai_akhir, paket[1].baris.len()),
        (2, 88.0, 10)
    );
    // Tampilan rekognisi mengikuti versi terbaru.
    let t = panggil(
        &d,
        "GET",
        &format!("/api/asesmen/berkas/{}/rekognisi", d.berkas),
        &d.mhs,
        None,
    )
    .await;
    assert_eq!(t.json()["rekognisi"][0]["nilai_huruf"], "A");
    assert_eq!(t.json()["rekognisi"][0]["versi"], 2);
    assert_eq!(t.json()["sks_direkognisi"], 40);
    // Riwayat, audit, dan pemberitahuan.
    assert_eq!(
        jumlah(&d, "riwayat_status WHERE entitas = 'koreksi_nilai'").await,
        2
    );
    assert_eq!(
        jumlah(
            &d,
            "jejak_audit WHERE aksi IN ('ajukan_koreksi_nilai', 'setujui_koreksi_nilai')"
        )
        .await,
        2
    );
    assert_eq!(jumlah(&d, "antrean_notifikasi WHERE jenis IN ('koreksi_diajukan', 'koreksi_diputus', 'nilai_dikoreksi')").await, 3);
    // Putusan ulang: urutan salah 409. Koreksi berikutnya menghasilkan versi 3 secara berurutan.
    assert_eq!(putus(&d, &d.baa, &id, "setujui", None).await.status, 409);
    let id2 = {
        let r = ajukan_dengan(&d, &d.kaprodi, json!({ "alasan": "Koreksi lanjutan", "perubahan": [{ "semester": 2, "komponen": "Nilai Mitra", "skor": 60 }] })).await;
        assert_eq!(r.status, 201, "{:?}", r.json());
        r.json()["id"].as_str().unwrap().to_string()
    };
    assert_eq!(putus(&d, &d.baa, &id2, "setujui", None).await.status, 200);
    assert_eq!(jumlah(&d, "rekognisi WHERE versi = 3").await, 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn pengajuan_dijaga_status_peran_cakupan_dan_isian(pool: PgPool) {
    let d = dunia(pool).await;
    // Nilai belum terposting: urutan salah 409.
    assert_eq!(ajukan_dengan(&d, &d.kaprodi, isi_sah()).await.status, 409);
    posting(&d).await;
    for sesi in [
        &d.baa,
        &d.staf,
        &d.kepala,
        &d.dosen,
        &d.keuangan,
        &d.mhs,
        &d.kaprodi_lain,
    ] {
        assert_eq!(ajukan_dengan(&d, sesi, isi_sah()).await.status, 403);
    }
    let kasus = [
        json!({ "alasan": "  ", "perubahan": [{ "semester": 1, "komponen": "Nilai Dosen", "skor": 100 }] }),
        json!({ "alasan": "x", "perubahan": [] }),
        json!({ "alasan": "x", "perubahan": [{ "semester": 1, "komponen": "Tidak Ada", "skor": 100 }] }),
        json!({ "alasan": "x", "perubahan": [{ "semester": 1, "komponen": "Nilai Dosen", "skor": 101 }] }),
        json!({ "alasan": "x", "perubahan": [{ "semester": 3, "komponen": "Nilai Dosen", "skor": 90 }] }),
        // Tidak mengubah apa pun (skor sekarang 70).
        json!({ "alasan": "x", "perubahan": [{ "semester": 1, "komponen": "Nilai Dosen", "skor": 70 }] }),
        json!({ "alasan": "x", "perubahan": [
            { "semester": 1, "komponen": "Nilai Dosen", "skor": 80 }, { "semester": 1, "komponen": "Nilai Dosen", "skor": 90 }] }),
    ];
    for k in kasus {
        assert_eq!(
            ajukan_dengan(&d, &d.kaprodi, k.clone()).await.status,
            422,
            "{k}"
        );
    }
    assert_eq!(jumlah(&d, "koreksi_nilai").await, 0);
    // Satu koreksi terbuka per berkas; setelah ditolak boleh mengajukan lagi.
    let id = ajukan(&d).await;
    assert_eq!(ajukan_dengan(&d, &d.kaprodi, isi_sah()).await.status, 409);
    assert_eq!(
        putus(&d, &d.baa, &id, "tolak", Some("Bukti belum ada"))
            .await
            .status,
        200
    );
    assert_eq!(ajukan_dengan(&d, &d.kaprodi, isi_sah()).await.status, 201);
}

#[sqlx::test(migrations = "./migrations")]
async fn putusan_hanya_baa_orang_lain_dan_tolak_wajib_catatan(pool: PgPool) {
    let d = dunia(pool).await;
    posting(&d).await;
    let id = ajukan(&d).await;
    for sesi in [
        &d.kaprodi,
        &d.staf,
        &d.kepala,
        &d.keuangan,
        &d.mhs,
        &d.dosen,
    ] {
        assert_eq!(putus(&d, sesi, &id, "setujui", None).await.status, 403);
    }
    // Orang yang memegang peran Kaprodi dan BAA tidak boleh memutus koreksinya sendiri.
    let r = ajukan_dengan(&d, &d.ganda, isi_sah()).await;
    assert_eq!(r.status, 409, "koreksi lain masih terbuka: {:?}", r.json());
    assert_eq!(
        putus(&d, &d.baa, &id, "tolak", Some("Cukup")).await.status,
        200
    );
    let sendiri = ajukan_dengan(&d, &d.ganda, isi_sah()).await;
    assert_eq!(sendiri.status, 201, "{:?}", sendiri.json());
    let sid = sendiri.json()["id"].as_str().unwrap().to_string();
    assert_eq!(putus(&d, &d.ganda, &sid, "setujui", None).await.status, 403);
    // Tolak tanpa catatan 422, tidak ada yang berubah; tolak dengan catatan sah.
    assert_eq!(putus(&d, &d.baa, &sid, "tolak", None).await.status, 422);
    assert_eq!(
        putus(&d, &d.baa, &sid, "tolak", Some("   ")).await.status,
        422
    );
    let r = putus(&d, &d.baa, &sid, "tolak", Some("Bukti tidak cukup")).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditolak");
    assert_eq!(r.json()["catatan_putusan"], "Bukti tidak cukup");
    assert_eq!(putus(&d, &d.baa, &sid, "setujui", None).await.status, 409);
    assert_eq!(
        putus(&d, &d.baa, &Uuid::new_v4().to_string(), "setujui", None)
            .await
            .status,
        404
    );
    // Penolakan tidak mengubah nilai.
    assert_eq!(jumlah(&d, "nilai_komponen WHERE versi > 1").await, 0);
    assert_eq!(jumlah(&d, "rekognisi WHERE versi > 1").await, 0);
    assert_eq!(d.sink.paket.lock().unwrap().len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn sink_gagal_membatalkan_persetujuan(pool: PgPool) {
    let d = dunia(pool).await;
    posting(&d).await;
    let id = ajukan(&d).await;
    d.sink.gagal.store(true, Ordering::SeqCst);
    assert_eq!(putus(&d, &d.baa, &id, "setujui", None).await.status, 503);
    let st: String = sqlx::query_scalar("SELECT status::text FROM koreksi_nilai")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(st, "diajukan");
    assert_eq!(jumlah(&d, "nilai_komponen WHERE versi > 1").await, 0);
    assert_eq!(jumlah(&d, "rekognisi WHERE versi > 1").await, 0);
    let p: Vec<f64> =
        sqlx::query_scalar("SELECT nilai_semester::float8 FROM penilaian ORDER BY semester")
            .fetch_all(&d.pool)
            .await
            .unwrap();
    assert_eq!(p, vec![84.0, 76.0]);
    // Setelah SIAKAD pulih, putusan yang sama berhasil.
    d.sink.gagal.store(false, Ordering::SeqCst);
    assert_eq!(putus(&d, &d.baa, &id, "setujui", None).await.status, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn tanpa_koreksi_disetujui_basis_data_menolak_semua_perubahan_nilai(pool: PgPool) {
    let d = dunia(pool).await;
    posting(&d).await;
    let galat = |r: Result<sqlx::postgres::PgQueryResult, sqlx::Error>| r.unwrap_err().to_string();
    let sisip_skor = |koreksi: Option<Uuid>| {
        sqlx::query(
            "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id, koreksi_id)
             SELECT p.id, 'Nilai Dosen', 100, 2, p.ditetapkan_oleh, $1 FROM penilaian p WHERE p.semester = 1",
        )
        .bind(koreksi)
    };
    // Tanpa koreksi sama sekali.
    let e = galat(sisip_skor(None).execute(&d.pool).await);
    assert!(e.contains("Koreksi Nilai"), "{e}");
    for sql in [
        "UPDATE penilaian SET nilai_semester = 100, nilai_huruf = 'A'",
        "UPDATE penilaian SET versi_nilai = 2",
        "UPDATE nilai_komponen SET skor = 100",
        "UPDATE rekognisi SET nilai_huruf = 'A'",
        "DELETE FROM rekognisi",
    ] {
        assert!(sqlx::query(sql).execute(&d.pool).await.is_err(), "{sql}");
    }
    // Koreksi yang baru diajukan (belum disetujui) tidak membuka kunci.
    let id: Uuid = ajukan(&d).await.parse().unwrap();
    let e = galat(sisip_skor(Some(id)).execute(&d.pool).await);
    assert!(e.contains("Koreksi Nilai"), "{e}");
    assert!(
        sqlx::query("UPDATE penilaian SET nilai_semester = 93, nilai_huruf = 'A', versi_nilai = 2, koreksi_terakhir_id = $1 WHERE semester = 1")
            .bind(id)
            .execute(&d.pool)
            .await
            .is_err()
    );
    let e = galat(
        sqlx::query(
            "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu, versi, koreksi_id, diposting_oleh, referensi_siakad)
             SELECT berkas_id, kode_mk, nama_mk, sks, 90, 'A', 4, 2, $1, diposting_oleh, 'x' FROM rekognisi LIMIT 1",
        )
        .bind(id)
        .execute(&d.pool)
        .await,
    );
    assert!(e.contains("Koreksi Nilai"), "{e}");
    // Pengajuan dan putusan sendiri tidak dapat diubah atau dihapus.
    for sql in [
        "UPDATE koreksi_nilai SET alasan = 'lain'",
        "DELETE FROM koreksi_nilai",
        "UPDATE koreksi_nilai_perubahan SET skor_baru = 99",
        "DELETE FROM koreksi_nilai_perubahan",
    ] {
        assert!(sqlx::query(sql).execute(&d.pool).await.is_err(), "{sql}");
    }
    // Pengaju tidak dapat memutus sendiri di basis data.
    assert!(
        sqlx::query("UPDATE koreksi_nilai SET status = 'disetujui', diputus_oleh = diajukan_oleh, diputus_pada = now()")
            .execute(&d.pool)
            .await
            .is_err()
    );
    // Setelah disetujui lewat jalur sah: koreksi terkunci dan tidak dapat dibalik.
    assert_eq!(
        putus(&d, &d.baa, &id.to_string(), "setujui", None)
            .await
            .status,
        200
    );
    assert!(
        sqlx::query("UPDATE koreksi_nilai SET status = 'ditolak', catatan_putusan = 'x'")
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE koreksi_nilai SET catatan_putusan = 'x'")
            .execute(&d.pool)
            .await
            .is_err()
    );
    // Versi rekognisi harus berurutan walau koreksi disetujui.
    let e = galat(
        sqlx::query(
            "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu, versi, koreksi_id, diposting_oleh, referensi_siakad)
             SELECT berkas_id, kode_mk, nama_mk, sks, 90, 'A', 4, 5, $1, diposting_oleh, 'x' FROM rekognisi LIMIT 1",
        )
        .bind(id)
        .execute(&d.pool)
        .await,
    );
    assert!(e.contains("berurutan"), "{e}");
}

#[sqlx::test(migrations = "./migrations")]
async fn cakupan_baca_daftar_dan_detail(pool: PgPool) {
    let d = dunia(pool).await;
    posting(&d).await;
    let id = ajukan(&d).await;
    for (sesi, kode) in [
        (&d.kaprodi, 200),
        (&d.baa, 200),
        (&d.staf, 200),
        (&d.kepala, 200),
        (&d.kaprodi_lain, 403),
        (&d.mhs, 403),
        (&d.dosen, 403),
        (&d.keuangan, 403),
    ] {
        let r = panggil(&d, "GET", &format!("/api/asesmen/koreksi/{id}"), sesi, None).await;
        assert_eq!(r.status, kode);
    }
    let daftar = |s: &Sesi, q: &str| {
        let (path, router) = (
            format!("/api/asesmen/koreksi{q}"),
            bangun_router(status(&d.pool, &[])),
        );
        let req = minta("GET", &path, Some(s), None);
        async move { kirim(&router, req).await }
    };
    assert_eq!(
        daftar(&d.kaprodi, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar(&d.baa, "?status=diajukan")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar(&d.baa, "?status=ditolak")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar(&d.kaprodi_lain, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(daftar(&d.baa, "?status=aneh").await.status, 422);
    for sesi in [&d.mhs, &d.dosen, &d.keuangan] {
        assert_eq!(daftar(sesi, "").await.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn ekspor_berkas_koreksi_tidak_menimpa_berkas_versi_lama(pool: PgPool) {
    let d = dunia(pool).await;
    let folder = std::env::temp_dir().join(format!("koreksi-uji-{}", Uuid::new_v4()));
    let router = bangun_router(
        status(&d.pool, &[]).dengan_siakad_sink(Arc::new(EksporBerkas {
            folder: folder.clone(),
        })),
    );
    let panggil_ekspor = |metode: &str, path: String, sesi: &Sesi, body: Option<Value>| {
        let req = minta(metode, &path, Some(sesi), body);
        let router = router.clone();
        async move { kirim(&router, req).await }
    };
    let r = panggil_ekspor(
        "POST",
        format!("/api/asesmen/berkas/{}/rekognisi/posting", d.berkas),
        &d.baa,
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let r = panggil_ekspor(
        "POST",
        format!("/api/asesmen/berkas/{}/koreksi", d.berkas),
        &d.kaprodi,
        Some(isi_sah()),
    )
    .await;
    let id = r.json()["id"].as_str().unwrap().to_string();
    let r = panggil_ekspor(
        "POST",
        format!("/api/asesmen/koreksi/{id}/aksi"),
        &d.baa,
        Some(json!({ "aksi": "setujui" })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let lama = std::fs::read_to_string(folder.join("rekognisi-Angkatan_2026-M1.csv")).unwrap();
    let baru =
        std::fs::read_to_string(folder.join("rekognisi-Angkatan_2026-M1-koreksi2.csv")).unwrap();
    assert!(lama.lines().nth(1).unwrap().contains(",A-,"), "{lama}");
    assert!(baru.lines().nth(1).unwrap().contains(",A,"), "{baru}");
    std::fs::remove_dir_all(folder).ok();
}
