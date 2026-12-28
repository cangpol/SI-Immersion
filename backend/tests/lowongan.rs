//! Tes M3: Lowongan dan titik absen. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    staf: Sesi,
    bks: Sesi,
    mahasiswa: Sesi,
    pic_a: Sesi,
    pic_b: Sesi,
    /// Memegang peran PIC (mitra A) sekaligus Staf Biro: untuk menguji "pengaju tidak boleh menyetujui".
    ganda: Sesi,
    mitra_a: Uuid,
    mitra_b: Uuid,
    program: Uuid,
}

async fn mitra_dengan_pks(pool: &PgPool, nama: &str, status_pks: &str, selesai: i32) -> Uuid {
    let m: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
    )
    .bind(nama)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, $2, (now() AT TIME ZONE 'Asia/Jakarta')::date - 30,
                 (now() AT TIME ZONE 'Asia/Jakarta')::date + $3, $4::status_pks)",
    )
    .bind(m)
    .bind(format!("PKS/{nama}"))
    .bind(selesai)
    .bind(status_pks)
    .execute(pool)
    .await
    .unwrap();
    m
}

async fn dunia(pool: PgPool) -> Dunia {
    let mitra_a = mitra_dengan_pks(&pool, "A", "berlaku", 300).await;
    let mitra_b = mitra_dengan_pks(&pool, "B", "berlaku", 300).await;
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date, current_date + 365) RETURNING id",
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
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, 20) RETURNING id",
    )
    .bind(periode)
    .bind(skema)
    .bind(aturan)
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
    let (_, bks) = pengguna_dengan_sesi(
        &pool,
        "bks@uji.test",
        "kampus",
        &[("biro_kerja_sama", None, None)],
    )
    .await;
    let (_, mahasiswa) =
        pengguna_dengan_sesi(&pool, "m@uji.test", "kampus", &[("mahasiswa", None, None)]).await;
    let (_, pic_a) = pengguna_dengan_sesi(
        &pool,
        "pic-a@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_a))],
    )
    .await;
    let (_, pic_b) = pengguna_dengan_sesi(
        &pool,
        "pic-b@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra_b))],
    )
    .await;
    let (_, ganda) = pengguna_dengan_sesi(
        &pool,
        "ganda@uji.test",
        "kampus",
        &[
            ("pic_mitra", None, Some(mitra_a)),
            ("staf_biro_immersion", None, None),
        ],
    )
    .await;
    Dunia {
        pool,
        staf,
        bks,
        mahasiswa,
        pic_a,
        pic_b,
        ganda,
        mitra_a,
        mitra_b,
        program,
    }
}

fn isi(d: &Dunia) -> Value {
    json!({
        "program_id": d.program, "judul": "Analis Data Magang", "deskripsi": "Membantu tim analitik.",
        "kompetensi": "SQL, statistik", "kuota": 3, "lokasi": "Jakarta"
    })
}

fn id_dari(r: &common::Respons) -> Uuid {
    r.json()["id"].as_str().unwrap().parse().unwrap()
}

async fn buat(d: &Dunia, sesi: &Sesi, mitra: Uuid) -> Uuid {
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/mitra/{mitra}/lowongan"),
        sesi,
        Some(isi(d)),
    )
    .await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    id_dari(&r)
}

async fn tambah_titik(d: &Dunia, sesi: &Sesi, lowongan: Uuid, nama: &str) -> Uuid {
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/lowongan/{lowongan}/titik"),
        sesi,
        Some(json!({ "nama": nama, "latitude": -6.2, "longitude": 106.8 })),
    )
    .await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    let titik = r.json()["titik"].as_array().unwrap().clone();
    let t = titik.iter().find(|t| t["nama"] == nama).unwrap();
    t["id"].as_str().unwrap().parse().unwrap()
}

async fn aksi(d: &Dunia, sesi: &Sesi, id: Uuid, a: &str) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/lowongan/{id}/aksi"),
        sesi,
        Some(json!({ "aksi": a })),
    )
    .await
}

async fn verifikasi(d: &Dunia, sesi: &Sesi, titik: Uuid) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/titik-absen/{titik}/verifikasi"),
        sesi,
        None,
    )
    .await
}

