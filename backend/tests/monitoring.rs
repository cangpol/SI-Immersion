//! Tes M7 Monitoring, irisan A: Kasus. Aksi sah, urutan salah 409, peran salah 403, di luar cakupan 403, penanggung jawab
//! menurut RACI, intervensi dan pindah tempat lewat kasus, eskalasi tanpa ganti penanggung jawab, dan pagar basis data.
//! Butuh PostgreSQL.

mod common;

use axum::{body::Body, http::Request};
use common::{kirim, panggil, pengguna_dengan_sesi, status, Sesi};
use immersion_backend::{app::bangun_router, integrations::penyimpanan::Penyimpanan};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    toko: Penyimpanan,
    mitra: Uuid,
    berkas: Uuid,
    mhs: Sesi,
    mhs_lain: Sesi,
    mentor: Sesi,
    mentor_lain: Sesi,
    dosen: Sesi,
    pic: Sesi,
    staf: Sesi,
    kepala: Sesi,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    kemahasiswaan: Sesi,
    kerja_sama: Sesi,
    kaprodi_id: Uuid,
    kerja_sama_id: Uuid,
    kemahasiswaan_id: Uuid,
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
    let (kaprodi_id, kaprodi) = pengguna_dengan_sesi(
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
    let (kemahasiswaan_id, kemahasiswaan) = pengguna_dengan_sesi(
        &pool,
        "kemahasiswaan@uji.test",
        "kampus",
        &[("biro_kemahasiswaan", None, None)],
    )
    .await;
    let (kerja_sama_id, kerja_sama) = pengguna_dengan_sesi(
        &pool,
        "bks@uji.test",
        "kampus",
        &[("biro_kerja_sama", None, None)],
    )
    .await;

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

    Dunia {
        pool,
        toko: Penyimpanan::memori(),
        mitra: mitra[0],
        berkas,
        mhs,
        mhs_lain,
        mentor,
        mentor_lain,
        dosen,
        pic,
        staf,
        kepala,
        kaprodi,
        kaprodi_lain,
        kemahasiswaan,
        kerja_sama,
        kaprodi_id,
        kerja_sama_id,
        kemahasiswaan_id,
    }
}

async fn buka(d: &Dunia, sesi: &Sesi, jenis: &str) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/berkas/{}/kasus", d.berkas),
        sesi,
        Some(json!({ "jenis": jenis, "judul": "Mahasiswa sering tidak masuk", "uraian": "Tiga hari berturut-turut tanpa kabar." })),
    )
    .await
}

async fn kasus_dibuka(d: &Dunia, jenis: &str) -> String {
    let r = buka(d, &d.mhs, jenis).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    r.json()["id"].as_str().unwrap().to_string()
}

async fn aksi(d: &Dunia, sesi: &Sesi, id: &str, isi: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/kasus/{id}/aksi"),
        sesi,
        Some(isi),
    )
    .await
}

async fn status_kasus(d: &Dunia, id: &str) -> String {
    sqlx::query_scalar::<_, String>("SELECT status::text FROM kasus WHERE id = $1::uuid")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn status_berkas(d: &Dunia) -> String {
    sqlx::query_scalar::<_, String>("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

fn triase(pj: Uuid) -> Value {
    json!({ "aksi": "triase", "penanggung_jawab_id": pj })
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_yang_terlibat_di_dalam_cakupan_bisa_membuka_kasus(pool: PgPool) {
    let d = dunia(pool).await;
    // Sah: mahasiswa pemilik, Dosen Pembimbing, Mentor penempatan, Staf Biro, Kepala Biro (satu per jenis).
    for (sesi, jenis) in [
        (&d.mhs, "akademik"),
        (&d.dosen, "nonakademik"),
        (&d.mentor, "mitra"),
    ] {
        let r = buka(&d, sesi, jenis).await;
        assert_eq!(r.status, 201, "{:?}", r.json());
        assert_eq!(r.json()["status"], "dibuka");
        assert_eq!(r.json()["tingkat"], 1);
    }
    // Di luar cakupan atau peran: 403.
    for sesi in [
        &d.mhs_lain,
        &d.mentor_lain,
        &d.pic,
        &d.kaprodi,
        &d.kemahasiswaan,
    ] {
        let r = buka(&d, sesi, "akademik").await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Isian tidak sah: 422. (Jenis lain agar tidak bentrok dengan kasus berjalan.)
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/berkas/{}/kasus", d.berkas),
        &d.staf,
        Some(json!({ "jenis": "akademik", "judul": "  ", "uraian": "x" })),
    )
    .await;
    assert_eq!(r.status, 422);
}

#[sqlx::test(migrations = "./migrations")]
async fn satu_kasus_berjalan_per_jenis_dan_berkas_harus_dalam_pelaksanaan(pool: PgPool) {
    let d = dunia(pool).await;
    kasus_dibuka(&d, "akademik").await;
    let r = buka(&d, &d.mhs, "akademik").await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    // Jenis lain tetap boleh.
    assert_eq!(buka(&d, &d.mhs, "nonakademik").await.status, 201);
    // Berkas yang belum ditempatkan: 409.
    let belum: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, b.periode_id, b.program_id FROM mahasiswa_siakad m, berkas_immersion b
         WHERE m.nim = 'M2' AND b.id = $1 RETURNING id",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/berkas/{belum}/kasus"),
        &d.mhs_lain,
        Some(json!({ "jenis": "akademik", "judul": "J", "uraian": "U" })),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
}

#[sqlx::test(migrations = "./migrations")]
async fn alur_penuh_triase_tangani_selesaikan_tutup_dengan_intervensi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;

    let r = aksi(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "triase", "penanggung_jawab_id": d.kaprodi_id, "buka_intervensi": true }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditriase");
    assert_eq!(r.json()["penanggung_jawab"]["id"], d.kaprodi_id.to_string());
    assert_eq!(status_berkas(&d).await, "intervensi");

    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        200
    );
    let r = aksi(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "selesaikan", "tindakan": "Mahasiswa dipanggil dan dibuat rencana kehadiran." }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "selesai");
    // Berkas tetap Intervensi sampai penanggung jawab menutup kasus.
    assert_eq!(status_berkas(&d).await, "intervensi");

    let r = aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tutup" })).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditutup");
    assert_eq!(
        status_berkas(&d).await,
        "berjalan",
        "berkas kembali ke Berjalan setelah kasus ditutup"
    );

    // Riwayat lengkap dan berurutan.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/kasus/{id}"),
        &d.kaprodi,
        None,
    )
    .await;
    let aksi_riwayat: Vec<String> = r.json()["riwayat"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["aksi"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        aksi_riwayat,
        ["buka", "triase", "tangani", "selesaikan", "tutup"]
    );
    // Kasus baru jenis yang sama sekarang boleh dibuka lagi.
    assert_eq!(buka(&d, &d.mhs, "akademik").await.status, 201);
}

#[sqlx::test(migrations = "./migrations")]
async fn penanggung_jawab_mengikuti_jenis_menurut_raci(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;
    // Calon akademik hanya Kaprodi prodi mahasiswa.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/kasus/{id}/calon-penanggung-jawab"),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    let calon: Vec<String> = r
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(calon, [d.kaprodi_id.to_string()]);
    // Selain Staf Biro: 403.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/kasus/{id}/calon-penanggung-jawab"),
        &d.mhs,
        None,
    )
    .await;
    assert_eq!(r.status, 403);

    // Penanggung jawab yang bukan pemegang peran jenis itu: 422, kasus tetap Dibuka.
    for pj in [
        Some(d.kemahasiswaan_id),
        Some(d.kerja_sama_id),
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM pengguna WHERE email = 'kaprodi2@uji.test'")
            .fetch_optional(&d.pool)
            .await
            .unwrap(),
        None,
    ] {
        let isi = match pj {
            Some(p) => triase(p),
            None => json!({ "aksi": "triase" }),
        };
        let r = aksi(&d, &d.staf, &id, isi).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    assert_eq!(status_kasus(&d, &id).await, "dibuka");

    // Koreksi jenis saat triase mengganti peran penanggung jawab.
    let r = aksi(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "triase", "jenis": "nonakademik", "penanggung_jawab_id": d.kemahasiswaan_id }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["jenis"], "nonakademik");

    // Jenis mitra: Biro Kerja Sama.
    let m = kasus_dibuka(&d, "mitra").await;
    assert_eq!(
        aksi(&d, &d.staf, &m, triase(d.kerja_sama_id)).await.status,
        200
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_salah_dan_di_luar_cakupan_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;
    // Triase hanya Staf Biro: pembuka, Kepala Biro, dan penanggung jawab calon tidak bisa.
    for sesi in [&d.mhs, &d.kepala, &d.kaprodi] {
        let r = aksi(&d, sesi, &id, triase(d.kaprodi_id)).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Di luar cakupan: tidak ikut melihat kasus, apa pun aksinya.
    for sesi in [
        &d.mhs_lain,
        &d.mentor,
        &d.mentor_lain,
        &d.pic,
        &d.kaprodi_lain,
    ] {
        let r = aksi(&d, sesi, &id, json!({ "aksi": "eskalasi", "alasan": "x" })).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
        let r = panggil(
            &d.pool,
            "GET",
            &format!("/api/monitoring/kasus/{id}"),
            sesi,
            None,
        )
        .await;
        assert_eq!(r.status, 403);
    }
    assert_eq!(status_kasus(&d, &id).await, "dibuka");

    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        200
    );
    // Tangani dan tutup hanya penanggung jawab: Staf, Kepala Biro, mahasiswa, dan Dosen tidak bisa atas namanya.
    for sesi in [&d.staf, &d.kepala, &d.mhs, &d.dosen] {
        let r = aksi(&d, sesi, &id, json!({ "aksi": "tangani" })).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        200
    );
    // Selesaikan hanya Staf Biro; penanggung jawab tidak bisa menyelesaikannya sendiri.
    let r = aksi(
        &d,
        &d.kaprodi,
        &id,
        json!({ "aksi": "selesaikan", "tindakan": "x" }),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json());
    assert_eq!(status_kasus(&d, &id).await, "ditangani");
}

