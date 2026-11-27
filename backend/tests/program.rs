//! Tes M2: Periode, Program, dan Aturan Skema (termasuk penguncian). Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use immersion_backend::{konteks::KonteksPermintaan, modules::program::kunci_aturan_periode};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    staf: Sesi,
    kaprodi: Sesi,
    mahasiswa: Sesi,
    skema_internship: Uuid,
    skema_riset: Uuid,
}

async fn skema(pool: &PgPool, jenis: &str) -> Uuid {
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM skema WHERE jenis = $1::jenis_skema")
        .bind(jenis)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'F1') RETURNING id",
    )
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
    let (_, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kp@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi), None)],
    )
    .await;
    let (_, mahasiswa) =
        pengguna_dengan_sesi(&pool, "m@uji.test", "kampus", &[("mahasiswa", None, None)]).await;
    Dunia {
        skema_internship: skema(&pool, "internship_coop").await,
        skema_riset: skema(&pool, "research_outreach").await,
        pool,
        staf,
        kaprodi,
        mahasiswa,
    }
}

async fn periode(d: &Dunia, nama: &str, buka: &str, tutup: &str) -> Uuid {
    let r = panggil(
        &d.pool,
        "POST",
        "/api/periode",
        &d.staf,
        Some(json!({ "nama": nama, "tanggal_buka": buka, "tanggal_tutup": tutup })),
    )
    .await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    r.json()["id"].as_str().unwrap().parse().unwrap()
}

async fn program(d: &Dunia, periode: Uuid, skema: Uuid, salin: Option<Uuid>) -> Value {
    let mut b = json!({ "periode_id": periode, "skema_id": skema, "kuota": 20 });
    if let Some(s) = salin {
        b["salin_dari_aturan_id"] = json!(s);
    }
    let r = panggil(&d.pool, "POST", "/api/program", &d.staf, Some(b)).await;
    assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
    r.json()
}

fn id(j: &Value, k: &str) -> Uuid {
    j[k].as_str().unwrap().parse().unwrap()
}

fn konteks() -> KonteksPermintaan {
    KonteksPermintaan {
        id_permintaan: "tes-gate".into(),
        ip: None,
        pelaku: None,
    }
}