async fn status_lowongan(d: &Dunia, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM lowongan WHERE id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

fn pesan(r: &common::Respons) -> String {
    r.json()["pesan"].as_str().unwrap_or_default().to_string()
}

/// Lowongan yang sudah Diajukan dengan satu titik; mengembalikan (lowongan, titik).
async fn diajukan(d: &Dunia) -> (Uuid, Uuid) {
    let l = buat(d, &d.pic_a, d.mitra_a).await;
    let t = tambah_titik(d, &d.pic_a, l, "Gerbang").await;
    assert_eq!(aksi(d, &d.pic_a, l, "ajukan").await.status, 200);
    (l, t)
}

// ------------------------------------------------------------------ membuat

#[sqlx::test(migrations = "./migrations")]
async fn lowongan_dibuat_pic_untuk_mitranya_sendiri_sebagai_draf(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/mitra/{}/lowongan", d.mitra_a);

    for (sesi, nama) in [
        (&d.staf, "staf"),
        (&d.bks, "bks"),
        (&d.mahasiswa, "mahasiswa"),
        (&d.pic_b, "pic mitra lain"),
    ] {
        let r = panggil(&d.pool, "POST", &url, sesi, Some(isi(&d))).await;
        assert_eq!(r.status, 403, "{nama}");
    }

    let r = panggil(&d.pool, "POST", &url, &d.pic_a, Some(isi(&d))).await;
    assert_eq!(r.status, 201);
    let j = r.json();
    assert_eq!(j["status"], "draf");
    assert_eq!(j["boleh_ubah"], true);
    assert_eq!(j["skema"], "Internship/Co-op");
    let id = id_dari(&r);
    let (aksi, ke): (String, String) = sqlx::query_as(
        "SELECT aksi, entitas FROM jejak_audit WHERE entitas_id = $1 AND aksi = 'buat_lowongan'",
    )
    .bind(id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((aksi.as_str(), ke.as_str()), ("buat_lowongan", "lowongan"));

    // Isian tidak valid
    let mut b = isi(&d);
    b["kuota"] = json!(0);
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.pic_a, Some(b))
            .await
            .status,
        422
    );
    let mut b = isi(&d);
    b["judul"] = json!("   ");
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.pic_a, Some(b))
            .await
            .status,
        422
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn lowongan_tidak_bisa_dibuat_untuk_mitra_dengan_pks_kedaluwarsa(pool: PgPool) {
    let d = dunia(pool).await;
    // PKS berstatus kedaluwarsa, dan PKS berstatus berlaku tetapi tanggalnya sudah lewat (job belum jalan).
    let kedaluwarsa = mitra_dengan_pks(&d.pool, "C", "kedaluwarsa", -1).await;
    let lewat_tanggal = mitra_dengan_pks(&d.pool, "D", "berlaku", -1).await;
    let draf = mitra_dengan_pks(&d.pool, "E", "draf", 300).await;
    for (mitra, nama) in [
        (kedaluwarsa, "kedaluwarsa"),
        (lewat_tanggal, "berlaku tapi lewat tanggal"),
        (draf, "belum berlaku"),
    ] {
        let (_, pic) = pengguna_dengan_sesi(
            &d.pool,
            &format!("pic-{nama}@uji.test"),
            "mitra",
            &[("pic_mitra", None, Some(mitra))],
        )
        .await;
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/mitra/{mitra}/lowongan"),
            &pic,
            Some(isi(&d)),
        )
        .await;
        assert_eq!(
            r.status,
            422,
            "{nama}: {}",
            String::from_utf8_lossy(&r.body)
        );
        assert!(
            r.json()["pesan"].as_str().unwrap().contains("PKS"),
            "{nama}: pesan harus menjelaskan PKS"
        );
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM lowongan WHERE mitra_id = $1")
            .bind(mitra)
            .fetch_one(&d.pool)
            .await
            .unwrap();
        assert_eq!(n, 0, "{nama}: tidak boleh ada lowongan tersimpan");
    }

    // Jaring pengaman terakhir: basis data menolak walau API dilewati.
    let langsung = sqlx::query(
        "INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'X', 1)",
    )
    .bind(kedaluwarsa)
    .bind(d.program)
    .execute(&d.pool)
    .await;
    assert!(langsung.is_err());
}

// ------------------------------------------------------------------ alur status