#[sqlx::test(migrations = "./migrations")]
async fn urutan_salah_ditolak_409_dan_isian_wajib_422(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;
    // Dari Dibuka belum ada penanggung jawab: aksinya 403 untuk siapa pun kecuali Staf; Staf pun hanya triase.
    let r = aksi(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "selesaikan", "tindakan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        200
    );
    // Triase dua kali.
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        409
    );
    // Selesaikan sebelum ditangani, tutup sebelum selesai.
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            &id,
            json!({ "aksi": "selesaikan", "tindakan": "x" })
        )
        .await
        .status,
        409
    );
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tutup" }))
            .await
            .status,
        409
    );
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        200
    );
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        409
    );
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tutup" }))
            .await
            .status,
        409
    );
    // Selesaikan tanpa tindakan: 422.
    let r = aksi(&d, &d.staf, &id, json!({ "aksi": "selesaikan" })).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            &id,
            json!({ "aksi": "selesaikan", "tindakan": "Sudah ditindaklanjuti." })
        )
        .await
        .status,
        200
    );
    // Setelah ditutup tidak ada aksi lagi.
    assert_eq!(
        aksi(&d, &d.kaprodi, &id, json!({ "aksi": "tutup" }))
            .await
            .status,
        200
    );
    for isi in [
        json!({ "aksi": "tangani" }),
        json!({ "aksi": "tutup" }),
        json!({ "aksi": "eskalasi", "alasan": "x" }),
    ] {
        assert_eq!(aksi(&d, &d.kaprodi, &id, isi).await.status, 409);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn intervensi_gagal_membatalkan_triase_seluruhnya(pool: PgPool) {
    let d = dunia(pool).await;
    // Berkas sudah Intervensi (kasus lain yang membukanya): buka_intervensi kedua ditolak mesin status.
    let id = kasus_dibuka(&d, "akademik").await;
    sqlx::query("UPDATE berkas_immersion SET status = 'intervensi' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = aksi(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "triase", "penanggung_jawab_id": d.kaprodi_id, "buka_intervensi": true }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(
        status_kasus(&d, &id).await,
        "dibuka",
        "triase ikut dibatalkan"
    );
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'kasus_ditugaskan'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 0, "tidak ada notifikasi untuk triase yang dibatalkan");
}

#[sqlx::test(migrations = "./migrations")]
async fn pindah_tempat_hanya_lewat_penanggung_jawab_dan_menutup_kasus(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "mitra").await;
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            &id,
            json!({ "aksi": "triase", "penanggung_jawab_id": d.kerja_sama_id, "buka_intervensi": true })
        )
        .await
        .status,
        200
    );
    let pindah = json!({ "aksi": "pindah_tempat", "alasan": "Mentor tidak lagi tersedia dan mitra tidak merespons." });
    // Belum ditangani: 409. Peran salah: 403.
    assert_eq!(
        aksi(&d, &d.kerja_sama, &id, pindah.clone()).await.status,
        409
    );
    assert_eq!(
        aksi(&d, &d.kerja_sama, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        200
    );
    for sesi in [&d.staf, &d.kepala, &d.mhs] {
        assert_eq!(aksi(&d, sesi, &id, pindah.clone()).await.status, 403);
    }
    // Penanggung jawab kasus lain jenis (Kemahasiswaan) tidak bisa memakai kasus ini.
    assert_eq!(
        aksi(&d, &d.kemahasiswaan, &id, pindah.clone()).await.status,
        403
    );
    // Alasan wajib.
    let r = aksi(&d, &d.kerja_sama, &id, json!({ "aksi": "pindah_tempat" })).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert_eq!(status_berkas(&d).await, "intervensi");

    let r = aksi(&d, &d.kerja_sama, &id, pindah).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditutup");
    assert!(r.json()["tindakan"]
        .as_str()
        .unwrap()
        .contains("Pindah tempat"));
    assert_eq!(status_berkas(&d).await, "matching");
    let aktif: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(aktif, 0, "penempatan lama ditutup");
}

#[sqlx::test(migrations = "./migrations")]
async fn pindah_tempat_dari_berjalan_ditolak_dan_kasus_tidak_ikut_tertutup(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "mitra").await;
    // Tanpa intervensi berkas tetap Berjalan; pindah tempat memang tidak tersedia dari Berjalan.
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kerja_sama_id)).await.status,
        200
    );
    assert_eq!(
        aksi(&d, &d.kerja_sama, &id, json!({ "aksi": "tangani" }))
            .await
            .status,
        200
    );
    let r = aksi(
        &d,
        &d.kerja_sama,
        &id,
        json!({ "aksi": "pindah_tempat", "alasan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(status_kasus(&d, &id).await, "ditangani");
    assert_eq!(status_berkas(&d).await, "berjalan");
}

#[sqlx::test(migrations = "./migrations")]
async fn eskalasi_menaikkan_tingkat_satu_kali_tanpa_mengganti_penanggung_jawab(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        200
    );
    // Alasan wajib; mahasiswa tidak bisa.
    assert_eq!(
        aksi(&d, &d.staf, &id, json!({ "aksi": "eskalasi" }))
            .await
            .status,
        422
    );
    assert_eq!(
        aksi(
            &d,
            &d.mhs,
            &id,
            json!({ "aksi": "eskalasi", "alasan": "x" })
        )
        .await
        .status,
        403
    );
    let r = aksi(
        &d,
        &d.kaprodi,
        &id,
        json!({ "aksi": "eskalasi", "alasan": "Mahasiswa belum juga dihubungi." }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["tingkat"], 2);
    assert_eq!(
        r.json()["status"],
        "ditriase",
        "eskalasi bukan perpindahan status"
    );
    assert_eq!(r.json()["penanggung_jawab"]["id"], d.kaprodi_id.to_string());
    // Sekali saja.
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            &id,
            json!({ "aksi": "eskalasi", "alasan": "lagi" })
        )
        .await
        .status,
        409
    );
    // Kepala Biro diberi tahu; tetap satu kasus.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'kasus_eskalasi' AND penerima_peran = 'kepala_biro_immersion'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    let kasus: i64 = sqlx::query_scalar("SELECT count(*) FROM kasus")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(kasus, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn daftar_kasus_disaring_menurut_keterlibatan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await; // dibuka mahasiswa
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        200
    );
    assert_eq!(buka(&d, &d.mentor, "mitra").await.status, 201); // dibuka Mentor

    async fn jumlah(d: &Dunia, sesi: &Sesi) -> usize {
        let r = panggil(&d.pool, "GET", "/api/monitoring/kasus", sesi, None).await;
        assert_eq!(r.status, 200);
        r.json().as_array().unwrap().len()
    }
    assert_eq!(jumlah(&d, &d.staf).await, 2);
    assert_eq!(jumlah(&d, &d.kepala).await, 2);
    assert_eq!(
        jumlah(&d, &d.mhs).await,
        2,
        "mahasiswa melihat kasus tentang berkasnya"
    );
    assert_eq!(jumlah(&d, &d.dosen).await, 2, "Dosen Pembimbing berkas itu");
    assert_eq!(
        jumlah(&d, &d.kaprodi).await,
        1,
        "Kaprodi hanya yang ia tanggung"
    );
    assert_eq!(jumlah(&d, &d.mentor).await, 1, "Mentor hanya yang ia buka");
    assert_eq!(jumlah(&d, &d.kaprodi_lain).await, 0);
    assert_eq!(jumlah(&d, &d.mhs_lain).await, 0);
    assert_eq!(jumlah(&d, &d.pic).await, 0);
    let r = panggil(
        &d.pool,
        "GET",
        "/api/monitoring/kasus?status=sembarang",
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 422);
}

