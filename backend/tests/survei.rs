//! Tes M9 irisan A: instrumen survei, jawaban mahasiswa dan mitra, tracer, pagar basis data, dan pengingat. Butuh
//! PostgreSQL.

mod common;

use chrono::{Duration as Selang, Utc};
use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use immersion_backend::jobs::pengingat::jalankan_semua;
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    berkas: Uuid,
    berkas_draf: Uuid,
    staf: Sesi,
    kepala: Sesi,
    lpm: Sesi,
    kaprodi: Sesi,
    mhs: Sesi,
    mhs_lain: Sesi,
    pic: Sesi,
    pic_lain: Sesi,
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

async fn dunia(pool: PgPool) -> Dunia {
    let prodi: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('P1', 'P1', 'Fak 1') RETURNING id",
    )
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
             VALUES ($1, 'PKS/' || $2::text, current_date - 90, current_date + 300, 'berlaku')",
        )
        .bind(id)
        .bind(nama)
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
    let (mhs2_id, mhs_lain) = pengguna_dengan_sesi(
        &pool,
        "mhs2@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let mut berkas = Vec::new();
    for (nim, id) in [("M1", mhs_id), ("M2", mhs2_id)] {
        sqlx::query(
            "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
             VALUES ($1, $1, $2, 5, 3.5, 90, true, $3)",
        )
        .bind(nim)
        .bind(prodi)
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
        berkas.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
                 SELECT m.id, $2, $3 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
            )
            .bind(id)
            .bind(periode)
            .bind(program)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    for s in JALUR {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(berkas[0])
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai, tanggal_selesai)
         VALUES ($1, $2, current_date - 35, current_date + 200)",
    )
    .bind(berkas[0])
    .bind(lowongan)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE berkas_immersion SET status = 'selesai' WHERE id = $1")
        .bind(berkas[0])
        .execute(&pool)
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
    let (_, lpm) =
        pengguna_dengan_sesi(&pool, "lpm@uji.test", "kampus", &[("lpm", None, None)]).await;
    let (_, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kp@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi), None)],
    )
    .await;
    let (_, pic) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[0]))],
    )
    .await;
    let (_, pic_lain) = pengguna_dengan_sesi(
        &pool,
        "pic2@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra[1]))],
    )
    .await;
    Dunia {
        pool,
        periode,
        berkas: berkas[0],
        berkas_draf: berkas[1],
        staf,
        kepala,
        lpm,
        kaprodi,
        mhs,
        mhs_lain,
        pic,
        pic_lain,
    }
}

async fn buat(d: &Dunia, s: &Sesi, jenis: &str) -> Respons {
    panggil(
        &d.pool,
        "POST",
        "/api/outcome/survei/instrumen",
        s,
        Some(
            json!({ "periode_id": d.periode, "jenis": jenis, "judul": format!("Survei {jenis}") }),
        ),
    )
    .await
}

async fn tanya(d: &Dunia, instrumen: &str, body: Value) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/survei/instrumen/{instrumen}/pertanyaan"),
        &d.staf,
        Some(body),
    )
    .await
}

async fn buka(d: &Dunia, instrumen: &str, s: &Sesi) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/survei/instrumen/{instrumen}/aksi"),
        s,
        Some(json!({ "aksi": "buka" })),
    )
    .await
}

async fn jawab(d: &Dunia, instrumen: &str, berkas: Uuid, s: &Sesi, jawaban: Value) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/survei/instrumen/{instrumen}/berkas/{berkas}/jawaban"),
        s,
        Some(json!({ "jawaban": jawaban })),
    )
    .await
}

/// Instrumen terbuka dengan satu pertanyaan skala wajib dan satu teks opsional. Mengembalikan (id instrumen, id skala).
async fn instrumen_terbuka(d: &Dunia, jenis: &str) -> (String, String) {
    let r = buat(d, &d.staf, jenis).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let id = r.json()["id"].as_str().unwrap().to_string();
    let q1 = tanya(
        d,
        &id,
        json!({ "teks": "Seberapa puas Anda?", "tipe": "skala" }),
    )
    .await;
    assert_eq!(q1.status, 201, "{:?}", q1.json());
    let q2 = tanya(
        d,
        &id,
        json!({ "teks": "Saran", "tipe": "teks", "wajib": false }),
    )
    .await;
    assert_eq!(q2.status, 201);
    let r = buka(d, &id, &d.staf).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    (id, q1.json()["id"].as_str().unwrap().to_string())
}