#[sqlx::test(migrations = "./migrations")]
async fn alur_lengkap_draf_diajukan_dipublikasikan_ditutup_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;

    // Belum ada titik: tidak bisa diajukan (422, menyebut titik).
    let r = aksi(&d, &d.pic_a, l, "ajukan").await;
    assert_eq!(r.status, 422);
    assert!(pesan(&r).contains("titik absen"), "{}", pesan(&r));

    let t1 = tambah_titik(&d, &d.pic_a, l, "Gerbang").await;
    let t2 = tambah_titik(&d, &d.pic_a, l, "Desa Sukamaju").await;
    let r = aksi(&d, &d.pic_a, l, "ajukan").await;
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    assert_eq!(r.json()["status"], "diajukan");
    assert_eq!(r.json()["boleh_ubah"], false);

    // Belum semua titik diverifikasi: tidak bisa dipublikasikan.
    assert_eq!(verifikasi(&d, &d.staf, t1).await.status, 200);
    let r = aksi(&d, &d.staf, l, "publikasikan").await;
    assert_eq!(r.status, 422);
    assert!(pesan(&r).contains("belum diverifikasi"), "{}", pesan(&r));
    assert_eq!(status_lowongan(&d, l).await, "diajukan");

    // Verifikasi ganda ditolak 409.
    assert_eq!(verifikasi(&d, &d.staf, t1).await.status, 409);

    assert_eq!(verifikasi(&d, &d.staf, t2).await.status, 200);
    let r = aksi(&d, &d.staf, l, "publikasikan").await;
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    assert_eq!(r.json()["status"], "dipublikasikan");

    let r = aksi(&d, &d.pic_a, l, "tutup").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "ditutup");

    let riwayat: Vec<(String, String)> = sqlx::query_as(
        "SELECT aksi, ke_status FROM riwayat_status WHERE entitas = 'lowongan' AND entitas_id = $1 ORDER BY id",
    )
    .bind(l)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    let urutan: Vec<(&str, &str)> = riwayat
        .iter()
        .map(|(a, k)| (a.as_str(), k.as_str()))
        .collect();
    assert_eq!(
        urutan,
        [
            ("ajukan", "diajukan"),
            ("publikasikan", "dipublikasikan"),
            ("tutup", "ditutup")
        ]
    );
    let diaudit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE entitas = 'titik_absen' AND aksi = 'verifikasi_titik_absen'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(diaudit, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn urutan_salah_ditolak_409(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;
    tambah_titik(&d, &d.pic_a, l, "Gerbang").await;

    // Dari Draf: tidak bisa langsung publikasikan, kembalikan, atau tutup.
    for a in ["publikasikan", "kembalikan", "tutup"] {
        let sesi = if a == "tutup" { &d.pic_a } else { &d.staf };
        assert_eq!(aksi(&d, sesi, l, a).await.status, 409, "{a} dari draf");
    }
    assert_eq!(aksi(&d, &d.pic_a, l, "ajukan").await.status, 200);
    // Diajukan: tidak bisa diajukan lagi atau ditutup.
    assert_eq!(aksi(&d, &d.pic_a, l, "ajukan").await.status, 409);
    assert_eq!(aksi(&d, &d.pic_a, l, "tutup").await.status, 409);
    assert_eq!(status_lowongan(&d, l).await, "diajukan");

    // Status tidak pernah diterima dari klien.
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/lowongan/{l}/aksi"),
        &d.staf,
        Some(json!({ "aksi": "publikasikan", "status": "dipublikasikan" })),
    )
    .await;
    assert!(r.status == 400 || r.status == 422, "{}", r.status);
    assert_eq!(status_lowongan(&d, l).await, "diajukan");
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_salah_dan_di_luar_cakupan_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;
    tambah_titik(&d, &d.pic_a, l, "Gerbang").await;

    // Draf: ajukan hanya PIC mitra pemilik.
    for (sesi, nama) in [
        (&d.staf, "staf"),
        (&d.bks, "bks"),
        (&d.mahasiswa, "mahasiswa"),
        (&d.pic_b, "pic mitra lain"),
    ] {
        assert_eq!(aksi(&d, sesi, l, "ajukan").await.status, 403, "{nama}");
    }
    assert_eq!(aksi(&d, &d.pic_a, l, "ajukan").await.status, 200);

    // Diajukan: PIC tidak boleh menyetujui atau mengembalikan; BKS dan mahasiswa juga tidak.
    for (sesi, nama) in [
        (&d.pic_a, "pic"),
        (&d.bks, "bks"),
        (&d.mahasiswa, "mahasiswa"),
    ] {
        assert_eq!(
            aksi(&d, sesi, l, "publikasikan").await.status,
            403,
            "{nama}"
        );
        assert_eq!(aksi(&d, sesi, l, "kembalikan").await.status, 403, "{nama}");
    }
    assert_eq!(status_lowongan(&d, l).await, "diajukan");

    // Dipublikasikan: Staf tidak boleh menutup atas nama mitra.
    let t: Uuid = sqlx::query_scalar("SELECT id FROM titik_absen WHERE lowongan_id = $1")
        .bind(l)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(verifikasi(&d, &d.pic_a, t).await.status, 403);
    assert_eq!(verifikasi(&d, &d.bks, t).await.status, 403);
    assert_eq!(verifikasi(&d, &d.staf, t).await.status, 200);
    assert_eq!(aksi(&d, &d.staf, l, "publikasikan").await.status, 200);
    assert_eq!(aksi(&d, &d.staf, l, "tutup").await.status, 403);
    assert_eq!(aksi(&d, &d.pic_b, l, "tutup").await.status, 403);
    assert_eq!(status_lowongan(&d, l).await, "dipublikasikan");
}