#[sqlx::test(migrations = "./migrations")]
async fn pagar_basis_data_menjaga_kasus(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kasus_dibuka(&d, "akademik").await;
    assert_eq!(
        aksi(&d, &d.staf, &id, triase(d.kaprodi_id)).await.status,
        200
    );
    let uid: Uuid = id.parse().unwrap();
    // Penanggung jawab tidak bisa diganti, status tidak bisa melompat, isi awal tidak bisa diubah, tidak bisa dihapus.
    for sql in [
        format!(
            "UPDATE kasus SET penanggung_jawab_id = '{}' WHERE id = $1",
            d.kerja_sama_id
        ),
        "UPDATE kasus SET status = 'selesai', tindakan = 'x' WHERE id = $1".into(),
        "UPDATE kasus SET judul = 'Diubah' WHERE id = $1".into(),
        "DELETE FROM kasus WHERE id = $1".into(),
    ] {
        let r = sqlx::query(&sql).bind(uid).execute(&d.pool).await;
        assert!(r.is_err(), "harus ditolak basis data: {sql}");
    }
    assert!(sqlx::query("TRUNCATE kasus")
        .execute(&d.pool)
        .await
        .is_err());
    // Status "dibuka" wajib tanpa penanggung jawab, dan sebaliknya.
    let r = sqlx::query(
        "INSERT INTO kasus (berkas_id, jenis, judul, uraian, penanggung_jawab_id) VALUES ($1, 'mitra', 'J', 'U', $2)",
    )
    .bind(d.berkas)
    .bind(d.kaprodi_id)
    .execute(&d.pool)
    .await;
    assert!(r.is_err());
}

// ===============================================================================================================
// Irisan B: kunjungan, berita acara, dan progress report

const PDF: &[u8] = b"%PDF-1.7\n1 0 obj << >> endobj\n%%EOF\n";

/// Tanggal WIB menurut server, digeser `n` hari (TTTT-BB-HH).
async fn hari(d: &Dunia, n: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Jakarta')::date + $1::int, 'YYYY-MM-DD')",
    )
    .bind(n)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn id_pengguna(d: &Dunia, email: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM pengguna WHERE email = $1")
        .bind(email)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn jadwalkan(d: &Dunia, sesi: &Sesi, isi: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        "/api/monitoring/kunjungan",
        sesi,
        Some(isi),
    )
    .await
}

/// Kunjungan berkas dengan petugas Dosen Pembimbing pada tanggal `n` hari dari sekarang.
async fn kunjungan_berkas(d: &Dunia, n: i32) -> String {
    let dosen = id_pengguna(d, "dosen@uji.test").await;
    let r = jadwalkan(
        d,
        &d.staf,
        json!({ "berkas_id": d.berkas, "tanggal": hari(d, n).await, "petugas_id": dosen, "tujuan": "Meninjau pekerjaan mahasiswa di lokasi" }),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    r.json()["id"].as_str().unwrap().to_string()
}

async fn aksi_kunjungan(d: &Dunia, sesi: &Sesi, id: &str, isi: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/kunjungan/{id}/aksi"),
        sesi,
        Some(isi),
    )
    .await
}

async fn lihat_kunjungan(d: &Dunia, sesi: &Sesi, id: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/kunjungan/{id}"),
        sesi,
        None,
    )
    .await
}

async fn unggah_lampiran(d: &Dunia, sesi: &Sesi, id: &str, isi: &[u8]) -> common::Respons {
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/monitoring/kunjungan/{id}/lampiran?nama=BA%20Kunjungan.pdf"
        ))
        .header("cookie", format!("sesi={}; csrf={}", sesi.token, sesi.csrf))
        .header("x-csrf-token", sesi.csrf.as_str())
        .header("content-type", "application/octet-stream")
        .body(Body::from(isi.to_vec()))
        .unwrap();
    kirim(
        &bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone())),
        req,
    )
    .await
}