#[sqlx::test(migrations = "./migrations")]
async fn biro_menyusun_lalu_membuka_dan_pertanyaan_terkunci(pool: PgPool) {
    let d = dunia(pool).await;
    let r = buat(&d, &d.staf, "mahasiswa").await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let id = r.json()["id"].as_str().unwrap().to_string();
    assert_eq!(r.json()["aksi_tersedia"], json!(["buka"]));

    // Satu instrumen per jenis per periode.
    assert_eq!(buat(&d, &d.kepala, "mahasiswa").await.status, 409);
    // Belum ada pertanyaan: tidak boleh dibuka, alasannya dijelaskan.
    let r = buka(&d, &id, &d.staf).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("paling sedikit satu pertanyaan"));

    let q = tanya(&d, &id, json!({ "teks": "Puas?", "tipe": "skala" })).await;
    assert_eq!(q.status, 201);
    // Tipe skala tidak boleh punya opsi; pilihan harus 2 sampai 10 opsi.
    assert_eq!(
        tanya(
            &d,
            &id,
            json!({ "teks": "x", "tipe": "skala", "opsi": ["a", "b"] })
        )
        .await
        .status,
        422
    );
    assert_eq!(
        tanya(
            &d,
            &id,
            json!({ "teks": "x", "tipe": "pilihan", "opsi": ["a"] })
        )
        .await
        .status,
        422
    );
    assert_eq!(
        tanya(&d, &id, json!({ "teks": "x", "tipe": "aneh" }))
            .await
            .status,
        422
    );

    // Pertanyaan draf boleh dihapus.
    let q2 = tanya(&d, &id, json!({ "teks": "Salah ketik", "tipe": "teks" })).await;
    let hapus = panggil(
        &d.pool,
        "DELETE",
        &format!(
            "/api/outcome/survei/pertanyaan/{}",
            q2.json()["id"].as_str().unwrap()
        ),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(hapus.status, 204);

    assert_eq!(buka(&d, &id, &d.kepala).await.status, 200);
    // Sudah dibuka: urutan salah 409, pertanyaan terkunci.
    assert_eq!(buka(&d, &id, &d.staf).await.status, 409);
    assert_eq!(
        tanya(&d, &id, json!({ "teks": "Baru", "tipe": "teks" }))
            .await
            .status,
        409
    );
    let hapus = panggil(
        &d.pool,
        "DELETE",
        &format!(
            "/api/outcome/survei/pertanyaan/{}",
            q.json()["id"].as_str().unwrap()
        ),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(hapus.status, 409);

    // Riwayat tercatat: buat lalu buka.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas = 'instrumen_survei' AND entitas_id = $1::text::uuid",
    )
    .bind(&id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn tracer_wajib_memuat_penanda_bekerja_atau_lanjut_studi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = buat(&d, &d.staf, "tracer").await.json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    tanya(&d, &id, json!({ "teks": "Komentar", "tipe": "teks" })).await;
    let r = buka(&d, &id, &d.staf).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("bekerja atau lanjut studi"));

    // Opsi positif harus bagian dari opsi.
    let salah = tanya(
        &d,
        &id,
        json!({ "teks": "Status?", "tipe": "pilihan", "opsi": ["Bekerja", "Mencari"], "opsi_positif": ["Kuliah"] }),
    )
    .await;
    assert_eq!(salah.status, 422);
    let benar = tanya(
        &d,
        &id,
        json!({ "teks": "Status?", "tipe": "pilihan", "opsi": ["Bekerja", "Lanjut studi", "Mencari"], "opsi_positif": ["Bekerja", "Lanjut studi"] }),
    )
    .await;
    assert_eq!(benar.status, 201, "{:?}", benar.json());
    assert_eq!(buka(&d, &id, &d.staf).await.status, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_lain_tidak_boleh_mengelola_instrumen(pool: PgPool) {
    let d = dunia(pool).await;
    for s in [&d.mhs, &d.pic, &d.kaprodi, &d.lpm] {
        assert_eq!(buat(&d, s, "mahasiswa").await.status, 403);
    }
    let (id, _) = instrumen_terbuka(&d, "mahasiswa").await;
    for s in [&d.mhs, &d.pic, &d.kaprodi, &d.lpm] {
        assert_eq!(buka(&d, &id, s).await.status, 403);
    }
    // Membaca: Biro dan LPM boleh; responden dan Kaprodi tidak.
    async fn baca(d: &Dunia, s: &Sesi) -> Respons {
        panggil(&d.pool, "GET", "/api/outcome/survei/instrumen", s, None).await
    }
    assert_eq!(baca(&d, &d.lpm).await.status, 200);
    assert_eq!(baca(&d, &d.staf).await.status, 200);
    assert_eq!(baca(&d, &d.mhs).await.status, 403);
    assert_eq!(baca(&d, &d.kaprodi).await.status, 403);
    // LPM tidak mendapat tombol buka.
    let r = baca(&d, &d.lpm).await;
    assert_eq!(r.json()[0]["boleh_ubah"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn mahasiswa_menjawab_sekali_dan_jawaban_tidak_bisa_diubah(pool: PgPool) {
    let d = dunia(pool).await;
    let (id, skala) = instrumen_terbuka(&d, "mahasiswa").await;

    // Tugas: berkas selesai muncul; pertanyaan tidak membocorkan opsi positif.
    let t = panggil(&d.pool, "GET", "/api/outcome/survei/tugas", &d.mhs, None).await;
    assert_eq!(t.status, 200);
    let tugas = t.json();
    assert_eq!(tugas.as_array().unwrap().len(), 1);
    assert_eq!(tugas[0]["sudah_diisi"], false);
    assert!(tugas[0]["pertanyaan"][0].get("opsi_positif").is_none());
    // Mahasiswa lain: berkasnya masih draf, tidak ada tugas.
    let t = panggil(
        &d.pool,
        "GET",
        "/api/outcome/survei/tugas",
        &d.mhs_lain,
        None,
    )
    .await;
    assert_eq!(t.json().as_array().unwrap().len(), 0);

    // Pertanyaan wajib kosong, skala di luar 1 sampai 5, pertanyaan asing, dan ganda semuanya ditolak 422.
    assert_eq!(
        jawab(&d, &id, d.berkas, &d.mhs, json!([])).await.status,
        422
    );
    assert_eq!(
        jawab(
            &d,
            &id,
            d.berkas,
            &d.mhs,
            json!([{ "pertanyaan_id": skala, "skala": 9 }])
        )
        .await
        .status,
        422
    );
    assert_eq!(
        jawab(
            &d,
            &id,
            d.berkas,
            &d.mhs,
            json!([{ "pertanyaan_id": Uuid::new_v4(), "skala": 3 }])
        )
        .await
        .status,
        422
    );
    assert_eq!(
        jawab(
            &d,
            &id,
            d.berkas,
            &d.mhs,
            json!([{ "pertanyaan_id": skala, "skala": 3 }, { "pertanyaan_id": skala, "skala": 4 }])
        )
        .await
        .status,
        422
    );
    // Satu pertanyaan dijawab dengan dua bentuk sekaligus.
    assert_eq!(
        jawab(
            &d,
            &id,
            d.berkas,
            &d.mhs,
            json!([{ "pertanyaan_id": skala, "skala": 3, "teks": "x" }])
        )
        .await
        .status,
        422
    );

    let r = jawab(
        &d,
        &id,
        d.berkas,
        &d.mhs,
        json!([{ "pertanyaan_id": skala, "skala": 4 }]),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    // Menjawab ulang ditolak 409.
    assert_eq!(
        jawab(
            &d,
            &id,
            d.berkas,
            &d.mhs,
            json!([{ "pertanyaan_id": skala, "skala": 5 }])
        )
        .await
        .status,
        409
    );
    let t = panggil(&d.pool, "GET", "/api/outcome/survei/tugas", &d.mhs, None).await;
    assert_eq!(t.json()[0]["sudah_diisi"], true);

    // Pagar basis data: jawaban tidak dapat diubah atau dihapus oleh siapa pun.
    let ubah = sqlx::query("UPDATE jawaban_butir SET skala = 1")
        .execute(&d.pool)
        .await;
    assert!(ubah.is_err());
    let hapus = sqlx::query("DELETE FROM jawaban_survei")
        .execute(&d.pool)
        .await;
    assert!(hapus.is_err());
    // Audit tercatat dengan responden sebagai pelaku.
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'kirim_jawaban_survei'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_responden_yang_sah_dan_di_dalam_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    let (mhs_inst, mhs_q) = instrumen_terbuka(&d, "mahasiswa").await;
    let (mitra_inst, mitra_q) = instrumen_terbuka(&d, "mitra").await;
    let isi = |q: &str| json!([{ "pertanyaan_id": q, "skala": 4 }]);

    // Mahasiswa lain tidak boleh menjawab untuk berkas orang lain (tanpa "input atas nama").
    assert_eq!(
        jawab(&d, &mhs_inst, d.berkas, &d.mhs_lain, isi(&mhs_q))
            .await
            .status,
        403
    );
    // Peran tidak sesuai jenis: mahasiswa pada survei mitra dan PIC pada survei mahasiswa.
    assert_eq!(
        jawab(&d, &mitra_inst, d.berkas, &d.mhs, isi(&mitra_q))
            .await
            .status,
        403
    );
    assert_eq!(
        jawab(&d, &mhs_inst, d.berkas, &d.pic, isi(&mhs_q))
            .await
            .status,
        403
    );
    // Pegawai Biro dan Kaprodi bukan responden.
    assert_eq!(
        jawab(&d, &mhs_inst, d.berkas, &d.staf, isi(&mhs_q))
            .await
            .status,
        403
    );
    assert_eq!(
        jawab(&d, &mhs_inst, d.berkas, &d.kaprodi, isi(&mhs_q))
            .await
            .status,
        403
    );
    // PIC mitra lain di luar cakupan.
    assert_eq!(
        jawab(&d, &mitra_inst, d.berkas, &d.pic_lain, isi(&mitra_q))
            .await
            .status,
        403
    );
    // PIC mitra yang menempatkan peserta boleh; tugasnya muncul, PIC mitra lain tidak melihat tugas.
    let t = panggil(&d.pool, "GET", "/api/outcome/survei/tugas", &d.pic, None).await;
    assert_eq!(t.json().as_array().unwrap().len(), 1);
    let t = panggil(
        &d.pool,
        "GET",
        "/api/outcome/survei/tugas",
        &d.pic_lain,
        None,
    )
    .await;
    assert_eq!(t.json().as_array().unwrap().len(), 0);
    let r = jawab(&d, &mitra_inst, d.berkas, &d.pic, isi(&mitra_q)).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let peran: String = sqlx::query_scalar(
        "SELECT peran::text FROM jawaban_survei WHERE instrumen_id = $1::text::uuid",
    )
    .bind(&mitra_inst)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(peran, "pic_mitra");
}

#[sqlx::test(migrations = "./migrations")]
async fn survei_menunggu_waktunya_dan_tracer_menunggu_rekognisi(pool: PgPool) {
    let d = dunia(pool).await;
    let (mhs_inst, mhs_q) = instrumen_terbuka(&d, "mahasiswa").await;
    let isi = |q: &str| json!([{ "pertanyaan_id": q, "skala": 4 }]);
    // Berkas masih draf: belum waktunya (409).
    assert_eq!(
        jawab(&d, &mhs_inst, d.berkas_draf, &d.mhs_lain, isi(&mhs_q))
            .await
            .status,
        409
    );

    // Tracer: berkas selesai belum cukup; harus direkognisi.
    let tracer = buat(&d, &d.staf, "tracer").await.json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let q = tanya(
        &d,
        &tracer,
        json!({ "teks": "Status?", "tipe": "pilihan", "opsi": ["Bekerja", "Mencari"], "opsi_positif": ["Bekerja"] }),
    )
    .await
    .json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(buka(&d, &tracer, &d.staf).await.status, 200);
    let tracer_isi = json!([{ "pertanyaan_id": q, "pilihan": "Bekerja" }]);
    let r = jawab(&d, &tracer, d.berkas, &d.mhs, tracer_isi.clone()).await;
    assert_eq!(r.status, 409);
    assert!(r.json()["pesan"].as_str().unwrap().contains("Direkognisi"));
    for s in ["dinilai", "direkognisi"] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    // Pilihan di luar opsi ditolak; yang sah diterima.
    let salah = json!([{ "pertanyaan_id": q, "pilihan": "Tidak ada" }]);
    assert_eq!(
        jawab(&d, &tracer, d.berkas, &d.mhs, salah).await.status,
        422
    );
    assert_eq!(
        jawab(&d, &tracer, d.berkas, &d.mhs, tracer_isi)
            .await
            .status,
        201
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn instrumen_draf_belum_bisa_dijawab_dan_pagar_basis_data_menjaganya(pool: PgPool) {
    let d = dunia(pool).await;
    let id = buat(&d, &d.staf, "mahasiswa").await.json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let q = tanya(&d, &id, json!({ "teks": "Puas?", "tipe": "skala" }))
        .await
        .json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = jawab(
        &d,
        &id,
        d.berkas,
        &d.mhs,
        json!([{ "pertanyaan_id": q, "skala": 3 }]),
    )
    .await;
    assert_eq!(r.status, 409);
    // Basis data menolak jawaban untuk instrumen yang belum dibuka walau API dilewati.
    let langsung = sqlx::query(
        "INSERT INTO jawaban_survei (instrumen_id, berkas_id, responden_id, peran)
         SELECT $1::text::uuid, $2, p.id, 'mahasiswa' FROM pengguna p LIMIT 1",
    )
    .bind(&id)
    .bind(d.berkas)
    .execute(&d.pool)
    .await;
    assert!(langsung.is_err());
    // Sesudah dibuka, instrumen tidak dapat diubah judulnya atau dibuka ulang lewat SQL.
    buka(&d, &id, &d.staf).await;
    assert!(sqlx::query("UPDATE instrumen_survei SET judul = 'Lain'")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(
        sqlx::query("UPDATE instrumen_survei SET dibuka_pada = now() + interval '1 day'")
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("UPDATE pertanyaan_survei SET teks = 'Lain'")
        .execute(&d.pool)
        .await
        .is_err());
}

async fn notifikasi_survei(d: &Dunia) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'survei'")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn undangan_dan_dua_pengingat_berhenti_setelah_menjawab(pool: PgPool) {
    let d = dunia(pool).await;
    let (mhs_inst, mhs_q) = instrumen_terbuka(&d, "mahasiswa").await;
    instrumen_terbuka(&d, "mitra").await;
    let sekarang = Utc::now();

    // Undangan: mahasiswa dan PIC mitra yang menempatkannya; PIC mitra lain tidak diundang. Idempoten.
    let h = jalankan_semua(&d.pool, sekarang + Selang::minutes(5))
        .await
        .unwrap();
    assert_eq!(h.pengingat_survei, 2);
    assert_eq!(
        jalankan_semua(&d.pool, sekarang + Selang::minutes(6))
            .await
            .unwrap()
            .pengingat_survei,
        0
    );
    assert_eq!(notifikasi_survei(&d).await, 2);

    // Pengingat pertama pada hari ke-8, kedua pada hari ke-13; sesudah 14 hari tidak ada lagi.
    assert_eq!(
        jalankan_semua(&d.pool, sekarang + Selang::days(8))
            .await
            .unwrap()
            .pengingat_survei,
        2
    );
    assert_eq!(
        jalankan_semua(&d.pool, sekarang + Selang::days(8))
            .await
            .unwrap()
            .pengingat_survei,
        0
    );

    // Mahasiswa menjawab: pengingat kedua hanya untuk PIC mitra.
    let r = jawab(
        &d,
        &mhs_inst,
        d.berkas,
        &d.mhs,
        json!([{ "pertanyaan_id": mhs_q, "skala": 5 }]),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(
        jalankan_semua(&d.pool, sekarang + Selang::days(13))
            .await
            .unwrap()
            .pengingat_survei,
        1
    );
    assert_eq!(
        jalankan_semua(&d.pool, sekarang + Selang::days(15))
            .await
            .unwrap()
            .pengingat_survei,
        0
    );
    assert_eq!(notifikasi_survei(&d).await, 5);
    // Semua pengingat bertaut ke modul Outcome.
    let tautan: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'survei' AND tautan = '/modul/outcome'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(tautan, 5);
}

#[sqlx::test(migrations = "./migrations")]
async fn pembangkit_yang_baru_menyala_hanya_mengirim_tahap_terakhir(pool: PgPool) {
    let d = dunia(pool).await;
    instrumen_terbuka(&d, "mahasiswa").await;
    // Baru berjalan pada hari ke-13: satu pesan (pengingat terakhir), bukan tiga.
    let h = jalankan_semua(&d.pool, Utc::now() + Selang::days(13))
        .await
        .unwrap();
    assert_eq!(h.pengingat_survei, 1);
    let pesan: String =
        sqlx::query_scalar("SELECT pesan FROM antrean_notifikasi WHERE jenis = 'survei'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert!(pesan.starts_with("Pengingat terakhir"), "{pesan}");
}