#[sqlx::test(migrations = "./migrations")]
async fn lowongan_hanya_terlihat_dalam_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    let la = buat(&d, &d.pic_a, d.mitra_a).await;
    let lb = buat(&d, &d.pic_b, d.mitra_b).await;

    // Detail mitra lain: 403.
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/lowongan/{lb}"),
            &d.pic_a,
            None
        )
        .await
        .status,
        403
    );
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/lowongan/{la}"),
            &d.mahasiswa,
            None
        )
        .await
        .status,
        403
    );

    // Daftar disaring cakupan, walau PIC meminta mitra lain.
    let r = panggil(&d.pool, "GET", "/api/lowongan", &d.pic_a, None).await;
    assert_eq!(r.status, 200);
    let j = r.json();
    assert_eq!(j["total"], 1);
    assert_eq!(j["lowongan"][0]["id"], la.to_string());
    let r = panggil(
        &d.pool,
        "GET",
        &format!("/api/lowongan?mitra_id={}", d.mitra_b),
        &d.pic_a,
        None,
    )
    .await;
    assert_eq!(r.json()["total"], 0);

    // Staf Biro melihat semua; filter status bekerja; status asing ditolak.
    assert_eq!(
        panggil(&d.pool, "GET", "/api/lowongan", &d.staf, None)
            .await
            .json()["total"],
        2
    );
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            "/api/lowongan?status=diajukan",
            &d.staf,
            None
        )
        .await
        .json()["total"],
        0
    );
    assert_eq!(
        panggil(&d.pool, "GET", "/api/lowongan?status=aneh", &d.staf, None)
            .await
            .status,
        422
    );
}

// ------------------------------------------------------------------ pengembalian

#[sqlx::test(migrations = "./migrations")]
async fn dikembalikan_ke_draf_dengan_alasan_dan_verifikasi_titik_dibatalkan(pool: PgPool) {
    let d = dunia(pool).await;
    let (l, t) = diajukan(&d).await;
    assert_eq!(verifikasi(&d, &d.staf, t).await.status, 200);

    // Alasan wajib.
    let r = aksi(&d, &d.staf, l, "kembalikan").await;
    assert_eq!(r.status, 422);
    assert!(pesan(&r).contains("alasan"), "{}", pesan(&r));

    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/lowongan/{l}/aksi"),
        &d.staf,
        Some(json!({ "aksi": "kembalikan", "alasan": "Titik absen terlalu jauh dari kantor." })),
    )
    .await;
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let j = r.json();
    assert_eq!(j["status"], "draf");
    assert_eq!(
        j["alasan_pengembalian"],
        "Titik absen terlalu jauh dari kantor."
    );
    assert_eq!(j["titik"][0]["terverifikasi"], false);
    // Hanya PIC pemilik yang boleh mengubah; Staf yang mengembalikan tidak.
    assert_eq!(j["boleh_ubah"], false);
    let sisi_pic = panggil(
        &d.pool,
        "GET",
        &format!("/api/lowongan/{l}"),
        &d.pic_a,
        None,
    )
    .await;
    assert_eq!(sisi_pic.json()["boleh_ubah"], true);

    // Revisi kembali ke pengaju: PIC boleh mengubah titik lalu mengajukan ulang.
    let r = panggil(
        &d.pool,
        "PUT",
        &format!("/api/titik-absen/{t}"),
        &d.pic_a,
        Some(json!({ "nama": "Kantor pusat", "latitude": -6.21, "longitude": 106.81, "radius_m": 50 })),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["titik"][0]["radius_m"], 50);
    assert_eq!(aksi(&d, &d.pic_a, l, "ajukan").await.status, 200);
    let alasan: Option<String> = sqlx::query_scalar(
        "SELECT alasan FROM riwayat_status WHERE entitas = 'lowongan' AND entitas_id = $1 AND aksi = 'kembalikan'",
    )
    .bind(l)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        alasan.as_deref(),
        Some("Titik absen terlalu jauh dari kantor.")
    );
}

