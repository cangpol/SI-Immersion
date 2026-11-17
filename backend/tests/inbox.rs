//! Tes Inbox: tugas diturunkan dari status + peran + cakupan, tidak dari antrean notifikasi.
//! Butuh PostgreSQL (lihat tests/basis_data.rs).

mod common;

use axum::{body::Body, http::Request};
use common::{get, kirim, status};
use immersion_backend::app::bangun_router;
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    prodi_x: Uuid,
    prodi_y: Uuid,
    periode: Uuid,
}

struct Sesi {
    token: String,
    csrf: String,
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'F1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let prodi_y: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('Y', 'Prodi Y', 'F2') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date, current_date + 365) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    Dunia {
        pool,
        prodi_x,
        prodi_y,
        periode,
    }
}

/// Pengguna dengan peran (nama peran, prodi, mitra) dan sesi langsung di basis data.
async fn pengguna(
    d: &Dunia,
    email: &str,
    peran: &[(&str, Option<Uuid>, Option<Uuid>)],
) -> (Uuid, Sesi) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', $1, $1) RETURNING id",
    )
    .bind(email)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    for (nama, prodi, mitra) in peran {
        sqlx::query("INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, mitra_id) VALUES ($1, $2::peran, $3, $4)")
            .bind(id)
            .bind(nama)
            .bind(prodi)
            .bind(mitra)
            .execute(&d.pool)
            .await
            .unwrap();
    }
    let sesi = Sesi {
        token: format!("t{}", Uuid::new_v4().simple()),
        csrf: format!("c{}", Uuid::new_v4().simple()),
    };
    sqlx::query("INSERT INTO sesi (pengguna_id, token_hash, csrf_hash) VALUES ($1, sha256($2::text::bytea), sha256($3::text::bytea))")
        .bind(id)
        .bind(&sesi.token)
        .bind(&sesi.csrf)
        .execute(&d.pool)
        .await
        .unwrap();
    (id, sesi)
}

/// Berkas baru milik `pemilik` (pengguna yang sudah ada) pada `status`, mencapainya lewat transisi sah.
async fn berkas(
    d: &Dunia,
    prodi: Uuid,
    pemilik: Option<Uuid>,
    nama: &str,
    nim: &str,
    langkah: &[&str],
) -> Uuid {
    let (mhs, id) = (Uuid::new_v4(), Uuid::new_v4());
    let mut sql = format!(
        "INSERT INTO mahasiswa_siakad (id, nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
           VALUES ('{mhs}', '{nim}', '{nama}', '{prodi}', 5, 3.50, 90, true, {pemilik});
         INSERT INTO berkas_immersion (id, mahasiswa_id, periode_id) VALUES ('{id}', '{mhs}', '{periode}');",
        periode = d.periode,
        pemilik = pemilik.map_or("NULL".to_string(), |p| format!("'{p}'")),
    );
    for l in langkah {
        sql.push_str(&format!(
            "UPDATE berkas_immersion SET status = '{l}' WHERE id = '{id}';"
        ));
    }
    sqlx::raw_sql(&sql).execute(&d.pool).await.unwrap();
    id
}

async fn mahasiswa(d: &Dunia, email: &str) -> (Uuid, Sesi) {
    pengguna(d, email, &[("mahasiswa", None, None)]).await
}

fn minta(path: &str, s: &Sesi) -> Request<Body> {
    Request::get(path)
        .header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf))
        .body(Body::empty())
        .unwrap()
}

async fn ambil(pool: &PgPool, path: &str, s: &Sesi) -> Value {
    let r = kirim(&bangun_router(status(pool, &[])), minta(path, s)).await;
    assert_eq!(
        r.status,
        200,
        "GET {path}: {}",
        String::from_utf8_lossy(&r.body)
    );
    r.json()
}