async fn unduh_lampiran(d: &Dunia, sesi: &Sesi, id: &str) -> common::Respons {
    kirim(
        &bangun_router(status(&d.pool, &[]).dengan_penyimpanan(d.toko.clone())),
        common::http::minta(
            "GET",
            &format!("/api/monitoring/kunjungan/{id}/lampiran"),
            Some(sesi),
            None,
        ),
    )
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_staf_biro_menjadwalkan_dengan_tujuan_petugas_dan_tanggal_sah(pool: PgPool) {
    let d = dunia(pool).await;
    let dosen = id_pengguna(&d, "dosen@uji.test").await;
    let staf = id_pengguna(&d, "staf@uji.test").await;
    let besok = hari(&d, 1).await;
    let isi = |target: Value, petugas: Uuid, tanggal: &str| {
        let mut v =
            json!({ "tanggal": tanggal, "petugas_id": petugas, "tujuan": "Meninjau lokasi" });
        v.as_object_mut()
            .unwrap()
            .extend(target.as_object().unwrap().clone());
        v
    };
    // Sah: kunjungan berkas dengan petugas Dosen Pembimbing berkas itu atau Staf; kunjungan mitra dengan Staf.
    for (target, petugas) in [
        (json!({ "berkas_id": d.berkas }), dosen),
        (json!({ "berkas_id": d.berkas }), staf),
        (json!({ "mitra_id": d.mitra }), staf),
    ] {
        let r = jadwalkan(&d, &d.staf, isi(target, petugas, &besok)).await;
        assert_eq!(r.status, 201, "{:?}", r.json());
        assert_eq!(r.json()["status"], "dijadwalkan");
        assert_eq!(r.json()["petugas"]["id"], petugas.to_string());
    }
    // Peran lain tidak bisa menjadwalkan (Kepala Biro pun tidak: A-nya Biro, R-nya Staf).
    for sesi in [&d.kepala, &d.mhs, &d.mentor, &d.dosen, &d.kaprodi, &d.pic] {
        let r = jadwalkan(
            &d,
            sesi,
            isi(json!({ "berkas_id": d.berkas }), staf, &besok),
        )
        .await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Isian tidak sah: dua tujuan, tanpa tujuan, tanggal lampau atau rusak, petugas yang tidak berwenang.
    let kemarin = hari(&d, -1).await;
    for (v, nama) in [
        (
            isi(
                json!({ "berkas_id": d.berkas, "mitra_id": d.mitra }),
                staf,
                &besok,
            ),
            "dua tujuan",
        ),
        (isi(json!({}), staf, &besok), "tanpa tujuan"),
        (
            isi(json!({ "berkas_id": d.berkas }), staf, &kemarin),
            "tanggal lampau",
        ),
        (
            isi(json!({ "berkas_id": d.berkas }), staf, "03/12/2026"),
            "format tanggal",
        ),
        (
            isi(json!({ "berkas_id": d.berkas }), d.kaprodi_id, &besok),
            "petugas Kaprodi",
        ),
        (
            isi(json!({ "mitra_id": d.mitra }), dosen, &besok),
            "Dosen untuk kunjungan mitra",
        ),
    ] {
        let r = jadwalkan(&d, &d.staf, v).await;
        assert_eq!(r.status, 422, "{nama}: {:?}", r.json());
    }
    let r = jadwalkan(
        &d,
        &d.staf,
        isi(json!({ "mitra_id": Uuid::new_v4() }), staf, &besok),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn kunjungan_berkas_yang_belum_berjalan_ditolak_409(pool: PgPool) {
    let d = dunia(pool).await;
    let staf = id_pengguna(&d, "staf@uji.test").await;
    let belum: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, b.periode_id, b.program_id FROM mahasiswa_siakad m, berkas_immersion b
         WHERE m.nim = 'M2' AND b.id = $1 RETURNING id",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let r = jadwalkan(
        &d,
        &d.staf,
        json!({ "berkas_id": belum, "tanggal": hari(&d, 1).await, "petugas_id": staf, "tujuan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
}

#[sqlx::test(migrations = "./migrations")]
async fn jadwal_diberitahukan_ke_pihak_terkait_selain_pelaku(pool: PgPool) {
    let d = dunia(pool).await;
    kunjungan_berkas(&d, 2).await;
    let penerima: Vec<String> = sqlx::query_scalar(
        "SELECT p.email FROM antrean_notifikasi n JOIN pengguna p ON p.id = n.penerima_pengguna_id
         WHERE n.jenis = 'kunjungan_dijadwalkan' ORDER BY p.email",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    // Petugas (Dosen), mahasiswa, Mentor penempatan, dan PIC mitra itu; bukan Staf pelaku dan bukan mitra lain.
    assert_eq!(
        penerima,
        [
            "dosen@uji.test",
            "mentor@uji.test",
            "mhs@uji.test",
            "pic@uji.test"
        ]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_petugas_menyelesaikan_dengan_berita_acara_dan_urutan_dijaga(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 0).await; // hari ini
    let ba = json!({ "aksi": "selesaikan", "ringkasan": "Mahasiswa bekerja sesuai rencana.", "temuan": "Perlu akses basis data lebih cepat." });
    // Bukan petugas: 403, termasuk Staf yang menjadwalkan dan Kepala Biro.
    for sesi in [&d.staf, &d.kepala, &d.kaprodi, &d.mhs, &d.mentor] {
        let r = aksi_kunjungan(&d, sesi, &id, ba.clone()).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Di luar cakupan: 403 juga.
    for sesi in [&d.mhs_lain, &d.mentor_lain, &d.kaprodi_lain] {
        assert_eq!(aksi_kunjungan(&d, sesi, &id, ba.clone()).await.status, 403);
    }
    // Ringkasan wajib: 422.
    let r = aksi_kunjungan(&d, &d.dosen, &id, json!({ "aksi": "selesaikan" })).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    // Sah.
    let r = aksi_kunjungan(&d, &d.dosen, &id, ba.clone()).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "selesai");
    assert_eq!(r.json()["ringkasan"], "Mahasiswa bekerja sesuai rencana.");
    // Urutan salah: selesai dua kali, batal setelah selesai, lampiran setelah selesai: 409.
    assert_eq!(aksi_kunjungan(&d, &d.dosen, &id, ba).await.status, 409);
    let r = aksi_kunjungan(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "batalkan", "alasan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(unggah_lampiran(&d, &d.dosen, &id, PDF).await.status, 409);
    let aksi_riwayat: Vec<String> = sqlx::query_scalar(
        "SELECT aksi FROM riwayat_status WHERE entitas = 'kunjungan' AND entitas_id = $1::uuid ORDER BY id",
    )
    .bind(&id)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(aksi_riwayat, ["jadwalkan", "selesaikan"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn berita_acara_belum_bisa_diisi_sebelum_hari_kunjungan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 3).await;
    let r = aksi_kunjungan(
        &d,
        &d.dosen,
        &id,
        json!({ "aksi": "selesaikan", "ringkasan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    // Aksi yang tersedia mengikuti harinya.
    let r = lihat_kunjungan(&d, &d.dosen, &id).await;
    assert_eq!(r.json()["aksi_tersedia"], json!([]));
    let id2 = kunjungan_berkas(&d, 0).await;
    let r = lihat_kunjungan(&d, &d.dosen, &id2).await;
    assert_eq!(r.json()["aksi_tersedia"], json!(["selesaikan"]));
}

#[sqlx::test(migrations = "./migrations")]
async fn pembatalan_hanya_staf_dengan_alasan_dan_ubah_jadwal_berarti_buat_baru(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 2).await;
    for sesi in [&d.dosen, &d.kepala, &d.mhs, &d.mentor] {
        let r = aksi_kunjungan(&d, sesi, &id, json!({ "aksi": "batalkan", "alasan": "x" })).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    assert_eq!(
        aksi_kunjungan(&d, &d.staf, &id, json!({ "aksi": "batalkan" }))
            .await
            .status,
        422
    );
    let r = aksi_kunjungan(
        &d,
        &d.staf,
        &id,
        json!({ "aksi": "batalkan", "alasan": "Mitra sedang audit." }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "dibatalkan");
    assert_eq!(r.json()["alasan_batal"], "Mitra sedang audit.");
    // Setelah dibatalkan tidak bisa diselesaikan, dan pihak terkait diberi tahu.
    let r = aksi_kunjungan(
        &d,
        &d.dosen,
        &id,
        json!({ "aksi": "selesaikan", "ringkasan": "x" }),
    )
    .await;
    assert_eq!(r.status, 409);
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'kunjungan_dibatalkan'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(n >= 3);
    // Jadwal pengganti boleh dibuat.
    kunjungan_berkas(&d, 4).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn isi_berita_acara_hanya_untuk_yang_berwenang_dan_jadwal_untuk_pihak_terkait(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 0).await;
    let r = aksi_kunjungan(&d, &d.dosen, &id, json!({ "aksi": "selesaikan", "ringkasan": "Rahasia ringkasan.", "temuan": "Rahasia temuan." })).await;
    assert_eq!(r.status, 200);
    // Berwenang membaca berita acara: Staf, Kepala, petugas (Dosen berkas), Kaprodi prodi mahasiswa.
    for sesi in [&d.staf, &d.kepala, &d.dosen, &d.kaprodi] {
        let r = lihat_kunjungan(&d, sesi, &id).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        assert_eq!(r.json()["boleh_lihat_berita_acara"], true);
        assert_eq!(r.json()["ringkasan"], "Rahasia ringkasan.");
        assert_eq!(r.json()["temuan"], "Rahasia temuan.");
    }
    // Hanya jadwal: mahasiswa yang dikunjungi, Mentor penempatan, PIC mitra.
    for sesi in [&d.mhs, &d.mentor, &d.pic] {
        let r = lihat_kunjungan(&d, sesi, &id).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        assert_eq!(r.json()["boleh_lihat_berita_acara"], false);
        assert!(r.json()["ringkasan"].is_null() && r.json()["temuan"].is_null());
        assert_eq!(r.json()["status"], "selesai");
    }
    // Tidak terkait sama sekali: 403.
    for sesi in [&d.mhs_lain, &d.mentor_lain, &d.kaprodi_lain] {
        assert_eq!(lihat_kunjungan(&d, sesi, &id).await.status, 403);
    }
    // Daftar disaring dengan aturan yang sama.
    async fn jumlah(d: &Dunia, sesi: &Sesi) -> usize {
        let r = panggil(&d.pool, "GET", "/api/monitoring/kunjungan", sesi, None).await;
        assert_eq!(r.status, 200);
        r.json().as_array().unwrap().len()
    }
    for (sesi, n) in [
        (&d.staf, 1),
        (&d.kepala, 1),
        (&d.dosen, 1),
        (&d.mhs, 1),
        (&d.mentor, 1),
        (&d.pic, 1),
        (&d.mhs_lain, 0),
        (&d.mentor_lain, 0),
        (&d.kaprodi_lain, 0),
    ] {
        assert_eq!(jumlah(&d, sesi).await, n);
    }
    // Kunjungan ke mitra: seluruh Mentor dan PIC mitra itu melihat jadwalnya; mitra lain tidak.
    let staf = id_pengguna(&d, "staf@uji.test").await;
    let r = jadwalkan(
        &d,
        &d.staf,
        json!({ "mitra_id": d.mitra, "tanggal": hari(&d, 5).await, "petugas_id": staf, "tujuan": "Evaluasi kerja sama" }),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(jumlah(&d, &d.mentor).await, 2);
    assert_eq!(jumlah(&d, &d.pic).await, 2);
    assert_eq!(jumlah(&d, &d.mentor_lain).await, 0);
    assert_eq!(
        jumlah(&d, &d.mhs).await,
        1,
        "mahasiswa hanya kunjungan ke berkasnya"
    );
    let r = panggil(
        &d.pool,
        "GET",
        "/api/monitoring/kunjungan?status=sembarang",
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 422);
}

#[sqlx::test(migrations = "./migrations")]
async fn lampiran_berita_acara_diunggah_petugas_diganti_dan_diunduh_berwenang(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 0).await;
    // Hanya petugas.
    for sesi in [&d.staf, &d.kepala, &d.mhs, &d.mentor] {
        assert_eq!(unggah_lampiran(&d, sesi, &id, PDF).await.status, 403);
    }
    assert_eq!(unggah_lampiran(&d, &d.mhs_lain, &id, PDF).await.status, 403);
    // Isi tidak sah: kosong, bukan PDF/PNG/JPEG (mis. berkas eksekusi atau teks).
    assert_eq!(unggah_lampiran(&d, &d.dosen, &id, b"").await.status, 422);
    assert_eq!(
        unggah_lampiran(&d, &d.dosen, &id, b"MZ\x90\x00 bukan dokumen")
            .await
            .status,
        422
    );
    assert_eq!(
        unggah_lampiran(&d, &d.dosen, &id, b"hanya teks biasa")
            .await
            .status,
        422
    );
    // Terlalu besar: 413.
    let besar = vec![b'%'; 5 * 1024 * 1024 + 1];
    assert_eq!(unggah_lampiran(&d, &d.dosen, &id, &besar).await.status, 413);
    // Sah, lalu diganti.
    let r = unggah_lampiran(&d, &d.dosen, &id, PDF).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["jenis_isi"], "application/pdf");
    let kunci1: String =
        sqlx::query_scalar("SELECT kunci_lampiran FROM kunjungan WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert!(
        kunci1.starts_with("kunjungan/") && !kunci1.contains("BA"),
        "nama objek acak, bukan nama asli"
    );
    assert_eq!(unggah_lampiran(&d, &d.dosen, &id, PDF).await.status, 201);
    let kunci2: String =
        sqlx::query_scalar("SELECT kunci_lampiran FROM kunjungan WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_ne!(kunci1, kunci2);
    assert!(
        d.toko.ambil(&kunci1).await.is_err(),
        "lampiran lama dihapus dari penyimpanan"
    );
    assert!(d.toko.ambil(&kunci2).await.is_ok());

    // Unduh: hanya yang berhak membaca berita acara; pembukaan tercatat.
    for sesi in [&d.staf, &d.kepala, &d.dosen, &d.kaprodi] {
        let r = unduh_lampiran(&d, sesi, &id).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        assert_eq!(r.json()["berlaku_detik"], 300);
    }
    for sesi in [&d.mhs, &d.mentor, &d.pic, &d.mhs_lain, &d.kaprodi_lain] {
        assert_eq!(unduh_lampiran(&d, sesi, &id).await.status, 403);
    }
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'unduh_lampiran_kunjungan'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 4);
    // Kunjungan tanpa lampiran: 404.
    let lain = kunjungan_berkas(&d, 3).await;
    assert_eq!(unduh_lampiran(&d, &d.staf, &lain).await.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn pagar_basis_data_menjaga_kunjungan(pool: PgPool) {
    let d = dunia(pool).await;
    let id = kunjungan_berkas(&d, 0).await;
    let uid: Uuid = id.parse().unwrap();
    for sql in [
        "UPDATE kunjungan SET tanggal = tanggal + 1 WHERE id = $1",
        "UPDATE kunjungan SET petugas_id = dijadwalkan_oleh WHERE id = $1",
        "DELETE FROM kunjungan WHERE id = $1",
    ] {
        assert!(
            sqlx::query(sql).bind(uid).execute(&d.pool).await.is_err(),
            "{sql}"
        );
    }
    assert!(sqlx::query("TRUNCATE kunjungan")
        .execute(&d.pool)
        .await
        .is_err());
    // Selesai tanpa ringkasan, dan dua tujuan sekaligus, ditolak CHECK.
    assert!(sqlx::query(
        "UPDATE kunjungan SET status = 'selesai', selesai_pada = now() WHERE id = $1"
    )
    .bind(uid)
    .execute(&d.pool)
    .await
    .is_err());
    let r = sqlx::query(
        "INSERT INTO kunjungan (berkas_id, mitra_id, tanggal, petugas_id, tujuan, dijadwalkan_oleh)
         SELECT $1, $2, current_date, id, 'x', id FROM pengguna LIMIT 1",
    )
    .bind(d.berkas)
    .bind(d.mitra)
    .execute(&d.pool)
    .await;
    assert!(r.is_err());
    // Setelah selesai tidak ada yang bisa berubah lagi.
    aksi_kunjungan(
        &d,
        &d.dosen,
        &id,
        json!({ "aksi": "selesaikan", "ringkasan": "Selesai." }),
    )
    .await;
    assert!(
        sqlx::query("UPDATE kunjungan SET temuan = 'diubah' WHERE id = $1")
            .bind(uid)
            .execute(&d.pool)
            .await
            .is_err()
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Progress report

async fn isi_laporan(d: &Dunia, sesi: &Sesi, bulan: &str, nilai: i32) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/berkas/{}/progress-report", d.berkas),
        sesi,
        Some(json!({ "bulan": bulan, "nilai_formatif": nilai, "ringkasan": "Kinerja baik dan disiplin.", "catatan": "Perlu lebih proaktif." })),
    )
    .await
}

async fn bulan(d: &Dunia, selisih: i32) -> String {
    sqlx::query_scalar(
        "SELECT to_char(date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta') + ($1::int || ' month')::interval, 'YYYY-MM')",
    )
    .bind(selisih)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_mentor_penempatan_mengisi_progress_report_dan_koreksi_menjadi_versi_baru(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let ini = bulan(&d, 0).await;
    let r = isi_laporan(&d, &d.mentor, &ini, 80).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["versi"], 1);
    assert_eq!(r.json()["nilai_formatif"], 80);
    // Siapa pun selain Mentor penempatan: 403.
    for sesi in [
        &d.dosen,
        &d.staf,
        &d.kepala,
        &d.kaprodi,
        &d.mhs,
        &d.pic,
        &d.mentor_lain,
        &d.mhs_lain,
    ] {
        let r = isi_laporan(&d, sesi, &ini, 10).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Isi ulang = versi 2; daftar hanya menampilkan versi terbaru, versi lama tetap di basis data.
    let r = isi_laporan(&d, &d.mentor, &ini, 65).await;
    assert_eq!(r.status, 201);
    assert_eq!(r.json()["versi"], 2);
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/berkas/{}/progress-report", d.berkas),
        &d.mentor,
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    let laporan = r.json()["laporan"].as_array().unwrap().clone();
    assert_eq!(laporan.len(), 1);
    assert_eq!(laporan[0]["nilai_formatif"], 65);
    assert_eq!(laporan[0]["versi"], 2);
    assert_eq!(r.json()["bulan_berjalan"], ini);
    assert_eq!(r.json()["boleh_mengisi"], true);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM progress_report")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    // Pagar basis data: tidak bisa diubah atau dihapus.
    assert!(
        sqlx::query("UPDATE progress_report SET nilai_formatif = 100")
            .execute(&d.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("DELETE FROM progress_report")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(sqlx::query("TRUNCATE progress_report")
        .execute(&d.pool)
        .await
        .is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn isian_progress_report_dan_status_berkas_divalidasi(pool: PgPool) {
    let d = dunia(pool).await;
    let ini = bulan(&d, 0).await;
    // Bulan di masa depan, sebelum penempatan (mulai 35 hari lalu), dan format rusak.
    for (b, nama) in [
        (bulan(&d, 1).await, "bulan depan"),
        (bulan(&d, -3).await, "sebelum penempatan"),
        ("2026/11".to_string(), "format"),
        ("bulan ini".to_string(), "bukan tanggal"),
    ] {
        let r = isi_laporan(&d, &d.mentor, &b, 70).await;
        assert_eq!(r.status, 422, "{nama}: {:?}", r.json());
    }
    for nilai in [-1, 101] {
        assert_eq!(isi_laporan(&d, &d.mentor, &ini, nilai).await.status, 422);
    }
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/monitoring/berkas/{}/progress-report", d.berkas),
        &d.mentor,
        Some(json!({ "bulan": ini, "nilai_formatif": 70, "ringkasan": "   " })),
    )
    .await;
    assert_eq!(r.status, 422);
    // Batas nilai yang sah: 0 dan 100.
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 0).await.status, 201);
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 100).await.status, 201);
}

#[sqlx::test(migrations = "./migrations")]
async fn progress_report_butuh_berkas_dalam_pelaksanaan(pool: PgPool) {
    let d = dunia(pool).await;
    let ini = bulan(&d, 0).await;
    sqlx::query("UPDATE berkas_immersion SET status = 'intervensi' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    assert_eq!(
        isi_laporan(&d, &d.mentor, &ini, 70).await.status,
        201,
        "Intervensi tetap pelaksanaan"
    );
    // Penempatan ditutup (pindah tempat): Mentor lama tidak lagi Mentor penempatan aktif.
    sqlx::query("UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'uji' WHERE berkas_id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = isi_laporan(&d, &d.mentor, &ini, 70).await;
    assert_eq!(r.status, 403, "{:?}", r.json());
}

#[sqlx::test(migrations = "./migrations")]
async fn baca_progress_report_menurut_peran_dan_bulan_belum_diisi_diturunkan(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/monitoring/berkas/{}/progress-report", d.berkas);
    for sesi in [&d.mentor, &d.dosen, &d.kaprodi, &d.staf, &d.kepala] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 200);
    }
    // Mahasiswa tidak melihat nilai formatif; yang di luar cakupan juga 403.
    for sesi in [&d.mhs, &d.mhs_lain, &d.pic, &d.kaprodi_lain, &d.mentor_lain] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 403);
    }
    // Penempatan mulai 35 hari lalu: bulan lalu pasti sudah lewat dan belum diisi.
    let lalu = bulan(&d, -1).await;
    let r = panggil(&d.pool, "GET", &url, &d.dosen, None).await;
    let belum: Vec<String> = r.json()["bulan_belum_diisi"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_str().unwrap().to_string())
        .collect();
    assert!(belum.contains(&lalu), "{belum:?}");
    assert!(
        !belum.contains(&bulan(&d, 0).await),
        "bulan berjalan belum jatuh tempo"
    );
    assert_eq!(
        r.json()["boleh_mengisi"],
        false,
        "Dosen tidak boleh mengisi"
    );
    // Setelah bulan lalu diisi, hilang dari daftar belum diisi.
    assert_eq!(isi_laporan(&d, &d.mentor, &lalu, 75).await.status, 201);
    let r = panggil(&d.pool, "GET", &url, &d.mentor, None).await;
    let belum: Vec<String> = r.json()["bulan_belum_diisi"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_str().unwrap().to_string())
        .collect();
    assert!(!belum.contains(&lalu));
    assert_eq!(r.json()["laporan"][0]["bulan"], lalu);
    assert_eq!(r.json()["boleh_mengisi"], true);
}

async fn tugas_progress_report(d: &Dunia, sesi: &Sesi) -> Vec<Value> {
    let r = panggil(&d.pool, "GET", "/api/pelaksanaan/antrean", sesi, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["jenis"] == "progress_report")
        .cloned()
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn antrean_mentor_menurunkan_progress_report_yang_belum_diisi(pool: PgPool) {
    let d = dunia(pool).await;
    let lalu = bulan(&d, -1).await;
    let tugas = tugas_progress_report(&d, &d.mentor).await;
    assert!(
        tugas
            .iter()
            .any(|t| t["judul"] == format!("Progress report {lalu}")),
        "{tugas:?}"
    );
    assert!(tugas
        .iter()
        .all(|t| t["sebagai"] == "mentor_mitra" && t["berkas_id"] == d.berkas.to_string()));
    // Dosen dan Mentor lain tidak melihatnya.
    assert!(tugas_progress_report(&d, &d.dosen).await.is_empty());
    assert!(tugas_progress_report(&d, &d.mentor_lain).await.is_empty());
    // Setelah diisi, bulan itu hilang dari antrean.
    assert_eq!(isi_laporan(&d, &d.mentor, &lalu, 80).await.status, 201);
    let tugas = tugas_progress_report(&d, &d.mentor).await;
    assert!(!tugas
        .iter()
        .any(|t| t["judul"] == format!("Progress report {lalu}")));
}

#[sqlx::test(migrations = "./migrations")]
async fn pagar_basis_data_progress_report_menolak_nilai_di_luar_rentang_dan_bulan_bukan_awal_bulan(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let pe: Uuid = sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let mentor = id_pengguna(&d, "mentor@uji.test").await;
    for (bulan, nilai) in [("2026-11-01", 101), ("2026-11-15", 80), ("2026-11-01", -1)] {
        let r = sqlx::query(
            "INSERT INTO progress_report (berkas_id, penempatan_id, bulan, versi, nilai_formatif, ringkasan, diisi_oleh)
             VALUES ($1, $2, $3::date, 1, $4, 'x', $5)",
        )
        .bind(d.berkas)
        .bind(pe)
        .bind(bulan)
        .bind(nilai)
        .bind(mentor)
        .execute(&d.pool)
        .await;
        assert!(r.is_err(), "{bulan} {nilai}");
    }
}

// ===============================================================================================================
// Irisan C: ambang dan peringatan dini

async fn periode_id(d: &Dunia) -> Uuid {
    sqlx::query_scalar("SELECT periode_id FROM berkas_immersion WHERE id = $1")
        .bind(d.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn atur_ambang(d: &Dunia, sesi: &Sesi, periode: Uuid, isi: Value) -> common::Respons {
    panggil(
        &d.pool,
        "PUT",
        &format!("/api/monitoring/periode/{periode}/ambang"),
        sesi,
        Some(isi),
    )
    .await
}

async fn ambil_ambang(d: &Dunia, sesi: &Sesi, periode: Uuid) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/periode/{periode}/ambang"),
        sesi,
        None,
    )
    .await
}

fn ambang_isi(logbook: i32, nilai: i32, hadir: i32) -> Value {
    json!({ "logbook_telat_maks": logbook, "nilai_formatif_min": nilai, "kehadiran_min_persen": hadir })
}

async fn peringatan(d: &Dunia, sesi: &Sesi) -> Vec<Value> {
    let r = panggil(&d.pool, "GET", "/api/monitoring/peringatan", sesi, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json().as_array().unwrap().clone()
}

fn jenis_peringatan(p: &[Value]) -> Vec<String> {
    p.iter()
        .map(|x| x["jenis"].as_str().unwrap().to_string())
        .collect()
}

/// Mengisi logbook `Diajukan` untuk `n` minggu terakhir yang sudah jatuh tempo, dari yang terlama sejak penempatan mulai.
async fn ajukan_logbook_lampau(d: &Dunia, jumlah: i32) {
    sqlx::query(
        "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai)
         SELECT pe.berkas_id, pe.id, g::date
         FROM penempatan pe
         CROSS JOIN LATERAL generate_series(date_trunc('week', pe.tanggal_mulai::timestamp)::date,
                                            date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date - 7,
                                            interval '7 days') g
         WHERE pe.berkas_id = $1 AND pe.status = 'aktif'
         ORDER BY g LIMIT $2",
    )
    .bind(d.berkas)
    .bind(i64::from(jumlah))
    .execute(&d.pool)
    .await
    .unwrap();
    // Logbook baru wajib berstatus draf (dijaga trigger); pengajuan dilakukan sebagai perubahan status.
    sqlx::query(
        "UPDATE logbook SET status = 'diajukan', diajukan_pada = now(), pertama_diajukan_pada = now(), status_sejak = now()
         WHERE berkas_id = $1 AND status = 'draf'",
    )
    .bind(d.berkas)
    .execute(&d.pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn ambang_per_periode_hanya_diatur_kepala_biro_dan_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let periode = periode_id(&d).await;
    // Belum diatur: nilai bawaan.
    let r = ambil_ambang(&d, &d.staf, periode).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["bawaan"], true);
    assert_eq!(r.json()["logbook_telat_maks"], 2);
    assert_eq!(r.json()["nilai_formatif_min"], 60);
    assert_eq!(r.json()["kehadiran_min_persen"], 75);
    // Pembaca: Staf, Kepala, Kaprodi. Lainnya 403.
    for sesi in [&d.kepala, &d.kaprodi] {
        assert_eq!(ambil_ambang(&d, sesi, periode).await.status, 200);
    }
    for sesi in [&d.mhs, &d.mentor, &d.dosen, &d.pic] {
        assert_eq!(ambil_ambang(&d, sesi, periode).await.status, 403);
    }
    // Mengubah: hanya Kepala Biro.
    for sesi in [&d.staf, &d.dosen, &d.kaprodi, &d.mentor, &d.mhs] {
        let r = atur_ambang(&d, sesi, periode, ambang_isi(3, 70, 80)).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    let r = atur_ambang(&d, &d.kepala, periode, ambang_isi(3, 70, 80)).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["bawaan"], false);
    assert_eq!(r.json()["logbook_telat_maks"], 3);
    assert_eq!(
        ambil_ambang(&d, &d.staf, periode).await.json()["kehadiran_min_persen"],
        80
    );
    // Audit memuat nilai lama (bawaan) dan nilai baru.
    let (lama, baru): (Value, Value) = sqlx::query_as(
        "SELECT nilai_lama, nilai_baru FROM jejak_audit WHERE aksi = 'atur_ambang_peringatan'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(lama["logbook_telat_maks"], 2);
    assert_eq!(lama["bawaan"], true);
    assert_eq!(baru["logbook_telat_maks"], 3);
    // Mengubah lagi memperbarui baris yang sama.
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(4, 65, 85))
            .await
            .status,
        200
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ambang_peringatan")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn ambang_di_luar_rentang_ditolak_dan_periode_harus_ada(pool: PgPool) {
    let d = dunia(pool).await;
    let periode = periode_id(&d).await;
    for isi in [
        ambang_isi(0, 60, 75),
        ambang_isi(11, 60, 75),
        ambang_isi(2, 0, 75),
        ambang_isi(2, 101, 75),
        ambang_isi(2, 60, 0),
        ambang_isi(2, 60, 101),
    ] {
        let r = atur_ambang(&d, &d.kepala, periode, isi).await;
        assert_eq!(r.status, 422, "{:?}", r.json());
    }
    assert_eq!(
        atur_ambang(&d, &d.kepala, Uuid::new_v4(), ambang_isi(2, 60, 75))
            .await
            .status,
        404
    );
    assert_eq!(ambil_ambang(&d, &d.staf, Uuid::new_v4()).await.status, 404);
    // Batas yang sah.
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(1, 1, 1))
            .await
            .status,
        200
    );
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(10, 100, 100))
            .await
            .status,
        200
    );
    // Basis data ikut menolak.
    assert!(
        sqlx::query("UPDATE ambang_peringatan SET nilai_formatif_min = 0")
            .execute(&d.pool)
            .await
            .is_err()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_logbook_muncul_di_ambang_dan_hilang_saat_diajukan_atau_ambang_dinaikkan(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    // Penempatan mulai 35 hari lalu: sedikitnya empat minggu sudah lewat tenggat dan belum ada logbook.
    let p = peringatan(&d, &d.staf).await;
    let lb: Vec<&Value> = p.iter().filter(|x| x["jenis"] == "logbook_telat").collect();
    assert_eq!(lb.len(), 1, "{p:?}");
    let belum = lb[0]["nilai"].as_f64().unwrap();
    assert!(belum >= 4.0, "{belum}");
    assert_eq!(lb[0]["ambang"], 2);
    assert_eq!(lb[0]["mahasiswa"], "M1");
    assert!(lb[0]["keterangan"]
        .as_str()
        .unwrap()
        .contains("belum diajukan"));
    // Mahasiswa menyusul sehingga tersisa satu: di bawah ambang 2, peringatan hilang.
    ajukan_logbook_lampau(&d, belum as i32 - 1).await;
    let p = peringatan(&d, &d.staf).await;
    assert!(
        !jenis_peringatan(&p).contains(&"logbook_telat".to_string()),
        "{p:?}"
    );
    // Menurunkan ambang ke 1 memunculkannya lagi (satu logbook masih tertinggal); menaikkan ke 10 menghilangkannya.
    let periode = periode_id(&d).await;
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(1, 60, 75))
            .await
            .status,
        200
    );
    let p = peringatan(&d, &d.staf).await;
    assert!(jenis_peringatan(&p).contains(&"logbook_telat".to_string()));
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(10, 60, 75))
            .await
            .status,
        200
    );
    let p = peringatan(&d, &d.staf).await;
    assert!(!jenis_peringatan(&p).contains(&"logbook_telat".to_string()));
}

#[sqlx::test(migrations = "./migrations")]
async fn ambang_periode_lain_tidak_memengaruhi_berkas_ini(pool: PgPool) {
    let d = dunia(pool).await;
    let lain: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('Periode Lain', current_date, current_date + 100) RETURNING id",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    // Ambang periode lain sangat longgar; berkas ini tetap memakai ambangnya sendiri (bawaan).
    assert_eq!(
        atur_ambang(&d, &d.kepala, lain, ambang_isi(10, 1, 1))
            .await
            .status,
        200
    );
    let p = peringatan(&d, &d.staf).await;
    assert!(
        jenis_peringatan(&p).contains(&"logbook_telat".to_string()),
        "{p:?}"
    );
    // Dan sebaliknya: mengatur periode berkas ini tidak mengubah periode lain.
    let periode = periode_id(&d).await;
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(5, 50, 50))
            .await
            .status,
        200
    );
    assert_eq!(
        ambil_ambang(&d, &d.staf, lain).await.json()["logbook_telat_maks"],
        10
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_nilai_formatif_memakai_versi_terbaru(pool: PgPool) {
    let d = dunia(pool).await;
    // Tanpa progress report: tidak ada peringatan nilai.
    assert!(!jenis_peringatan(&peringatan(&d, &d.staf).await)
        .contains(&"nilai_formatif_rendah".to_string()));
    let ini = bulan(&d, 0).await;
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 50).await.status, 201);
    let p = peringatan(&d, &d.dosen).await;
    let nf: Vec<&Value> = p
        .iter()
        .filter(|x| x["jenis"] == "nilai_formatif_rendah")
        .collect();
    assert_eq!(nf.len(), 1, "{p:?}");
    assert_eq!(nf[0]["nilai"], 50.0);
    assert_eq!(nf[0]["ambang"], 60);
    // Tepat di ambang lolos; koreksi versi 2 (80) menggantikan versi 1.
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 60).await.status, 201);
    assert!(!jenis_peringatan(&peringatan(&d, &d.staf).await)
        .contains(&"nilai_formatif_rendah".to_string()));
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 59).await.status, 201);
    assert!(jenis_peringatan(&peringatan(&d, &d.staf).await)
        .contains(&"nilai_formatif_rendah".to_string()));
    assert_eq!(isi_laporan(&d, &d.mentor, &ini, 80).await.status, 201);
    assert!(!jenis_peringatan(&peringatan(&d, &d.staf).await)
        .contains(&"nilai_formatif_rendah".to_string()));
    // Menaikkan ambang periode memunculkannya lagi.
    let periode = periode_id(&d).await;
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(2, 90, 75))
            .await
            .status,
        200
    );
    let p = peringatan(&d, &d.staf).await;
    let nf = p
        .iter()
        .find(|x| x["jenis"] == "nilai_formatif_rendah")
        .unwrap();
    assert_eq!(nf["ambang"], 90);
}

