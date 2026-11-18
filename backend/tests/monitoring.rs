//! Tes M7 Monitoring, irisan A: Kasus. Aksi sah, urutan salah 409, peran salah 403, di luar cakupan 403, penanggung jawab
//! menurut RACI, intervensi dan pindah tempat lewat kasus, eskalasi tanpa ganti penanggung jawab, dan pagar basis data.
//! Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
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