fn ids(j: &Value) -> Vec<String> {
    j["tugas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["berkas_id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn tanpa_sesi_ditolak_401(pool: PgPool) {
    let r = kirim(&bangun_router(status(&pool, &[])), get("/api/inbox")).await;
    assert_eq!(r.status, 401);
    assert!(r.json()["kode"].is_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn mahasiswa_hanya_melihat_tugas_berkasnya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    let (a, sesi_a) = mahasiswa(&d, "a@uji.test").await;
    let (b, _) = mahasiswa(&d, "b@uji.test").await;
    let milik_a = berkas(&d, d.prodi_x, Some(a), "Ani", "A1", &[]).await;
    let milik_b = berkas(&d, d.prodi_x, Some(b), "Budi", "B1", &[]).await;

    let j = ambil(&d.pool, "/api/inbox", &sesi_a).await;
    assert_eq!(ids(&j), vec![milik_a.to_string()]);
    assert!(!ids(&j).contains(&milik_b.to_string()));
    assert_eq!(j["total"], 1);
    let aksi: Vec<&str> = j["tugas"][0]["aksi_tersedia"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["aksi"].as_str().unwrap())
        .collect();
    assert!(aksi.contains(&"ajukan"), "aksi: {aksi:?}");
    assert_eq!(j["per_status"][0]["status"], "draf");
    assert_eq!(j["per_status"][0]["jumlah"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn kaprodi_hanya_melihat_prodinya_dan_hanya_status_yang_menunggu_perannya(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, kaprodi) = pengguna(&d, "kp@uji.test", &[("kaprodi", Some(d.prodi_x), None)]).await;
    let x = berkas(
        &d,
        d.prodi_x,
        None,
        "Xena",
        "X1",
        &["diajukan", "terverifikasi"],
    )
    .await;
    let y = berkas(
        &d,
        d.prodi_y,
        None,
        "Yudi",
        "Y1",
        &["diajukan", "terverifikasi"],
    )
    .await;
    // Masih draf: bukan menunggu Kaprodi.
    let draf = berkas(&d, d.prodi_x, None, "Dina", "X2", &[]).await;

    let j = ambil(&d.pool, "/api/inbox", &kaprodi).await;
    let hasil = ids(&j);
    assert_eq!(hasil, vec![x.to_string()]);
    assert!(!hasil.contains(&y.to_string()) && !hasil.contains(&draf.to_string()));
    assert_eq!(j["tugas"][0]["status"], "terverifikasi");
}

#[sqlx::test(migrations = "./migrations")]
async fn pengaju_tidak_menerima_tugas_memverifikasi_berkasnya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    // Satu orang memegang peran mahasiswa dan staf biro, dan sendiri yang mengajukan berkasnya.
    let (diri, sesi_diri) = pengguna(
        &d,
        "ganda@uji.test",
        &[
            ("mahasiswa", None, None),
            ("staf_biro_immersion", None, None),
        ],
    )
    .await;
    let (_, sesi_staf) =
        pengguna(&d, "staf@uji.test", &[("staf_biro_immersion", None, None)]).await;
    let id = berkas(&d, d.prodi_x, Some(diri), "Ganda", "G1", &["diajukan"]).await;
    sqlx::query("INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran) VALUES ('berkas_immersion', $1, 'draf', 'diajukan', 'ajukan', $2, 'mahasiswa')")
        .bind(id)
        .bind(diri)
        .execute(&d.pool)
        .await
        .unwrap();

    let aksi_dari = |j: &Value| -> Vec<String> {
        j["tugas"][0]["aksi_tersedia"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["aksi"].as_str().unwrap().to_string())
            .collect()
    };
    // Mengembalikan bukan persetujuan, jadi tetap tersedia; memverifikasi berkas sendiri tidak.
    let milik_sendiri = ambil(&d.pool, "/api/inbox", &sesi_diri).await;
    let sendiri = aksi_dari(&milik_sendiri);
    assert!(sendiri.contains(&"kembalikan".to_string()));
    assert!(
        !sendiri.contains(&"verifikasi".to_string()),
        "aksi: {sendiri:?}"
    );
    let orang_lain = ambil(&d.pool, "/api/inbox", &sesi_staf).await;
    assert_eq!(ids(&orang_lain), vec![id.to_string()]);
    assert!(aksi_dari(&orang_lain).contains(&"verifikasi".to_string()));
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_tanpa_urusan_dengan_berkas_dan_status_akhir_tidak_menghasilkan_tugas(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, bks) = pengguna(&d, "bks@uji.test", &[("biro_kerja_sama", None, None)]).await;
    let (_, staf) = pengguna(&d, "staf@uji.test", &[("staf_biro_immersion", None, None)]).await;
    // Berkas yang sudah berakhir dan berkas yang menunggu verifikasi.
    berkas(&d, d.prodi_x, None, "Mundur", "M1", &["mengundurkan_diri"]).await;
    let menunggu = berkas(&d, d.prodi_x, None, "Tunggu", "T1", &["diajukan"]).await;

    assert_eq!(ambil(&d.pool, "/api/inbox", &bks).await["total"], 0);
    assert_eq!(
        ids(&ambil(&d.pool, "/api/inbox", &staf).await),
        vec![menunggu.to_string()]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn paginasi_urutan_terlama_dan_pencarian(pool: PgPool) {
    let d = dunia(pool).await;
    let (_, staf) = pengguna(&d, "staf@uji.test", &[("staf_biro_immersion", None, None)]).await;
    let mut dibuat = Vec::new();
    for i in 0..5 {
        let id = berkas(
            &d,
            d.prodi_x,
            None,
            &format!("Peserta {i}"),
            &format!("N{i}"),
            &["diajukan"],
        )
        .await;
        // Berkas dengan nomor lebih kecil menunggu lebih lama.
        sqlx::query("UPDATE berkas_immersion SET status_sejak = now() - make_interval(days => $2) WHERE id = $1")
            .bind(id)
            .bind(10 - i)
            .execute(&d.pool)
            .await
            .unwrap();
        dibuat.push(id.to_string());
    }

    let h1 = ambil(&d.pool, "/api/inbox?ukuran=2&halaman=1", &staf).await;
    let h3 = ambil(&d.pool, "/api/inbox?ukuran=2&halaman=3", &staf).await;
    assert_eq!(h1["total"], 5);
    assert_eq!(ids(&h1), dibuat[0..2]);
    assert_eq!(ids(&h3), dibuat[4..5]);
    assert_eq!(
        h1["per_status"][0]["jumlah"], 5,
        "ringkasan menghitung semua tugas, bukan satu halaman"
    );

    // Ukuran dibatasi, halaman di luar jangkauan kosong.
    assert_eq!(
        ambil(&d.pool, "/api/inbox?ukuran=9999", &staf).await["ukuran"],
        50
    );
    assert!(ids(&ambil(&d.pool, "/api/inbox?halaman=99", &staf).await).is_empty());

    // Pencarian nama atau NIM; karakter pola tidak menjadi wildcard.
    let cari = ambil(&d.pool, "/api/inbox?cari=peserta%203", &staf).await;
    assert_eq!(ids(&cari), vec![dibuat[3].clone()]);
    assert_eq!(
        ambil(&d.pool, "/api/inbox?cari=n4", &staf).await["total"],
        1
    );
    assert_eq!(
        ambil(&d.pool, "/api/inbox?cari=%25", &staf).await["total"],
        0
    );
}