fn aturan_sah() -> Value {
    json!({
        "syarat_eligibilitas": { "ipk_minimum": 2.75, "sks_lulus_minimum": 100, "semester_minimum": 5 },
        "dokumen_wajib": ["cv", "portofolio"],
        "templat_la": "Perjanjian tiga pihak ...",
        "jenis_laporan": [{ "nama": "Logbook", "frekuensi": "mingguan" }],
        "rubrik": [{ "nama": "Nilai mitra", "bobot": 60 }, { "nama": "Nilai dosen", "bobot": 40 }]
    })
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_menentukan_siapa_boleh_melihat_dan_mengelola(pool: PgPool) {
    let d = dunia(pool).await;
    let baru = json!({ "nama": "P", "tanggal_buka": "2026-08-01", "tanggal_tutup": "2027-07-31" });

    // Tanpa sesi: 401.
    let r = common::kirim(
        &immersion_backend::app::bangun_router(common::status(&d.pool, &[])),
        common::get("/api/periode"),
    )
    .await;
    assert_eq!(r.status, 401);
    // Mahasiswa: tidak boleh melihat maupun mengubah.
    assert_eq!(
        panggil(&d.pool, "GET", "/api/periode", &d.mahasiswa, None)
            .await
            .status,
        403
    );
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            "/api/periode",
            &d.mahasiswa,
            Some(baru.clone())
        )
        .await
        .status,
        403
    );
    // Kaprodi: boleh melihat, tidak boleh mengubah (pemilik keputusan hanya Biro Immersion).
    assert_eq!(
        panggil(&d.pool, "GET", "/api/periode", &d.kaprodi, None)
            .await
            .status,
        200
    );
    assert_eq!(
        panggil(&d.pool, "GET", "/api/skema", &d.kaprodi, None)
            .await
            .status,
        200
    );
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            "/api/periode",
            &d.kaprodi,
            Some(baru.clone())
        )
        .await
        .status,
        403
    );
    let p = panggil(&d.pool, "POST", "/api/periode", &d.staf, Some(baru)).await;
    assert_eq!(p.status, 201);
    let pid = id(&p.json(), "id");
    assert_eq!(
        panggil(
            &d.pool,
            "POST",
            "/api/program",
            &d.kaprodi,
            Some(json!({ "periode_id": pid, "skema_id": d.skema_internship, "kuota": 5 }))
        )
        .await
        .status,
        403
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn periode_divalidasi_dan_tercatat_di_audit(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "Angkatan 2026", "2026-08-01", "2027-07-31").await;

    let kirim = |nama: &str, buka: &str, tutup: &str| {
        Some(json!({ "nama": nama, "tanggal_buka": buka, "tanggal_tutup": tutup }))
    };
    let dobel = panggil(
        &d.pool,
        "POST",
        "/api/periode",
        &d.staf,
        kirim("Angkatan 2026", "2027-08-01", "2028-07-31"),
    )
    .await;
    assert_eq!(dobel.status, 409);
    let terbalik = panggil(
        &d.pool,
        "POST",
        "/api/periode",
        &d.staf,
        kirim("Z", "2027-08-01", "2027-07-31"),
    )
    .await;
    assert_eq!(terbalik.status, 422);
    assert!(terbalik.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("setelah tanggal buka"));
    let rusak = panggil(
        &d.pool,
        "POST",
        "/api/periode",
        &d.staf,
        kirim("Z", "17/11/2026", "2027-07-31"),
    )
    .await;
    assert_eq!(rusak.status, 422);

    let ubah = panggil(
        &d.pool,
        "PUT",
        &format!("/api/periode/{pid}"),
        &d.staf,
        kirim("Angkatan 2026/2027", "2026-08-01", "2027-07-31"),
    )
    .await;
    assert_eq!(ubah.status, 200);
    assert_eq!(ubah.json()["nama"], "Angkatan 2026/2027");
    let hilang = panggil(
        &d.pool,
        "PUT",
        &format!("/api/periode/{}", Uuid::new_v4()),
        &d.staf,
        kirim("A", "2026-08-01", "2027-07-31"),
    )
    .await;
    assert_eq!(hilang.status, 404);

    let aksi: Vec<String> = sqlx::query_scalar(
        "SELECT aksi FROM jejak_audit WHERE entitas = 'periode' AND entitas_id = $1 ORDER BY id",
    )
    .bind(pid)
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(aksi, vec!["buat_periode", "ubah_periode"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn program_dibuat_bersama_aturan_awal_dan_satu_per_skema_per_periode(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let pr = program(&d, pid, d.skema_internship, None).await;
    assert_eq!(pr["aturan_versi"], 1);
    assert_eq!(pr["aturan_terkunci"], false);
    assert_eq!(pr["status"], "draf");

    let dobel = panggil(
        &d.pool,
        "POST",
        "/api/program",
        &d.staf,
        Some(json!({ "periode_id": pid, "skema_id": d.skema_internship, "kuota": 5 })),
    )
    .await;
    assert_eq!(dobel.status, 409);
    // Gagal membuat tidak meninggalkan aturan yatim.
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM aturan_skema")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(jumlah, 1);

    for kuota in [0, -3] {
        let r = panggil(
            &d.pool,
            "POST",
            "/api/program",
            &d.staf,
            Some(json!({ "periode_id": pid, "skema_id": d.skema_riset, "kuota": kuota })),
        )
        .await;
        assert_eq!(r.status, 422, "kuota {kuota}");
    }
    let tak_ada = panggil(
        &d.pool,
        "POST",
        "/api/program",
        &d.staf,
        Some(json!({ "periode_id": Uuid::new_v4(), "skema_id": d.skema_riset, "kuota": 5 })),
    )
    .await;
    assert_eq!(tak_ada.status, 404);

    let daftar = panggil(
        &d.pool,
        "GET",
        &format!("/api/program?periode_id={pid}"),
        &d.kaprodi,
        None,
    )
    .await
    .json();
    assert_eq!(daftar.as_array().unwrap().len(), 1);
    assert_eq!(daftar[0]["skema"], "Internship/Co-op");
}

#[sqlx::test(migrations = "./migrations")]
async fn kuota_hanya_berubah_sebelum_program_dibuka(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let pr = program(&d, pid, d.skema_internship, None).await;
    let url = format!("/api/program/{}", pr["id"].as_str().unwrap());

    let ok = panggil(&d.pool, "PUT", &url, &d.staf, Some(json!({ "kuota": 35 }))).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.json()["kuota"], 35);
    assert_eq!(
        panggil(&d.pool, "PUT", &url, &d.staf, Some(json!({ "kuota": 0 })))
            .await
            .status,
        422
    );

    sqlx::query("UPDATE program SET status = 'dibuka' WHERE id = $1")
        .bind(id(&pr, "id"))
        .execute(&d.pool)
        .await
        .unwrap();
    let r = panggil(&d.pool, "PUT", &url, &d.staf, Some(json!({ "kuota": 50 }))).await;
    assert_eq!(r.status, 409);
    let daftar = panggil(
        &d.pool,
        "GET",
        &format!("/api/program?periode_id={pid}"),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(daftar[0]["kuota"], 35);
}

#[sqlx::test(migrations = "./migrations")]
async fn aturan_skema_disimpan_dalam_bentuk_yang_dibaca_mesin_status(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let pr = program(&d, pid, d.skema_internship, None).await;
    let url = format!(
        "/api/aturan-skema/{}",
        pr["aturan_skema_id"].as_str().unwrap()
    );

    let r = panggil(&d.pool, "PUT", &url, &d.staf, Some(aturan_sah())).await;
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let j = panggil(&d.pool, "GET", &url, &d.kaprodi, None).await.json();
    assert_eq!(j["isi"]["syarat_eligibilitas"]["ipk_minimum"], 2.75);
    assert_eq!(j["isi"]["rubrik"].as_array().unwrap().len(), 2);
    assert_eq!(j["dikunci_pada"], Value::Null);

    // Kolom mentah persis seperti yang dibaca workflow::prasyarat.
    let (syarat, dokumen): (Value, Value) =
        sqlx::query_as("SELECT syarat_eligibilitas, dokumen_wajib FROM aturan_skema WHERE id = $1")
            .bind(id(&pr, "aturan_skema_id"))
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(
        syarat,
        json!({ "ipk_minimum": 2.75, "sks_lulus_minimum": 100, "semester_minimum": 5 })
    );
    assert_eq!(dokumen, json!(["cv", "portofolio"]));

    let a: Vec<String> =
        sqlx::query_scalar("SELECT aksi FROM jejak_audit WHERE entitas = 'aturan_skema'")
            .fetch_all(&d.pool)
            .await
            .unwrap();
    assert_eq!(a, vec!["ubah_aturan_skema"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn aturan_yang_tidak_sah_ditolak_dengan_semua_alasannya(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let pr = program(&d, pid, d.skema_internship, None).await;
    let url = format!(
        "/api/aturan-skema/{}",
        pr["aturan_skema_id"].as_str().unwrap()
    );

    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.staf,
        Some(json!({
            "syarat_eligibilitas": { "ipk_minimum": 4.5 },
            "dokumen_wajib": ["CV Saya"],
            "rubrik": [{ "nama": "Nilai mitra", "bobot": 70 }]
        })),
    )
    .await;
    assert_eq!(r.status, 422);
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(pesan.contains("IPK minimum"), "{pesan}");
    assert!(pesan.contains("CV Saya"), "{pesan}");
    assert!(pesan.contains("berjumlah 70, harus tepat 100"), "{pesan}");

    // Kunci syarat yang tidak dikenal mesin status ditolak, bukan disimpan diam-diam.
    let asing = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.staf,
        Some(json!({ "syarat_eligibilitas": { "tinggi_badan": 170 } })),
    )
    .await;
    assert_eq!(asing.status, 422);
    let kunci_asing = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.staf,
        Some(json!({ "dikunci_pada": "2026-01-01" })),
    )
    .await;
    assert_eq!(kunci_asing.status, 422);

    // Tidak ada yang tersimpan.
    let j = panggil(&d.pool, "GET", &url, &d.staf, None).await.json();
    assert_eq!(j["isi"]["dokumen_wajib"], json!([]));
}

#[sqlx::test(migrations = "./migrations")]
async fn aturan_terkunci_tidak_bisa_diubah_lewat_api_maupun_basis_data(pool: PgPool) {
    let d = dunia(pool).await;
    let pid = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let pr = program(&d, pid, d.skema_internship, None).await;
    let aturan_id = id(&pr, "aturan_skema_id");
    let url = format!("/api/aturan-skema/{aturan_id}");
    assert_eq!(
        panggil(&d.pool, "PUT", &url, &d.staf, Some(aturan_sah()))
            .await
            .status,
        200
    );

    // Gate Program Readiness lolos: modul Gate mengunci seluruh aturan periode ini.
    assert_eq!(
        kunci_aturan_periode(&d.pool, &konteks(), pid)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        kunci_aturan_periode(&d.pool, &konteks(), pid)
            .await
            .unwrap(),
        0,
        "mengunci dua kali tidak mengubah apa pun"
    );

    let ubah = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.staf,
        Some(json!({ "dokumen_wajib": ["cv"] })),
    )
    .await;
    assert_eq!(ubah.status, 409);
    let pesan = ubah.json()["pesan"].as_str().unwrap().to_string();
    assert!(pesan.contains("sudah dikunci"), "{pesan}");
    assert!(pesan.contains("periode berikutnya"), "{pesan}");

    // Isi tetap utuh, dan penanda terkunci terbaca.
    let j = panggil(&d.pool, "GET", &url, &d.staf, None).await.json();
    assert_eq!(j["isi"]["dokumen_wajib"], json!(["cv", "portofolio"]));
    assert!(j["dikunci_pada"].is_string());
    let daftar = panggil(
        &d.pool,
        "GET",
        &format!("/api/program?periode_id={pid}"),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(daftar[0]["aturan_terkunci"], true);

    // Pagar terakhir di basis data: UPDATE dan DELETE langsung juga ditolak, termasuk oleh pemilik tabel.
    let upd = sqlx::query("UPDATE aturan_skema SET templat_la = 'diubah diam-diam' WHERE id = $1")
        .bind(aturan_id)
        .execute(&d.pool)
        .await;
    assert!(upd.is_err(), "UPDATE langsung harus ditolak");
    let del = sqlx::query("DELETE FROM aturan_skema WHERE id = $1")
        .bind(aturan_id)
        .execute(&d.pool)
        .await;
    assert!(del.is_err(), "DELETE langsung harus ditolak");

    // Tidak ada endpoint untuk mengunci atau membuka kunci dari luar.
    for (metode, path) in [
        ("POST", format!("{url}/kunci")),
        ("DELETE", url.clone()),
        ("PATCH", url.clone()),
    ] {
        let r = panggil(&d.pool, metode, &path, &d.staf, Some(json!({}))).await;
        assert!(
            r.status == 404 || r.status == 405,
            "{metode} {path} -> {}",
            r.status
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn perubahan_untuk_periode_berikutnya_lewat_versi_baru(pool: PgPool) {
    let d = dunia(pool).await;
    let p1 = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let p2 = periode(&d, "P2", "2027-08-01", "2028-07-31").await;
    let pr1 = program(&d, p1, d.skema_internship, None).await;
    let a1 = id(&pr1, "aturan_skema_id");
    assert_eq!(
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/aturan-skema/{a1}"),
            &d.staf,
            Some(aturan_sah())
        )
        .await
        .status,
        200
    );
    kunci_aturan_periode(&d.pool, &konteks(), p1).await.unwrap();

    // Program periode berikutnya menyalin aturan terkunci menjadi versi 2 yang masih bisa diubah.
    let pr2 = program(&d, p2, d.skema_internship, Some(a1)).await;
    assert_eq!(pr2["aturan_versi"], 2);
    assert_eq!(pr2["aturan_terkunci"], false);
    let a2 = id(&pr2, "aturan_skema_id");
    assert_ne!(a1, a2);
    let salinan = panggil(
        &d.pool,
        "GET",
        &format!("/api/aturan-skema/{a2}"),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(salinan["isi"]["dokumen_wajib"], json!(["cv", "portofolio"]));
    assert_eq!(salinan["isi"]["syarat_eligibilitas"]["ipk_minimum"], 2.75);

    let mut baru = aturan_sah();
    baru["syarat_eligibilitas"]["ipk_minimum"] = json!(3.0);
    assert_eq!(
        panggil(
            &d.pool,
            "PUT",
            &format!("/api/aturan-skema/{a2}"),
            &d.staf,
            Some(baru)
        )
        .await
        .status,
        200
    );

    // Versi lama (angkatan yang berjalan) tidak tersentuh.
    let lama = panggil(
        &d.pool,
        "GET",
        &format!("/api/aturan-skema/{a1}"),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(lama["isi"]["syarat_eligibilitas"]["ipk_minimum"], 2.75);
    assert_eq!(lama["versi"], 1);
    assert!(lama["dikunci_pada"].is_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn salinan_aturan_hanya_dari_skema_sama_dan_periode_lain(pool: PgPool) {
    let d = dunia(pool).await;
    let p1 = periode(&d, "P1", "2026-08-01", "2027-07-31").await;
    let p2 = periode(&d, "P2", "2027-08-01", "2028-07-31").await;
    let pr1 = program(&d, p1, d.skema_internship, None).await;
    let a1 = id(&pr1, "aturan_skema_id");

    let coba = |periode: Uuid, skema: Uuid, sumber: Uuid| {
        Some(
            json!({ "periode_id": periode, "skema_id": skema, "kuota": 5, "salin_dari_aturan_id": sumber }),
        )
    };
    let skema_lain = panggil(
        &d.pool,
        "POST",
        "/api/program",
        &d.staf,
        coba(p2, d.skema_riset, a1),
    )
    .await;
    assert_eq!(skema_lain.status, 422);
    let periode_sama = panggil(
        &d.pool,
        "POST",
        "/api/program",
        &d.staf,
        coba(p1, d.skema_riset, a1),
    )
    .await;
    assert_eq!(periode_sama.status, 422);
    let hilang = panggil(
        &d.pool,
        "POST",
        "/api/program",
        &d.staf,
        coba(p2, d.skema_internship, Uuid::new_v4()),
    )
    .await;
    assert_eq!(hilang.status, 404);
    // Semua percobaan gagal: tidak ada aturan tambahan yang tertinggal.
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM aturan_skema")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(jumlah, 1);
}

/// Aturan Skema boleh memperketat, tidak boleh menurunkan batas SKS periode; salinan aturan lama yang lebih rendah
/// dikosongkan sehingga batas universitas yang berlaku.
#[sqlx::test]
async fn aturan_skema_tidak_bisa_menurunkan_batas_sks_periode(pool: PgPool) {
    let d = dunia(pool).await;
    let sk = skema(&d.pool, "internship_coop").await;
    let p1 = periode(&d, "Periode A", "2027-01-11", "2028-01-07").await;
    let pr = program(&d, p1, sk, None).await;
    let url = format!("/api/aturan-skema/{}", id(&pr, "aturan_skema_id"));
    let isi = |sks: Value| json!({ "syarat_eligibilitas": { "sks_lulus_minimum": sks } });

    let r = panggil(&d.pool, "PUT", &url, &d.staf, Some(isi(json!(79)))).await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("tidak boleh di bawah 80"));
    for sah in [json!(80), json!(110), Value::Null] {
        let r = panggil(&d.pool, "PUT", &url, &d.staf, Some(isi(sah))).await;
        assert_eq!(r.status, 200, "{:?}", r.json());
    }

    // Data lama yang terlanjur rendah, disalin ke periode berikutnya.
    sqlx::query(
        "UPDATE aturan_skema SET syarat_eligibilitas = '{\"sks_lulus_minimum\": 60}' WHERE id = $1",
    )
    .bind(id(&pr, "aturan_skema_id"))
    .execute(&d.pool)
    .await
    .unwrap();
    let p2 = periode(&d, "Periode B", "2028-01-10", "2029-01-05").await;
    let baru = program(&d, p2, sk, Some(id(&pr, "aturan_skema_id"))).await;
    let syarat: Value =
        sqlx::query_scalar("SELECT syarat_eligibilitas FROM aturan_skema WHERE id = $1")
            .bind(id(&baru, "aturan_skema_id"))
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(syarat, json!({}));
}
