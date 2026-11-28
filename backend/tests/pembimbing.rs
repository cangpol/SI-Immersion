//! Tes penunjukan Dosen Pembimbing (`tunjuk_pembimbing`, `ganti_pembimbing`): aksi sah, urutan salah 409, peran dan
//! cakupan salah 403, isian salah 422, satu transaksi untuk banyak berkas, daftar Kaprodi, dan peringatan Inbox.
//! Perpindahan antrean logbook dan laporan saat pembimbing diganti diuji di tests/pelaksanaan.rs. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

const SAMPAI_BERJALAN: [&str; 8] = [
    "diajukan",
    "terverifikasi",
    "eligible",
    "matching",
    "diterima_mitra",
    "ditempatkan",
    "la_lengkap",
    "berjalan",
];

struct Dunia {
    pool: PgPool,
    prodi: [Uuid; 2],
    periode: Uuid,
    kaprodi: Sesi,
    kaprodi_lain: Sesi,
    /// (id tabel dosen, id pengguna)
    dosen_a: (Uuid, Uuid),
    dosen_b: (Uuid, Uuid),
    dosen_prodi_lain: (Uuid, Uuid),
}

async fn dosen(pool: &PgPool, nidn: &str, nama: &str, prodi: Uuid) -> (Uuid, Uuid, Sesi) {
    let (pengguna, sesi) = pengguna_dengan_sesi(
        pool,
        &format!("{nidn}@uji.test"),
        "kampus",
        &[("dosen_pembimbing", Some(prodi), None)],
    )
    .await;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(nidn)
    .bind(nama)
    .bind(prodi)
    .bind(pengguna)
    .fetch_one(pool)
    .await
    .unwrap();
    (id, pengguna, sesi)
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = [Uuid::nil(); 2];
    for (i, kode) in ["P1", "P2"].iter().enumerate() {
        prodi[i] = sqlx::query_scalar(
            "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, 'Fak 1') RETURNING id",
        )
        .bind(kode)
        .fetch_one(&pool)
        .await
        .unwrap();
    }
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date - 60, current_date + 300) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let (_, kaprodi) = pengguna_dengan_sesi(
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
    let a = dosen(&pool, "D1", "Ani Dosen", prodi[0]).await;
    let b = dosen(&pool, "D2", "Budi Dosen", prodi[0]).await;
    let c = dosen(&pool, "D3", "Citra Dosen", prodi[1]).await;
    Dunia {
        pool,
        prodi,
        periode,
        kaprodi,
        kaprodi_lain,
        dosen_a: (a.0, a.1),
        dosen_b: (b.0, b.1),
        dosen_prodi_lain: (c.0, c.1),
    }
}

