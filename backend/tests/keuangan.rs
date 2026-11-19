//! Tes M11 Keuangan: komponen biaya, tagihan, status lunas (satu pintu), cakupan baca, pagar basis data, dan impor dari
//! sistem keuangan. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use immersion_backend::jobs::keuangan::{
    impor, BacaanKeuangan, BarisPembayaran, GalatKeuangan, SumberKeuangan,
};
use serde_json::json;
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    program: Uuid,
    berkas: Uuid,
    berkas_draf: Uuid,
    keuangan: Sesi,
    staf: Sesi,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    baa: Sesi,
    dosen: Sesi,
    mhs: Sesi,
    mhs_lain: Sesi,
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
        .bind(prodi[0])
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
    let (_, keuangan) = pengguna_dengan_sesi(
        &pool,
        "keu@uji.test",
        "kampus",
        &[("biro_keuangan", None, None)],
    )
    .await;
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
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
    let (_, baa) =
        pengguna_dengan_sesi(&pool, "baa@uji.test", "kampus", &[("baa", None, None)]).await;
    let (_, dosen) = pengguna_dengan_sesi(
        &pool,
        "dosen@uji.test",
        "kampus",
        &[("dosen_pembimbing", Some(prodi[0]), None)],
    )
    .await;
    Dunia {
        pool,
        program,
        berkas: berkas[0],
        berkas_draf: berkas[1],
        keuangan,
        staf,
        kaprodi,
        kaprodi_lain,
        baa,
        dosen,
        mhs,
        mhs_lain,
    }
}

async fn komponen(d: &Dunia, nama: &str, jumlah: i64) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/keuangan/program/{}/komponen", d.program),
        &d.keuangan,
        Some(json!({ "nama": nama, "jumlah": jumlah })),
    )
    .await
}

async fn terbitkan(d: &Dunia) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/keuangan/program/{}/tagihan", d.program),
        &d.keuangan,
        None,
    )
    .await
}

async fn keuangan_berkas(d: &Dunia, sesi: &Sesi) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/keuangan/berkas/{}", d.berkas),
        sesi,
        None,
    )
    .await
}

async fn baca(d: &Dunia, s: &Sesi) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/keuangan/program/{}/komponen", d.program),
        s,
        None,
    )
    .await
}

async fn aksi_tagihan(d: &Dunia, id: &str, s: &Sesi) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/keuangan/tagihan/{id}/aksi"),
        s,
        Some(json!({ "aksi": "konfirmasi_lunas" })),
    )
    .await
}

async fn daftar_tagihan(d: &Dunia, s: &Sesi, q: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/keuangan/tagihan{q}"),
        s,
        None,
    )
    .await
}

async fn id_tagihan(d: &Dunia) -> String {
    let r = keuangan_berkas(d, &d.keuangan).await;
    r.json()["tagihan"][0]["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn komponen_hanya_oleh_biro_keuangan_dan_nama_unik(pool: PgPool) {
    let d = dunia(pool).await;
    let r = komponen(&d, "Asuransi", 500_000).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["jumlah"], 500_000);
    assert_eq!(komponen(&d, "Asuransi", 1).await.status, 409);
    assert_eq!(komponen(&d, "Gratis", 0).await.status, 422);
    assert_eq!(komponen(&d, "  ", 10).await.status, 422);
    for sesi in [&d.staf, &d.kaprodi, &d.baa, &d.mhs] {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/keuangan/program/{}/komponen", d.program),
            sesi,
            Some(json!({ "nama": "Lain", "jumlah": 1000 })),
        )
        .await;
        assert_eq!(r.status, 403);
    }
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/keuangan/program/{}/komponen", Uuid::new_v4()),
        &d.keuangan,
        Some(json!({ "nama": "X", "jumlah": 1000 })),
    )
    .await;
    assert_eq!(r.status, 404);
    // Pengelola boleh membaca; mahasiswa tidak.
    assert_eq!(baca(&d, &d.staf).await.status, 200);
    assert_eq!(baca(&d, &d.baa).await.json().as_array().unwrap().len(), 1);
    assert_eq!(baca(&d, &d.mhs).await.status, 403);
}