// ------------------------------------------------------------------ titik absen

#[sqlx::test(migrations = "./migrations")]
async fn titik_divalidasi_dan_hanya_diubah_pic_saat_draf(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;
    let url = format!("/api/lowongan/{l}/titik");

    for (b, nama) in [
        (
            json!({ "nama": "X", "latitude": 91.0, "longitude": 0.0 }),
            "lintang",
        ),
        (
            json!({ "nama": "X", "latitude": 0.0, "longitude": 181.0 }),
            "bujur",
        ),
        (
            json!({ "nama": "X", "latitude": 0.0, "longitude": 0.0, "radius_m": 5 }),
            "radius kecil",
        ),
        (
            json!({ "nama": "X", "latitude": 0.0, "longitude": 0.0, "radius_m": 6000 }),
            "radius besar",
        ),
        (
            json!({ "nama": " ", "latitude": 0.0, "longitude": 0.0 }),
            "nama kosong",
        ),
    ] {
        assert_eq!(
            panggil(&d.pool, "POST", &url, &d.pic_a, Some(b))
                .await
                .status,
            422,
            "{nama}"
        );
    }

    // Radius bawaan 100 m.
    let t = tambah_titik(&d, &d.pic_a, l, "Gerbang").await;
    let radius: i32 = sqlx::query_scalar("SELECT radius_m FROM titik_absen WHERE id = $1")
        .bind(t)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(radius, 100);

    // Selain PIC pemilik: 403.
    let b = json!({ "nama": "Y", "latitude": 0.0, "longitude": 0.0 });
    for sesi in [&d.pic_b, &d.staf, &d.bks] {
        assert_eq!(
            panggil(&d.pool, "POST", &url, sesi, Some(b.clone()))
                .await
                .status,
            403
        );
        assert_eq!(
            panggil(
                &d.pool,
                "PUT",
                &format!("/api/titik-absen/{t}"),
                sesi,
                Some(b.clone())
            )
            .await
            .status,
            403
        );
        assert_eq!(
            panggil(
                &d.pool,
                "DELETE",
                &format!("/api/titik-absen/{t}"),
                sesi,
                None
            )
            .await
            .status,
            403
        );
    }

    // Setelah diajukan, titik terkunci (409) sampai dikembalikan.
    assert_eq!(aksi(&d, &d.pic_a, l, "ajukan").await.status, 200);
    assert_eq!(
        panggil(&d.pool, "POST", &url, &d.pic_a, Some(b.clone()))
            .await
            .status,
        409
    );
    assert_eq!(
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/titik-absen/{t}"),
            &d.pic_a,
            Some(b.clone())
        )
        .await
        .status,
        409
    );
    assert_eq!(
        panggil(
            &d.pool,
            "DELETE",
            &format!("/api/titik-absen/{t}"),
            &d.pic_a,
            None
        )
        .await
        .status,
        409
    );
    // Lowongan yang sudah diajukan juga tidak bisa diubah isinya.
    assert_eq!(
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/lowongan/{l}"),
            &d.pic_a,
            Some(json!({ "judul": "Baru", "kuota": 2 }))
        )
        .await
        .status,
        409
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn titik_dapat_dihapus_dan_diubah_saat_draf_dengan_jejak_audit(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;
    let t = tambah_titik(&d, &d.pic_a, l, "Gerbang").await;
    let r = panggil(
        &d.pool,
        "DELETE",
        &format!("/api/titik-absen/{t}"),
        &d.pic_a,
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["titik"].as_array().unwrap().len(), 0);
    let aksi_audit: Vec<String> = sqlx::query_scalar(
        "SELECT aksi FROM jejak_audit WHERE entitas = 'titik_absen' AND entitas_id = $1 ORDER BY id",
    )
    .bind(t)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(aksi_audit, ["tambah_titik_absen", "hapus_titik_absen"]);
}