/// Berkas milik mahasiswa baru di `prodi`, digerakkan lewat transisi sah sampai `status`.
async fn berkas(d: &Dunia, nim: &str, prodi: usize, status: &str) -> Uuid {
    let (pengguna, _) = pengguna_dengan_sesi(
        &d.pool,
        &format!("{nim}@mhs.test"),
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let mahasiswa: Uuid = sqlx::query_scalar(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, 'Mahasiswa ' || $1, $2, 5, 3.5, 90, true, $3) RETURNING id",
    )
    .bind(nim)
    .bind(d.prodi[prodi])
    .bind(pengguna)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(mahasiswa)
    .bind(d.periode)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let jalur: Vec<&str> = match status {
        "draf" => vec![],
        "intervensi" | "selesai" => SAMPAI_BERJALAN.into_iter().chain([status]).collect(),
        _ => {
            let n = SAMPAI_BERJALAN.iter().position(|s| *s == status).unwrap();
            SAMPAI_BERJALAN[..=n].to_vec()
        }
    };
    for s in jalur {
        sqlx::query(&format!(
            "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
        ))
        .bind(id)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    id
}

async fn kirim_aksi(
    d: &Dunia,
    sesi: &Sesi,
    aksi: &str,
    berkas: &[Uuid],
    dosen: Uuid,
    alasan: Option<&str>,
) -> Respons {
    panggil(
        &d.pool,
        "POST",
        "/api/pembimbing",
        sesi,
        Some(json!({ "aksi": aksi, "berkas_ids": berkas, "dosen_id": dosen, "alasan": alasan })),
    )
    .await
}

async fn tunjuk(d: &Dunia, berkas: &[Uuid], dosen: Uuid) -> Respons {
    kirim_aksi(d, &d.kaprodi, "tunjuk_pembimbing", berkas, dosen, None).await
}

async fn ganti(d: &Dunia, berkas: &[Uuid], dosen: Uuid, alasan: Option<&str>) -> Respons {
    kirim_aksi(d, &d.kaprodi, "ganti_pembimbing", berkas, dosen, alasan).await
}

async fn pembimbing_db(d: &Dunia, berkas: Uuid) -> Option<Uuid> {
    sqlx::query_scalar("SELECT dosen_pembimbing_id FROM berkas_immersion WHERE id = $1")
        .bind(berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn hitung(d: &Dunia, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&d.pool).await.unwrap()
}

const RIWAYAT: &str = "SELECT count(*) FROM riwayat_status WHERE aksi LIKE '%_pembimbing'";

#[sqlx::test]
async fn kaprodi_menunjuk_dari_eligible_sampai_intervensi_dan_tiap_berkas_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let status = [
        "eligible",
        "matching",
        "diterima_mitra",
        "ditempatkan",
        "la_lengkap",
        "berjalan",
        "intervensi",
    ];
    let mut ids = Vec::new();
    for (i, s) in status.iter().enumerate() {
        ids.push(berkas(&d, &format!("N{i}"), 0, s).await);
    }

    // Berkas yang sama dikirim dua kali hanya dihitung sekali.
    let mut pilihan = ids.clone();
    pilihan.push(ids[0]);
    let r = tunjuk(&d, &pilihan, d.dosen_a.0).await;
    assert_eq!(r.status, 200, "{}", r.json());
    assert_eq!(r.json()["jumlah"], 7);
    assert_eq!(r.json()["dosen"], "Ani Dosen");

    for (id, s) in ids.iter().zip(status) {
        assert_eq!(pembimbing_db(&d, *id).await, Some(d.dosen_a.0));
        let (dari, ke, kini): (String, String, String) = sqlx::query_as(
            "SELECT r.dari_status, r.ke_status, b.status::text FROM riwayat_status r
             JOIN berkas_immersion b ON b.id = r.entitas_id
             WHERE r.entitas_id = $1 AND r.aksi = 'tunjuk_pembimbing' AND r.peran = 'kaprodi'",
        )
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
        assert_eq!((dari.as_str(), ke.as_str(), kini.as_str()), (s, s, s));
    }
    assert_eq!(
        hitung(&d, "SELECT count(*) FROM jejak_audit WHERE aksi = 'tunjuk_pembimbing' AND pelaku_id IS NOT NULL AND peran = 'kaprodi'").await,
        7
    );
    // Dosen dan mahasiswa diberi tahu per berkas.
    assert_eq!(
        hitung(
            &d,
            "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'pembimbing_ditunjuk'"
        )
        .await,
        14
    );
}

#[sqlx::test]
async fn peran_lain_dan_kaprodi_prodi_lain_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas(&d, "N1", 0, "berjalan").await;
    let r = kirim_aksi(
        &d,
        &d.kaprodi_lain,
        "tunjuk_pembimbing",
        &[id],
        d.dosen_a.0,
        None,
    )
    .await;
    assert_eq!(r.status, 403, "{}", r.json());

    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('PT', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    for (peran, prodi, mitra) in [
        ("mahasiswa", None, None),
        ("dosen_pembimbing", Some(d.prodi[0]), None),
        ("staf_biro_immersion", None, None),
        ("kepala_biro_immersion", None, None),
        ("pic_mitra", None, Some(mitra)),
        ("mentor_mitra", None, Some(mitra)),
        ("biro_kerja_sama", None, None),
        ("wr_akademik", None, None),
        ("rektor", None, None),
        ("baa", None, None),
        ("biro_keuangan", None, None),
        ("biro_kemahasiswaan", None, None),
        ("lpm", None, None),
        ("biro_it", None, None),
    ] {
        let (_, sesi) = pengguna_dengan_sesi(
            &d.pool,
            &format!("{peran}@peran.test"),
            "kampus",
            &[(peran, prodi, mitra)],
        )
        .await;
        let r = kirim_aksi(&d, &sesi, "tunjuk_pembimbing", &[id], d.dosen_a.0, None).await;
        assert_eq!(r.status, 403, "{peran}: {}", r.json());
        let r = panggil(&d.pool, "GET", "/api/pembimbing", &sesi, None).await;
        assert_eq!(r.status, 403, "daftar untuk {peran}");
    }
    assert_eq!(pembimbing_db(&d, id).await, None);
    assert_eq!(hitung(&d, RIWAYAT).await, 0);
}

#[sqlx::test]
async fn urutan_salah_ditolak_409_dan_ganti_wajib_beralasan(pool: PgPool) {
    let d = dunia(pool).await;
    for (i, s) in ["draf", "diajukan", "terverifikasi", "selesai"]
        .iter()
        .enumerate()
    {
        let id = berkas(&d, &format!("L{i}"), 0, s).await;
        let r = tunjuk(&d, &[id], d.dosen_a.0).await;
        assert_eq!(r.status, 409, "{s}: {}", r.json());
        assert_eq!(pembimbing_db(&d, id).await, None);
    }

    let id = berkas(&d, "N1", 0, "berjalan").await;
    let r = ganti(&d, &[id], d.dosen_a.0, Some("Alasan")).await;
    assert_eq!(r.status, 409, "ganti tanpa pembimbing: {}", r.json());
    assert_eq!(tunjuk(&d, &[id], d.dosen_a.0).await.status, 200);
    let r = tunjuk(&d, &[id], d.dosen_b.0).await;
    assert_eq!(r.status, 409, "tunjuk padahal sudah ada: {}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("ganti pembimbing"));

    for kosong in [None, Some("   ")] {
        let r = ganti(&d, &[id], d.dosen_b.0, kosong).await;
        assert_eq!(r.status, 422, "{}", r.json());
    }
    let r = ganti(&d, &[id], d.dosen_b.0, Some(&"a".repeat(1001))).await;
    assert_eq!(r.status, 422);
    let r = ganti(&d, &[id], d.dosen_a.0, Some("Sama saja")).await;
    assert_eq!(r.status, 409, "dosen yang sama: {}", r.json());
    assert_eq!(pembimbing_db(&d, id).await, Some(d.dosen_a.0));

    let r = ganti(
        &d,
        &[id],
        d.dosen_b.0,
        Some("  Dosen lama cuti sabatikal  "),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.json());
    assert_eq!(pembimbing_db(&d, id).await, Some(d.dosen_b.0));
    let (lama, baru, alasan): (Value, Value, String) = sqlx::query_as(
        "SELECT nilai_lama, nilai_baru, alasan FROM jejak_audit WHERE aksi = 'ganti_pembimbing' AND entitas_id = $1",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(lama["dosen_pembimbing"], "Ani Dosen");
    assert_eq!(baru["dosen_pembimbing"], "Budi Dosen");
    assert_eq!(alasan, "Dosen lama cuti sabatikal");
    // Dosen lama diberi tahu, dan tidak lagi bisa membuka berkas itu.
    let ke_lama: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM antrean_notifikasi WHERE jenis = 'pembimbing_diganti' AND penerima_pengguna_id = $1",
    )
    .bind(d.dosen_a.1)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(ke_lama, 1);
}

#[sqlx::test]
async fn dosen_yang_tidak_memenuhi_syarat_ditolak_422(pool: PgPool) {
    let d = dunia(pool).await;
    let id = berkas(&d, "N1", 0, "eligible").await;
    let kedaluwarsa = dosen(&d.pool, "D4", "Peran Berakhir", d.prodi[0]).await;
    let akun_mati = dosen(&d.pool, "D5", "Akun Nonaktif", d.prodi[0]).await;
    let dosen_mati = dosen(&d.pool, "D6", "Dosen Nonaktif", d.prodi[0]).await;
    let tanpa_peran = dosen(&d.pool, "D7", "Tanpa Peran", d.prodi[0]).await;
    sqlx::query("UPDATE peran_pengguna SET berlaku_mulai = now() - interval '2 days', berlaku_sampai = now() - interval '1 day' WHERE pengguna_id = $1")
        .bind(kedaluwarsa.1)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE pengguna SET aktif = false WHERE id = $1")
        .bind(akun_mati.1)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE dosen SET aktif = false WHERE id = $1")
        .bind(dosen_mati.0)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM peran_pengguna WHERE pengguna_id = $1")
        .bind(tanpa_peran.1)
        .execute(&d.pool)
        .await
        .unwrap();

    for (nama, dosen_id) in [
        ("prodi lain", d.dosen_prodi_lain.0),
        ("peran berakhir", kedaluwarsa.0),
        ("akun nonaktif", akun_mati.0),
        ("dosen nonaktif", dosen_mati.0),
        ("tanpa peran", tanpa_peran.0),
        ("tidak ada", Uuid::new_v4()),
    ] {
        let r = tunjuk(&d, &[id], dosen_id).await;
        assert_eq!(r.status, 422, "{nama}: {}", r.json());
    }
    assert_eq!(pembimbing_db(&d, id).await, None);

    // Dosen yang tidak memenuhi syarat juga tidak ditawarkan.
    let r = panggil(&d.pool, "GET", "/api/pembimbing", &d.kaprodi, None).await;
    let nama: Vec<String> = r.json()["dosen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["nama"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(nama, ["Ani Dosen", "Budi Dosen"]);
}

#[sqlx::test]
async fn banyak_berkas_satu_transaksi_semua_atau_tidak_sama_sekali(pool: PgPool) {
    let d = dunia(pool).await;
    let baik = berkas(&d, "N1", 0, "berjalan").await;
    let draf = berkas(&d, "N2", 0, "draf").await;
    let prodi_lain = berkas(&d, "N3", 1, "berjalan").await;

    let r = tunjuk(&d, &[baik, draf], d.dosen_a.0).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("Mahasiswa N2"));
    let r = tunjuk(&d, &[baik, prodi_lain], d.dosen_a.0).await;
    assert_eq!(r.status, 403, "{}", r.json());
    // Galat cakupan tidak membocorkan data berkas prodi lain.
    assert!(!r.json()["pesan"].as_str().unwrap().contains("N3"));
    let r = tunjuk(&d, &[baik, Uuid::new_v4()], d.dosen_a.0).await;
    assert_eq!(r.status, 404, "{}", r.json());
    assert_eq!(pembimbing_db(&d, baik).await, None);
    assert_eq!(hitung(&d, RIWAYAT).await, 0);
    assert_eq!(
        hitung(&d, "SELECT count(*) FROM antrean_notifikasi").await,
        0
    );

    assert_eq!(tunjuk(&d, &[], d.dosen_a.0).await.status, 422);
    let banyak: Vec<Uuid> = (0..51).map(|_| Uuid::new_v4()).collect();
    assert_eq!(tunjuk(&d, &banyak, d.dosen_a.0).await.status, 422);
    // Status tidak pernah diterima dari klien, dan aksi asing ditolak.
    for body in [
        json!({ "aksi": "tunjuk_pembimbing", "berkas_ids": [baik], "dosen_id": d.dosen_a.0, "status": "berjalan" }),
        json!({ "aksi": "ajukan", "berkas_ids": [baik], "dosen_id": d.dosen_a.0 }),
    ] {
        let r = panggil(&d.pool, "POST", "/api/pembimbing", &d.kaprodi, Some(body)).await;
        assert_eq!(r.status, 422, "{}", r.json());
    }
    assert_eq!(pembimbing_db(&d, baik).await, None);
}

#[sqlx::test]
async fn daftar_kaprodi_disaring_prodi_dan_menghitung_bimbingan_aktif(pool: PgPool) {
    let d = dunia(pool).await;
    let eligible = berkas(&d, "N1", 0, "eligible").await;
    let berjalan = berkas(&d, "N2", 0, "berjalan").await;
    let selesai = berkas(&d, "N3", 0, "selesai").await;
    berkas(&d, "N4", 0, "draf").await;
    berkas(&d, "N5", 1, "berjalan").await;
    // Bimbingan yang sudah selesai pelaksanaan tidak lagi dihitung aktif.
    sqlx::query("UPDATE berkas_immersion SET dosen_pembimbing_id = $2 WHERE id = $1")
        .bind(selesai)
        .bind(d.dosen_a.0)
        .execute(&d.pool)
        .await
        .unwrap();

    let daftar = |q: &'static str| {
        let d = &d;
        async move {
            let r = panggil(
                &d.pool,
                "GET",
                &format!("/api/pembimbing{q}"),
                &d.kaprodi,
                None,
            )
            .await;
            assert_eq!(r.status, 200, "{}", r.json());
            r.json()
        }
    };
    let ids = |v: &Value| -> Vec<String> {
        v["berkas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["id"].as_str().unwrap().to_string())
            .collect()
    };

    // Bawaan: tanpa pembimbing, yang sedang berjalan lebih dulu; draf, selesai, dan prodi lain tidak ikut.
    let v = daftar("").await;
    assert_eq!(v["total"], 2);
    assert_eq!(ids(&v), [berjalan.to_string(), eligible.to_string()]);
    assert_eq!(daftar("?daftar=ada").await["total"], 0);
    assert_eq!(daftar("?cari=N1").await["total"], 1);

    assert_eq!(tunjuk(&d, &[berjalan], d.dosen_a.0).await.status, 200);
    let v = daftar("?daftar=ada").await;
    assert_eq!(ids(&v), [berjalan.to_string()]);
    assert_eq!(v["berkas"][0]["pembimbing"], "Ani Dosen");
    assert_eq!(v["dosen"][0]["nama"], "Ani Dosen");
    assert_eq!(v["dosen"][0]["bimbingan_aktif"], 1);
    assert_eq!(v["dosen"][1]["bimbingan_aktif"], 0);
}

#[sqlx::test]
async fn inbox_memperingatkan_kaprodi_tentang_berkas_berjalan_tanpa_pembimbing(pool: PgPool) {
    let d = dunia(pool).await;
    let berjalan = berkas(&d, "N1", 0, "berjalan").await;
    let intervensi = berkas(&d, "N2", 0, "intervensi").await;
    berkas(&d, "N3", 0, "eligible").await; // belum pelaksanaan: tidak diperingatkan
    berkas(&d, "N4", 1, "berjalan").await;
    let (_, staf) = pengguna_dengan_sesi(
        &d.pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let jumlah = |sesi: &Sesi| {
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        let pool = d.pool.clone();
        async move {
            panggil(&pool, "GET", "/api/inbox", &sesi, None)
                .await
                .json()["berjalan_tanpa_pembimbing"]
                .clone()
        }
    };
    assert_eq!(jumlah(&d.kaprodi).await, 2);
    assert_eq!(jumlah(&d.kaprodi_lain).await, 1);
    assert_eq!(jumlah(&staf).await, 0);

    assert_eq!(
        tunjuk(&d, &[berjalan, intervensi], d.dosen_a.0)
            .await
            .status,
        200
    );
    assert_eq!(jumlah(&d.kaprodi).await, 0);
    assert_eq!(jumlah(&d.kaprodi_lain).await, 1);
}

#[sqlx::test]
async fn pembimbing_yang_perannya_dicabut_kembali_masuk_daftar_dan_peringatan_kaprodi(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let berjalan = berkas(&d, "N1", 0, "berjalan").await;
    assert_eq!(tunjuk(&d, &[berjalan], d.dosen_a.0).await.status, 200);
    let ambil = |daftar: &'static str| {
        let pool = d.pool.clone();
        let sesi = Sesi {
            token: d.kaprodi.token.clone(),
            csrf: d.kaprodi.csrf.clone(),
        };
        async move {
            panggil(
                &pool,
                "GET",
                &format!("/api/pembimbing?daftar={daftar}"),
                &sesi,
                None,
            )
            .await
            .json()
        }
    };
    assert_eq!(ambil("ada").await["total"], 1);
    assert_eq!(ambil("tanpa").await["total"], 0);

    // Biro IT mencabut peran Dosen Pembimbing lewat aksinya sendiri.
    let (_, it) =
        pengguna_dengan_sesi(&d.pool, "it@uji.test", "kampus", &[("biro_it", None, None)]).await;
    let peran: Uuid = sqlx::query_scalar(
        "SELECT id FROM peran_pengguna WHERE pengguna_id = $1 AND peran = 'dosen_pembimbing'",
    )
    .bind(d.dosen_a.1)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let detail = panggil(
        &d.pool,
        "GET",
        &format!("/api/pengguna/{}", d.dosen_a.1),
        &it,
        None,
    )
    .await
    .json();
    assert_eq!(detail["peran"][0]["bimbingan_terdampak"], 1);
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/pengguna/peran/{peran}/cabut"),
        &it,
        Some(json!({ "alasan": "Tugas belajar" })),
    )
    .await;
    assert_eq!(r.status, 204);

    let tanpa = ambil("tanpa").await;
    assert_eq!(tanpa["total"], 1);
    assert_eq!(tanpa["berkas"][0]["pembimbing"], "Ani Dosen");
    assert_eq!(tanpa["berkas"][0]["pembimbing_nonaktif"], true);
    assert_eq!(ambil("ada").await["total"], 0);
    let inbox = panggil(&d.pool, "GET", "/api/inbox", &d.kaprodi, None).await;
    assert_eq!(inbox.json()["berjalan_tanpa_pembimbing"], 1);

    // Masih tercatat punya pembimbing, jadi aksinya ganti dengan alasan; tunjuk ditolak.
    assert_eq!(tunjuk(&d, &[berjalan], d.dosen_b.0).await.status, 409);
    assert_eq!(ganti(&d, &[berjalan], d.dosen_b.0, None).await.status, 422);
    assert_eq!(
        ganti(
            &d,
            &[berjalan],
            d.dosen_b.0,
            Some("Peran dosen lama dicabut")
        )
        .await
        .status,
        200
    );
    assert_eq!(ambil("tanpa").await["total"], 0);
}