#[sqlx::test(migrations = "./migrations")]
async fn tagihan_terbit_untuk_berkas_yang_sudah_ditempatkan_dan_tidak_menggandakan(pool: PgPool) {
    let d = dunia(pool).await;
    // Tanpa komponen: ditolak 409 dengan petunjuk.
    assert_eq!(terbitkan(&d).await.status, 409);
    komponen(&d, "Asuransi", 500_000).await;
    komponen(&d, "Seragam", 250_000).await;
    let r = terbitkan(&d).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    // Hanya berkas yang berjalan (2 komponen); berkas draf tidak ditagih.
    assert_eq!(r.json()["diterbitkan"], 2);
    let draf: i64 = sqlx::query_scalar("SELECT count(*) FROM tagihan WHERE berkas_id = $1")
        .bind(d.berkas_draf)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(draf, 0);
    assert_eq!(terbitkan(&d).await.json()["diterbitkan"], 0);
    // Komponen baru ditagihkan pada terbit berikutnya.
    komponen(&d, "Pelatihan", 100_000).await;
    assert_eq!(terbitkan(&d).await.json()["diterbitkan"], 1);
    // Peran lain tidak boleh menerbitkan.
    for sesi in [&d.staf, &d.baa, &d.kaprodi] {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/keuangan/program/{}/tagihan", d.program),
            sesi,
            None,
        )
        .await;
        assert_eq!(r.status, 403);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn status_lunas_mengikuti_komponen_tagihan_dan_konfirmasi(pool: PgPool) {
    let d = dunia(pool).await;
    // Program tanpa komponen: tidak ada yang harus dibayar.
    let r = keuangan_berkas(&d, &d.staf).await;
    assert_eq!(r.json()["status"]["lunas"], true);
    komponen(&d, "Asuransi", 500_000).await;
    // Komponen ada tetapi belum ditagihkan: belum lunas (tidak bisa dilewati dengan tidak menerbitkan tagihan).
    let r = keuangan_berkas(&d, &d.staf).await;
    assert_eq!(r.json()["status"]["lunas"], false);
    assert_eq!(r.json()["status"]["belum_terbit"], 1);
    terbitkan(&d).await;
    let r = keuangan_berkas(&d, &d.staf).await;
    assert_eq!(r.json()["status"]["belum_lunas"], 1);
    assert_eq!(r.json()["status"]["lunas"], false);
    let id = id_tagihan(&d).await;
    // Peran salah 403 (termasuk mahasiswa pemilik: pembayaran tidak bisa dikonfirmasi sendiri).
    for sesi in [&d.staf, &d.kaprodi, &d.baa, &d.mhs] {
        assert_eq!(aksi_tagihan(&d, &id, sesi).await.status, 403);
    }
    let r = aksi_tagihan(&d, &id, &d.keuangan).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "lunas");
    assert_eq!(r.json()["sumber_lunas"], "konfirmasi");
    assert_eq!(r.json()["aksi_tersedia"].as_array().unwrap().len(), 0);
    // Urutan salah: sudah lunas.
    assert_eq!(aksi_tagihan(&d, &id, &d.keuangan).await.status, 409);
    let r = keuangan_berkas(&d, &d.staf).await;
    assert_eq!(r.json()["status"]["lunas"], true);
    // Riwayat tercatat.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas = 'tagihan' AND entitas_id = $1 AND ke_status = 'lunas'",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
    // Tagihan tidak ada.
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/keuangan/tagihan/{}/aksi", Uuid::new_v4()),
        &d.keuangan,
        Some(json!({ "aksi": "konfirmasi_lunas" })),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn cakupan_baca_tagihan_per_berkas_dan_daftar(pool: PgPool) {
    let d = dunia(pool).await;
    komponen(&d, "Asuransi", 500_000).await;
    terbitkan(&d).await;
    for (sesi, kode) in [
        (&d.mhs, 200),
        (&d.mhs_lain, 403),
        (&d.kaprodi, 200),
        (&d.kaprodi_lain, 403),
        (&d.dosen, 403),
        (&d.keuangan, 200),
        (&d.baa, 200),
        (&d.staf, 200),
    ] {
        assert_eq!(keuangan_berkas(&d, sesi).await.status, kode);
    }
    // Daftar lintas berkas hanya untuk pengelola.
    assert_eq!(
        daftar_tagihan(&d, &d.keuangan, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        daftar_tagihan(&d, &d.keuangan, "?status=lunas")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        daftar_tagihan(&d, &d.keuangan, "?status=aneh").await.status,
        422
    );
    for sesi in [&d.mhs, &d.kaprodi, &d.dosen] {
        assert_eq!(daftar_tagihan(&d, sesi, "").await.status, 403);
    }
    // Hanya Biro Keuangan yang melihat tombol konfirmasi.
    let r = daftar_tagihan(&d, &d.staf, "").await;
    assert_eq!(r.json()[0]["aksi_tersedia"].as_array().unwrap().len(), 0);
    let r = daftar_tagihan(&d, &d.keuangan, "").await;
    assert_eq!(r.json()[0]["aksi_tersedia"][0], "konfirmasi_lunas");
}

#[sqlx::test(migrations = "./migrations")]
async fn pagar_basis_data_melindungi_tagihan_dan_komponen(pool: PgPool) {
    let d = dunia(pool).await;
    komponen(&d, "Asuransi", 500_000).await;
    terbitkan(&d).await;
    let id: Uuid = id_tagihan(&d).await.parse().unwrap();
    let galat = |r: Result<sqlx::postgres::PgQueryResult, sqlx::Error>| r.unwrap_err().to_string();
    let e = galat(
        sqlx::query("DELETE FROM tagihan WHERE id = $1")
            .bind(id)
            .execute(&d.pool)
            .await,
    );
    assert!(e.contains("tidak dapat dihapus"), "{e}");
    let e = galat(
        sqlx::query("UPDATE tagihan SET jumlah = 1 WHERE id = $1")
            .bind(id)
            .execute(&d.pool)
            .await,
    );
    assert!(e.contains("tidak dapat diubah"), "{e}");
    let e = galat(
        sqlx::query("UPDATE komponen_biaya SET jumlah = 1 WHERE program_id = $1")
            .bind(d.program)
            .execute(&d.pool)
            .await,
    );
    assert!(e.contains("sudah ditagihkan"), "{e}");
    // Lunas tidak bisa mundur.
    sqlx::query("UPDATE tagihan SET status = 'lunas', dilunasi_pada = now(), sumber_lunas = 'impor' WHERE id = $1")
        .bind(id)
        .execute(&d.pool)
        .await
        .unwrap();
    let e = galat(
        sqlx::query("UPDATE tagihan SET status = 'belum_lunas', dilunasi_pada = NULL, sumber_lunas = NULL WHERE id = $1")
            .bind(id)
            .execute(&d.pool)
            .await,
    );
    assert!(e.contains("tidak dapat dikembalikan"), "{e}");
}

struct SumberUji(Vec<BarisPembayaran>);

impl SumberKeuangan for SumberUji {
    async fn baca(&self) -> Result<Option<BacaanKeuangan>, GalatKeuangan> {
        Ok(Some(BacaanKeuangan {
            sumber: "uji.csv".into(),
            baris: self.0.clone(),
            ditolak: vec![],
        }))
    }
}

fn baris(nomor: usize, nim: &str, komponen: &str, lunas: bool) -> BarisPembayaran {
    BarisPembayaran {
        nomor,
        nim: nim.into(),
        komponen: komponen.into(),
        lunas,
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn impor_melunasi_lewat_jalur_yang_sama_dan_idempoten(pool: PgPool) {
    let d = dunia(pool).await;
    komponen(&d, "Asuransi", 500_000).await;
    terbitkan(&d).await;
    let sumber = SumberUji(vec![
        baris(2, "M1", "Asuransi", true),
        baris(3, "M9", "Asuransi", true),
        baris(4, "M1", "Tidak Ada", true),
    ]);
    let h = impor(&d.pool, &sumber).await.unwrap();
    assert_eq!((h.dilunasi, h.tetap, h.ditolak.len()), (1, 0, 2));
    let r = keuangan_berkas(&d, &d.keuangan).await;
    assert_eq!(r.json()["status"]["lunas"], true);
    assert_eq!(r.json()["tagihan"][0]["sumber_lunas"], "impor");
    // Impor ulang tidak mengubah apa pun.
    let h = impor(&d.pool, &sumber).await.unwrap();
    assert_eq!((h.dilunasi, h.tetap), (0, 1));
    // Status "belum" di sumber tidak pernah membatalkan pelunasan.
    let h = impor(&d.pool, &SumberUji(vec![baris(2, "M1", "Asuransi", false)]))
        .await
        .unwrap();
    assert_eq!(h.dilunasi, 0);
    assert_eq!(
        keuangan_berkas(&d, &d.keuangan).await.json()["status"]["lunas"],
        true
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn daftar_program_keuangan_meringkas_komponen_dan_tagihan(pool: PgPool) {
    let d = dunia(pool).await;
    komponen(&d, "Asuransi", 500_000).await;
    terbitkan(&d).await;
    let ambil = |sesi: &Sesi| {
        let pool = d.pool.clone();
        let req = common::http::minta("GET", "/api/keuangan/program", Some(sesi), None);
        async move {
            common::kirim(
                &immersion_backend::app::bangun_router(common::status(&pool, &[])),
                req,
            )
            .await
        }
    };
    for sesi in [&d.keuangan, &d.staf, &d.baa] {
        let r = ambil(sesi).await;
        assert_eq!(r.status, 200);
        let p = &r.json()[0];
        assert_eq!(
            (
                p["komponen"].as_i64(),
                p["tagihan_belum_lunas"].as_i64(),
                p["tagihan_lunas"].as_i64()
            ),
            (Some(1), Some(1), Some(0))
        );
    }
    for sesi in [&d.kaprodi, &d.mhs, &d.dosen] {
        assert_eq!(ambil(sesi).await.status, 403);
    }
}