// ------------------------------------------------------------------ satu jalur

#[sqlx::test(migrations = "./migrations")]
async fn pengaju_tidak_boleh_memverifikasi_atau_mempublikasikan_lowongannya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    // Pengguna yang berperan PIC (mitra A) sekaligus Staf Biro mengajukan lowongan.
    let l = buat(&d, &d.ganda, d.mitra_a).await;
    let t = tambah_titik(&d, &d.ganda, l, "Gerbang").await;
    assert_eq!(aksi(&d, &d.ganda, l, "ajukan").await.status, 200);

    let r = verifikasi(&d, &d.ganda, t).await;
    assert_eq!(r.status, 403);
    assert!(pesan(&r).contains("mengajukan"), "{}", pesan(&r));
    assert_eq!(aksi(&d, &d.ganda, l, "kembalikan").await.status, 403);

    // Staf lain memverifikasi; pengaju tetap tidak boleh mempublikasikan.
    assert_eq!(verifikasi(&d, &d.staf, t).await.status, 200);
    assert_eq!(aksi(&d, &d.ganda, l, "publikasikan").await.status, 403);
    assert_eq!(status_lowongan(&d, l).await, "diajukan");
    assert_eq!(aksi(&d, &d.staf, l, "publikasikan").await.status, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn publikasi_ditolak_bila_pks_kedaluwarsa_setelah_diajukan(pool: PgPool) {
    let d = dunia(pool).await;
    let (l, t) = diajukan(&d).await;
    assert_eq!(verifikasi(&d, &d.staf, t).await.status, 200);

    // PKS habis di antara pengajuan dan publikasi (job kedaluwarsa).
    sqlx::query("UPDATE pks SET status = 'kedaluwarsa' WHERE mitra_id = $1")
        .bind(d.mitra_a)
        .execute(&d.pool)
        .await
        .unwrap();
    let r = aksi(&d, &d.staf, l, "publikasikan").await;
    assert_eq!(r.status, 422, "{}", String::from_utf8_lossy(&r.body));
    assert!(pesan(&r).contains("PKS"), "{}", pesan(&r));
    assert_eq!(status_lowongan(&d, l).await, "diajukan");
}

#[sqlx::test(migrations = "./migrations")]
async fn pilihan_program_untuk_formulir_hanya_nama_skema_dan_periode(pool: PgPool) {
    let d = dunia(pool).await;
    let r = panggil(
        &d.pool,
        "GET",
        "/api/lowongan/program-tersedia",
        &d.pic_a,
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let j = r.json();
    assert_eq!(j.as_array().unwrap().len(), 1);
    assert_eq!(j[0]["skema"], "Internship/Co-op");
    assert!(j[0].get("kuota").is_none() && j[0].get("aturan_skema_id").is_none());
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            "/api/lowongan/program-tersedia",
            &d.mahasiswa,
            None
        )
        .await
        .status,
        403
    );
    // Program yang sudah selesai tidak ditawarkan.
    sqlx::query("UPDATE program SET status = 'selesai'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = panggil(
        &d.pool,
        "GET",
        "/api/lowongan/program-tersedia",
        &d.pic_a,
        None,
    )
    .await;
    assert_eq!(r.json().as_array().unwrap().len(), 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn uang_saku_diisi_pic_boleh_kosong_dan_dibatasi(pool: PgPool) {
    let d = dunia(pool).await;
    let l = buat(&d, &d.pic_a, d.mitra_a).await;
    let url = format!("/api/lowongan/{l}");
    let r = panggil(&d.pool, "GET", &url, &d.pic_a, None).await.json();
    assert!(r["uang_saku"].is_null(), "belum diumumkan: {r}");

    let mut b = isi(&d);
    b.as_object_mut().unwrap().remove("program_id");
    for (nilai, status) in [
        (json!(2_500_000), 200),
        (json!(0), 200),
        (json!(-1), 422),
        (json!(100_000_001), 422),
        (Value::Null, 200),
    ] {
        b["uang_saku"] = nilai.clone();
        let r = panggil(&d.pool, "PUT", &url, &d.pic_a, Some(b.clone())).await;
        assert_eq!(
            r.status,
            status,
            "{nilai}: {}",
            String::from_utf8_lossy(&r.body)
        );
        if status == 200 {
            assert_eq!(r.json()["uang_saku"], nilai);
        }
    }
}