async fn la_berlaku(d: &Dunia, jadwal: Value) {
    let pen: Uuid =
        sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'")
            .bind(d.berkas)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let la: Uuid = sqlx::query_scalar(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah, jadwal_kerja)
         VALUES ($1, 1, 'Isi LA', sha256('Isi LA'::bytea), '[]', '[]', $2) RETURNING id",
    )
    .bind(pen)
    .bind(jadwal)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let pelaku = [
        (id_pengguna(d, "mhs@uji.test").await, "mahasiswa"),
        (id_pengguna(d, "pic@uji.test").await, "pic_mitra"),
        (id_pengguna(d, "kaprodi@uji.test").await, "kaprodi"),
    ];
    for (i, (orang, peran)) in pelaku.iter().enumerate() {
        sqlx::query(
            "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi, persetujuan_lokasi)
             VALUES ($1, $2, $3, $4::peran, sha256('Isi LA'::bytea), true, true)",
        )
        .bind(la)
        .bind(i16::try_from(i + 1).unwrap())
        .bind(orang)
        .bind(peran)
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

fn jadwal_tujuh_hari() -> Value {
    Value::Array(
        (1..=7)
            .map(|h| json!({ "hari": h, "mulai": "00:00", "selesai": "23:59" }))
            .collect(),
    )
}

/// Jumlah hari dari mulai penempatan sampai kemarin (WIB), dengan jadwal tujuh hari = hari wajib.
async fn hari_wajib(d: &Dunia) -> i32 {
    sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE 'Asia/Jakarta')::date - tanggal_mulai)::int FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
    )
    .bind(d.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

fn persen(hadir: i32, wajib: i32) -> f64 {
    (f64::from(hadir) * 1000.0 / f64::from(wajib)).round() / 10.0
}

/// Presensi masuk tervalidasi pada tanggal WIB `hari_lalu` hari sebelum hari ini.
async fn hadir_pada(d: &Dunia, hari_lalu: i32) {
    sqlx::query(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m,
                               jarak_m, hasil, konfirmasi)
         SELECT pe.berkas_id, pe.id, (now() AT TIME ZONE 'Asia/Jakarta')::date - $2::int, 'masuk', 'presensi/acak',
                -6.175392, 106.827153, 12.5, 30, 'sesuai_titik', 'tidak_perlu'
         FROM penempatan pe WHERE pe.berkas_id = $1 AND pe.status = 'aktif'",
    )
    .bind(d.berkas)
    .bind(hari_lalu)
    .execute(&d.pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_kehadiran_dari_presensi_tervalidasi_dan_jadwal_la(pool: PgPool) {
    let d = dunia(pool).await;
    let jenis = |p: &[Value]| jenis_peringatan(p).contains(&"kehadiran_rendah".to_string());
    // Tanpa LA berlaku tidak ada jadwal: tidak dinilai.
    assert!(!jenis(&peringatan(&d, &d.staf).await));
    la_berlaku(&d, jadwal_tujuh_hari()).await;
    // Jadwal setiap hari sejak penempatan mulai sampai kemarin, tanpa satu pun absen: 0%.
    let p = peringatan(&d, &d.staf).await;
    let h = p
        .iter()
        .find(|x| x["jenis"] == "kehadiran_rendah")
        .expect("peringatan kehadiran");
    assert_eq!(h["nilai"], 0.0);
    assert_eq!(h["ambang"], 75);
    assert!(h["keterangan"].as_str().unwrap().contains("0,0%"), "{h}");
    // Hadir 30 dari seluruh hari wajib (35 atau 36): lolos 75%. Hari yang hadir adalah 1..=30 hari lalu.
    let wajib = hari_wajib(&d).await;
    for n in 1..=30 {
        hadir_pada(&d, n).await;
    }
    assert!(!jenis(&peringatan(&d, &d.staf).await));
    let periode = periode_id(&d).await;
    // Ambang 90%: 30 dari 35 atau 36 hari ada di bawahnya.
    assert_eq!(
        atur_ambang(&d, &d.kepala, periode, ambang_isi(2, 60, 90))
            .await
            .status,
        200
    );
    let p = peringatan(&d, &d.staf).await;
    let h = p.iter().find(|x| x["jenis"] == "kehadiran_rendah").unwrap();
    assert_eq!(h["nilai"], persen(30, wajib));
    assert!(
        h["keterangan"]
            .as_str()
            .unwrap()
            .contains(&format!("30 dari {wajib}")),
        "{h}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn presensi_belum_diputuskan_atau_ditolak_tidak_dihitung_hadir_dan_izin_sakit_dikeluarkan(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    la_berlaku(&d, jadwal_tujuh_hari()).await;
    let penempatan: Uuid =
        sqlx::query_scalar("SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'")
            .bind(d.berkas)
            .fetch_one(&d.pool)
            .await
            .unwrap();
    // 20 hari lalu hadir (tervalidasi); 10 hari menunggu Mentor, tidak dihitung.
    for n in 1..=20 {
        hadir_pada(&d, n).await;
    }
    for n in 21..=30 {
        sqlx::query(
            "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m,
                                   jarak_m, hasil, konfirmasi)
             VALUES ($1, $2, (now() AT TIME ZONE 'Asia/Jakarta')::date - $3::int, 'masuk', 'presensi/acak',
                     -6.165392, 106.827153, 12.5, 1100, 'di_luar_titik', 'menunggu')",
        )
        .bind(d.berkas)
        .bind(penempatan)
        .bind(n)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    // 20 dari seluruh hari wajib (35 atau 36): di bawah 75.
    let wajib = hari_wajib(&d).await;
    let p = peringatan(&d, &d.staf).await;
    assert_eq!(
        p.iter().find(|x| x["jenis"] == "kehadiran_rendah").unwrap()["nilai"],
        persen(20, wajib)
    );
    // Mentor mengonfirmasi tiga di antaranya: ikut dihitung.
    sqlx::query(
        "UPDATE presensi SET konfirmasi = 'dikonfirmasi', dikonfirmasi_oleh = (SELECT id FROM pengguna WHERE email = 'mentor@uji.test'),
                dikonfirmasi_pada = now()
         WHERE tanggal >= (now() AT TIME ZONE 'Asia/Jakarta')::date - 23 AND konfirmasi = 'menunggu'",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    let p = peringatan(&d, &d.staf).await;
    assert_eq!(
        p.iter().find(|x| x["jenis"] == "kehadiran_rendah").unwrap()["nilai"],
        persen(23, wajib)
    );
    // Izin sakit yang disetujui pada 7 hari tanpa absen mengeluarkannya dari penyebut: 23 dari (wajib - 7) >= 75%.
    for n in 24..=30 {
        sqlx::query(
            "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, kunci_bukti, status,
                                        diajukan_oleh, diputuskan_oleh, diputuskan_pada)
             SELECT $1, $2, 'sakit', (now() AT TIME ZONE 'Asia/Jakarta')::date - $3::int, 'Sakit', 'izin/acak', 'disetujui',
                    u.id, u.id, now() FROM pengguna u WHERE u.email = 'mentor@uji.test'",
        )
        .bind(d.berkas)
        .bind(penempatan)
        .bind(n)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    let p = peringatan(&d, &d.staf).await;
    assert!(
        !jenis_peringatan(&p).contains(&"kehadiran_rendah".to_string()),
        "{p:?}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn peringatan_hanya_untuk_yang_berwenang_dan_disaring_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    // Berwenang: Dosen berkas, Kaprodi prodi mahasiswa, Staf, dan Kepala Biro.
    for sesi in [&d.dosen, &d.kaprodi, &d.staf, &d.kepala] {
        assert!(!peringatan(&d, sesi).await.is_empty());
    }
    // Kaprodi prodi lain tidak melihat apa pun.
    assert!(peringatan(&d, &d.kaprodi_lain).await.is_empty());
    // Dosen lain (tanpa berkas bimbingan) tidak melihat apa pun.
    let prodi: Uuid = sqlx::query_scalar("SELECT id FROM prodi WHERE kode = 'P1'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let (_, dosen_lain) = pengguna_dengan_sesi(
        &d.pool,
        "dosen2@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi), None)],
    )
    .await;
    assert!(peringatan(&d, &dosen_lain).await.is_empty());
    // Mahasiswa, Mentor, dan PIC: 403.
    for sesi in [&d.mhs, &d.mentor, &d.pic, &d.mentor_lain, &d.mhs_lain] {
        let r = panggil(&d.pool, "GET", "/api/monitoring/peringatan", sesi, None).await;
        assert_eq!(r.status, 403, "{:?}", r.json());
    }
    // Filter berkas: berkas yang ada vs berkas yang tidak ada.
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/peringatan?berkas_id={}", d.berkas),
        &d.staf,
        None,
    )
    .await;
    assert!(!r.json().as_array().unwrap().is_empty());
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/monitoring/peringatan?berkas_id={}", Uuid::new_v4()),
        &d.staf,
        None,
    )
    .await;
    assert!(r.json().as_array().unwrap().is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn hanya_berkas_berjalan_atau_intervensi_dinilai(pool: PgPool) {
    let d = dunia(pool).await;
    assert!(!peringatan(&d, &d.staf).await.is_empty());
    sqlx::query("UPDATE berkas_immersion SET status = 'intervensi' WHERE id = $1")
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    assert!(
        !peringatan(&d, &d.staf).await.is_empty(),
        "Intervensi tetap dinilai"
    );
    for s in ["berjalan", "selesai"] {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(d.berkas)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    assert!(
        peringatan(&d, &d.staf).await.is_empty(),
        "berkas yang sudah selesai tidak dinilai lagi"
    );
}

// ===============================================================================================================
// Irisan F: calon petugas, tautan dalam pada notifikasi, dan menu mahasiswa

#[sqlx::test(migrations = "./migrations")]
async fn calon_petugas_hanya_staf_dan_dosen_berkas_dan_hanya_untuk_staf(pool: PgPool) {
    let d = dunia(pool).await;
    let tanpa_berkas = panggil(
        &d.pool,
        "GET",
        "/api/monitoring/kunjungan/calon-petugas",
        &d.staf,
        None,
    )
    .await;
    assert_eq!(tanpa_berkas.status, 200, "{:?}", tanpa_berkas.json());
    let peran: Vec<String> = tanpa_berkas
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["peran"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(peran, ["staf_biro_immersion"]);

    let url = format!(
        "/api/monitoring/kunjungan/calon-petugas?berkas_id={}",
        d.berkas
    );
    let r = panggil(&d.pool, "GET", &url, &d.staf, None).await;
    let calon = r.json().as_array().unwrap().clone();
    assert_eq!(calon.len(), 2);
    assert!(calon
        .iter()
        .any(|c| c["peran"] == "dosen_pembimbing" && c["nama"] == "dosen@uji.test"));
    // Setiap calon lolos validasi penjadwalan (daftar tidak memuat orang yang akan ditolak).
    for c in &calon {
        let r = jadwalkan(
            &d,
            &d.staf,
            json!({ "berkas_id": d.berkas, "tanggal": hari(&d, 2).await, "petugas_id": c["id"], "tujuan": "Uji" }),
        )
        .await;
        assert_eq!(r.status, 201, "{:?}", r.json());
    }
    for sesi in [&d.kepala, &d.dosen, &d.kaprodi, &d.mhs, &d.mentor, &d.pic] {
        assert_eq!(panggil(&d.pool, "GET", &url, sesi, None).await.status, 403);
    }
    let r = panggil(
        &d.pool,
        "GET",
        &format!(
            "/api/monitoring/kunjungan/calon-petugas?berkas_id={}",
            Uuid::new_v4()
        ),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn notifikasi_kasus_dan_kunjungan_membawa_tautan_ke_halamannya(pool: PgPool) {
    let d = dunia(pool).await;
    let kasus = kasus_dibuka(&d, "akademik").await;
    assert_eq!(
        aksi(&d, &d.staf, &kasus, triase(d.kaprodi_id)).await.status,
        200
    );
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            &kasus,
            json!({ "aksi": "eskalasi", "alasan": "Perlu perhatian." })
        )
        .await
        .status,
        200
    );
    let kunjungan = kunjungan_berkas(&d, 2).await;
    assert_eq!(
        aksi_kunjungan(
            &d,
            &d.staf,
            &kunjungan,
            json!({ "aksi": "batalkan", "alasan": "Mitra audit." })
        )
        .await
        .status,
        200
    );
    let tautan: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT jenis, tautan FROM antrean_notifikasi WHERE jenis LIKE 'kasus_%' OR jenis LIKE 'kunjungan_%' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert!(tautan.len() >= 5, "{tautan:?}");
    for (jenis, t) in tautan {
        let t = t.unwrap_or_else(|| panic!("{jenis} tanpa tautan"));
        let sasaran = if jenis.starts_with("kasus_") {
            format!("/modul/monitoring/kasus/{kasus}")
        } else {
            format!("/modul/monitoring/kunjungan/{kunjungan}")
        };
        assert_eq!(t, sasaran, "{jenis}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn menu_mahasiswa_memuat_monitoring_agar_dapat_melaporkan_masalah(pool: PgPool) {
    let d = dunia(pool).await;
    let r = panggil(&d.pool, "GET", "/api/saya", &d.mhs, None).await;
    let menu: Vec<String> = r.json()["menu"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    assert!(menu.contains(&"monitoring".to_string()), "{menu:?}");
    // PIC Mitra tetap tanpa menu monitoring.
    let r = panggil(&d.pool, "GET", "/api/saya", &d.pic, None).await;
    assert!(!r.json()["menu"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m == "monitoring"));
}
