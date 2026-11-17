//! Tes M4: pendaftaran mahasiswa, eligibilitas otomatis, dan antrean verifikasi/validasi. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    prodi_x: Uuid,
    program: Uuid,
    ani: Sesi,
    budi: Sesi,
    tanpa_siakad: Sesi,
    staf: Sesi,
    kaprodi_x: Sesi,
    kaprodi_y: Sesi,
}

async fn mahasiswa_siakad(pool: &PgPool, prodi: Uuid, pengguna: Uuid, nim: &str, ipk: f64) {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, $1, $2, 5, $3::float8::numeric(3,2), 90, true, $4)",
    )
    .bind(nim)
    .bind(prodi)
    .bind(ipk)
    .bind(pengguna)
    .execute(pool)
    .await
    .unwrap();
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'Fak 1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let prodi_y: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('Y', 'Prodi Y', 'Fak 1') RETURNING id",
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
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id, syarat_eligibilitas, dokumen_wajib)
         VALUES ($1, $2, '{\"ipk_minimum\": 3.0, \"sks_lulus_minimum\": 80, \"semester_minimum\": 5}', '[\"cv\"]')
         RETURNING id",
    )
    .bind(skema)
    .bind(periode)
    .fetch_one(&pool)
    .await
    .unwrap();
    let program: Uuid = sqlx::query_scalar(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status)
         VALUES ($1, $2, $3, 20, 'dibuka') RETURNING id",
    )
    .bind(periode)
    .bind(skema)
    .bind(aturan)
    .fetch_one(&pool)
    .await
    .unwrap();

    let (ani_id, ani) = pengguna_dengan_sesi(
        &pool,
        "ani@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    mahasiswa_siakad(&pool, prodi_x, ani_id, "A1", 3.5).await;
    let (budi_id, budi) = pengguna_dengan_sesi(
        &pool,
        "budi@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    mahasiswa_siakad(&pool, prodi_x, budi_id, "B1", 2.5).await;
    let (_, tanpa_siakad) =
        pengguna_dengan_sesi(&pool, "x@uji.test", "kampus", &[("mahasiswa", None, None)]).await;
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (_, kaprodi_x) = pengguna_dengan_sesi(
        &pool,
        "kx@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_x), None)],
    )
    .await;
    let (_, kaprodi_y) = pengguna_dengan_sesi(
        &pool,
        "ky@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi_y), None)],
    )
    .await;
    Dunia {
        pool,
        prodi_x,
        program,
        ani,
        budi,
        tanpa_siakad,
        staf,
        kaprodi_x,
        kaprodi_y,
    }
}

fn id_dari(r: &common::Respons) -> Uuid {
    r.json()["id"].as_str().unwrap().parse().unwrap()
}

async fn daftar(d: &Dunia, sesi: &Sesi) -> Uuid {
    let r = panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        sesi,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    id_dari(&r)
}

async fn aksi(
    d: &Dunia,
    sesi: &Sesi,
    berkas: Uuid,
    aksi: &str,
    alasan: Option<&str>,
) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{berkas}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi, "alasan": alasan })),
    )
    .await
}

async fn tambah_dokumen(d: &Dunia, berkas: Uuid, jenis: &str) {
    sqlx::query(
        "INSERT INTO dokumen_berkas (berkas_id, jenis, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
         VALUES ($1, $2, gen_random_uuid()::text, 'f.pdf', 'application/pdf', 1000, decode(repeat('ab', 32), 'hex'),
                 (SELECT pengguna_id FROM mahasiswa_siakad m JOIN berkas_immersion b ON b.mahasiswa_id = m.id WHERE b.id = $1))",
    )
    .bind(berkas)
    .bind(jenis)
    .execute(&d.pool)
    .await
    .unwrap();
}

async fn kirim_daftar(d: &Dunia, sesi: &Sesi, body: Value) -> common::Respons {
    panggil(&d.pool, "POST", "/api/pendaftaran", sesi, Some(body)).await
}

async fn status_db(d: &Dunia, berkas: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn saya_menampilkan_data_siakad_apa_adanya_dan_program_dibuka(pool: PgPool) {
    let d = dunia(pool).await;
    let r = panggil(&d.pool, "GET", "/api/pendaftaran/saya", &d.ani, None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["mahasiswa"]["nim"], "A1");
    assert_eq!(j["mahasiswa"]["prodi"], "Prodi X");
    assert_eq!(j["mahasiswa"]["ipk"], 3.5);
    assert_eq!(j["mahasiswa"]["sks_lulus"], 90);
    assert_eq!(j["mahasiswa"]["status_aktif"], true);
    assert!(j["berkas_id"].is_null());
    let p = &j["program_tersedia"][0];
    assert_eq!(p["id"], d.program.to_string());
    assert_eq!(p["dokumen_wajib"], json!(["cv"]));
    assert_eq!(p["syarat_eligibilitas"]["ipk_minimum"], 3.0);

    // Program yang belum dibuka tidak ditawarkan.
    sqlx::query("UPDATE program SET status = 'pendaftaran_ditutup'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = panggil(&d.pool, "GET", "/api/pendaftaran/saya", &d.ani, None).await;
    assert_eq!(r.json()["program_tersedia"].as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn saya_hanya_untuk_mahasiswa_yang_tertaut_ke_siakad(pool: PgPool) {
    let d = dunia(pool).await;
    let r = panggil(&d.pool, "GET", "/api/pendaftaran/saya", &d.staf, None).await;
    assert_eq!(r.status, 403);
    let r = panggil(
        &d.pool,
        "GET",
        "/api/pendaftaran/saya",
        &d.tanpa_siakad,
        None,
    )
    .await;
    assert_eq!(r.status, 403);
    assert!(r.json()["pesan"].as_str().unwrap().contains("BAA"));
    let r = panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        &d.tanpa_siakad,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 403);
}

#[sqlx::test]
async fn daftar_membuat_berkas_draf_tercatat_dan_hanya_satu_per_periode(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    assert_eq!(status_db(&d, id).await, "draf");
    let (riwayat, audit): (i64, i64) = (
        sqlx::query_scalar(
            "SELECT count(*) FROM riwayat_status WHERE entitas_id = $1 AND aksi = 'daftar'",
        )
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap(),
        sqlx::query_scalar(
            "SELECT count(*) FROM jejak_audit WHERE entitas_id = $1 AND aksi = 'daftar'",
        )
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap(),
    );
    assert_eq!((riwayat, audit), (1, 1));

    // Pendaftaran kedua pada periode yang sama ditolak 409, tidak membuat berkas baru.
    let r = panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        &d.ani,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 409);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM berkas_immersion")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);

    // Setelah punya berkas, /saya menunjukkannya.
    let r = panggil(&d.pool, "GET", "/api/pendaftaran/saya", &d.ani, None).await;
    assert_eq!(r.json()["berkas_id"], id.to_string());
}

#[sqlx::test]
async fn daftar_menolak_program_tidak_dibuka_tidak_ada_peran_salah_dan_field_status(pool: PgPool) {
    let d = dunia(pool).await;

    assert_eq!(
        kirim_daftar(&d, &d.staf, json!({ "program_id": d.program }))
            .await
            .status,
        403
    );
    assert_eq!(
        kirim_daftar(&d, &d.ani, json!({ "program_id": Uuid::new_v4() }))
            .await
            .status,
        404
    );
    // Status, IPK, atau field lain dari klien ditolak; tidak ada berkas yang terbentuk.
    for buruk in [
        json!({ "program_id": d.program, "status": "eligible" }),
        json!({ "program_id": d.program, "ipk": 4.0 }),
        json!({ "program_id": d.program, "mahasiswa_id": Uuid::new_v4() }),
    ] {
        let r = kirim_daftar(&d, &d.ani, buruk).await;
        assert!(r.status == 400 || r.status == 422, "{}", r.status);
    }
    sqlx::query("UPDATE program SET status = 'pendaftaran_ditutup'")
        .execute(&d.pool)
        .await
        .unwrap();
    let r = kirim_daftar(&d, &d.ani, json!({ "program_id": d.program })).await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("Pilih program lain"));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM berkas_immersion")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test]
async fn isian_tersimpan_tanpa_bisa_mengisi_ipk_dan_hanya_pemilik_saat_draf(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    let url = format!("/api/berkas/{id}/isian");

    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "minat": "  Data  ", "motivasi": "Ingin belajar di industri." })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let isian = &r.json()["pendaftaran"]["isian"];
    assert_eq!(isian["minat"], "Data");
    assert_eq!(isian["motivasi"], "Ingin belajar di industri.");
    assert_eq!(r.json()["pendaftaran"]["boleh_ubah"], true);

    // Isian di-replace utuh (autosave mengirim seluruh formulir).
    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "minat": "Web" })),
    )
    .await;
    assert!(r.json()["pendaftaran"]["isian"]["motivasi"].is_null());

    // IPK/SKS/semester tidak bisa dikirim: ditolak, data SIAKAD tidak berubah.
    for buruk in [
        json!({ "ipk": 4.0 }),
        json!({ "sks_lulus": 144 }),
        json!({ "semester": 8 }),
        json!({ "status": "eligible" }),
    ] {
        let r = panggil(&d.pool, "PUT", &url, &d.ani, Some(buruk)).await;
        assert!(r.status == 400 || r.status == 422, "{}", r.status);
    }
    let ipk: String = sqlx::query_scalar("SELECT ipk::text FROM mahasiswa_siakad WHERE nim = 'A1'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(ipk, "3.50");

    // Terlalu panjang: 422 dengan petunjuk.
    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "motivasi": "x".repeat(3001) })),
    )
    .await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("Ringkas"));

    // Bukan pemilik (peninjau atau mahasiswa lain): 403, tidak ada "input atas nama".
    for sesi in [&d.staf, &d.kaprodi_x, &d.budi] {
        let r = panggil(
            &d.pool,
            "PUT",
            &url,
            sesi,
            Some(json!({ "minat": "diubah" })),
        )
        .await;
        assert_eq!(r.status, 403);
    }
    let r = panggil(&d.pool, "PUT", &url, &d.ani, None).await;
    assert!(r.status.as_u16() >= 400);

    // Isi formulir tidak masuk audit (data pribadi).
    let isi_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'simpan_isian' AND nilai_baru::text LIKE '%Data%'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(isi_audit, 0);

    // Setelah diajukan: 409.
    tambah_dokumen(&d, id, "cv").await;
    assert_eq!(aksi(&d, &d.ani, id, "ajukan", None).await.status, 200);
    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "minat": "terlambat" })),
    )
    .await;
    assert_eq!(r.status, 409);
}

#[sqlx::test]
async fn ganti_program_hanya_ke_program_dibuka_pada_periode_yang_sama(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    let url = format!("/api/berkas/{id}/isian");

    // Program di periode lain ditolak.
    let periode2: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P2', current_date + 400, current_date + 800) RETURNING id",
    ).fetch_one(&d.pool).await.unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let aturan2: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(skema)
    .bind(periode2)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let program2: Uuid = sqlx::query_scalar(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 5, 'dibuka') RETURNING id",
    ).bind(periode2).bind(skema).bind(aturan2).fetch_one(&d.pool).await.unwrap();
    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "program_id": program2 })),
    )
    .await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("periode lain"));

    // Program yang sama (tidak berubah) diterima.
    let r = panggil(
        &d.pool,
        "PUT",
        &url,
        &d.ani,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 200);
}

#[sqlx::test]
async fn eligibilitas_draf_dihitung_langsung_dan_ajukan_diblok_bila_tidak_lolos(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.budi).await; // IPK 2,50 < 3,00

    let r = panggil(&d.pool, "GET", &format!("/api/berkas/{id}"), &d.budi, None).await;
    let p = &r.json()["pendaftaran"];
    assert_eq!(p["eligibilitas_langsung"], true);
    assert_eq!(p["akademik"]["ipk"], 2.5);
    let ipk = p["eligibilitas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kunci"] == "ipk_minimum")
        .unwrap();
    assert_eq!(ipk["lolos"], false);
    assert_eq!(ipk["nilai_dibaca"], "2,50");
    assert_eq!(ipk["nilai_syarat"], "3,00");
    assert_eq!(ipk["label"], "IPK minimum");
    assert!(ipk["keterangan"]
        .as_str()
        .unwrap()
        .contains("kurang dari minimum"));
    assert_eq!(p["dokumen_wajib"][0]["jenis"], "cv");
    assert_eq!(p["dokumen_wajib"][0]["status"], "belum");

    // Ajukan: 422 menyebut SEMUA kekurangan (IPK dan dokumen); status tetap draf.
    let r = aksi(&d, &d.budi, id, "ajukan", None).await;
    assert_eq!(r.status, 422);
    let teks = r.json().to_string();
    assert!(
        teks.contains("IPK 2,5") && teks.contains("dokumen"),
        "{teks}"
    );
    assert_eq!(status_db(&d, id).await, "draf");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM hasil_eligibilitas WHERE berkas_id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test]
async fn alur_tahap_3_sampai_eligible_lewat_satu_pintu_aksi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    tambah_dokumen(&d, id, "cv").await;

    // Urutan salah dan peran salah sebelum diajukan.
    assert_eq!(aksi(&d, &d.staf, id, "verifikasi", None).await.status, 409);
    assert_eq!(
        aksi(&d, &d.kaprodi_x, id, "setujui_eligibilitas", None)
            .await
            .status,
        409
    );

    // Ajukan oleh mahasiswa; hasil per syarat tersimpan.
    let r = aksi(&d, &d.ani, id, "ajukan", None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "diajukan");
    let (jumlah, lolos): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE lolos) FROM hasil_eligibilitas WHERE berkas_id = $1",
    ).bind(id).fetch_one(&d.pool).await.unwrap();
    assert_eq!((jumlah, lolos), (4, 4)); // status aktif + IPK + SKS + semester

    // Antrean Staf Biro berisi berkas ini; kaprodi belum.
    let inbox = |sesi: &Sesi| {
        let pool = d.pool.clone();
        let token = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        async move {
            panggil(&pool, "GET", "/api/inbox", &token, None)
                .await
                .json()
        }
    };
    let j = inbox(&d.staf).await;
    assert_eq!(j["tugas"][0]["berkas_id"], id.to_string());
    assert_eq!(j["tugas"][0]["status"], "diajukan");
    assert_eq!(inbox(&d.kaprodi_x).await["total"], 0);

    // Peran salah: mahasiswa dan kaprodi tidak boleh memverifikasi kelengkapan.
    assert_eq!(aksi(&d, &d.ani, id, "verifikasi", None).await.status, 403);
    assert_eq!(
        aksi(&d, &d.kaprodi_x, id, "verifikasi", None).await.status,
        403
    );
    // Peninjau melihat hasil eligibilitas tersimpan, bukan hitungan langsung.
    let r = panggil(&d.pool, "GET", &format!("/api/berkas/{id}"), &d.staf, None).await;
    let p = &r.json()["pendaftaran"];
    assert_eq!(p["eligibilitas_langsung"], false);
    assert!(p["eligibilitas_dicek_pada"].is_string());
    assert_eq!(p["boleh_ubah"], false);
    assert_eq!(p["eligibilitas"].as_array().unwrap().len(), 4);

    // Staf Biro memverifikasi; sekarang tugas kaprodi prodi X, bukan prodi Y.
    assert_eq!(
        aksi(&d, &d.staf, id, "verifikasi", None).await.json()["status"],
        "terverifikasi"
    );
    let j = inbox(&d.kaprodi_x).await;
    assert_eq!(j["tugas"][0]["status"], "terverifikasi");
    assert_eq!(inbox(&d.kaprodi_y).await["total"], 0);

    // Di luar cakupan dan peran salah ditolak 403; pemilik yang benar berhasil.
    assert_eq!(
        aksi(&d, &d.kaprodi_y, id, "setujui_eligibilitas", None)
            .await
            .status,
        403
    );
    assert_eq!(
        aksi(&d, &d.staf, id, "setujui_eligibilitas", None)
            .await
            .status,
        403
    );
    let r = aksi(&d, &d.kaprodi_x, id, "setujui_eligibilitas", None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "eligible");
    assert_eq!(status_db(&d, id).await, "eligible");
    let tercatat: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas_id = $1 AND aksi IN ('ajukan', 'verifikasi', 'setujui_eligibilitas')",
    ).bind(id).fetch_one(&d.pool).await.unwrap();
    assert_eq!(tercatat, 3);
}

#[sqlx::test]
async fn dikembalikan_untuk_revisi_menampilkan_alasan_dan_membuka_isian_lagi(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    tambah_dokumen(&d, id, "cv").await;
    assert_eq!(aksi(&d, &d.ani, id, "ajukan", None).await.status, 200);

    // Alasan wajib.
    assert_eq!(aksi(&d, &d.staf, id, "kembalikan", None).await.status, 422);
    assert_eq!(
        aksi(
            &d,
            &d.staf,
            id,
            "kembalikan",
            Some("CV belum memuat kontak.")
        )
        .await
        .status,
        200
    );

    let r = panggil(&d.pool, "GET", &format!("/api/berkas/{id}"), &d.ani, None).await;
    let p = &r.json()["pendaftaran"];
    assert_eq!(r.json()["status"], "draf");
    assert_eq!(p["alasan_pengembalian"], "CV belum memuat kontak.");
    assert_eq!(p["boleh_ubah"], true);
    assert_eq!(p["eligibilitas_langsung"], true);
    let r = panggil(
        &d.pool,
        "PUT",
        &format!("/api/berkas/{id}/isian"),
        &d.ani,
        Some(json!({ "minat": "Revisi" })),
    )
    .await;
    assert_eq!(r.status, 200);
}

#[sqlx::test]
async fn data_siakad_di_luar_cakupan_tidak_terlihat(pool: PgPool) {
    let d = dunia(pool).await;
    let id = daftar(&d, &d.ani).await;
    let url = format!("/api/berkas/{id}");
    // Mahasiswa lain dan kaprodi prodi lain tidak bisa membuka berkas Ani.
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.budi, None).await.status,
        403
    );
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.kaprodi_y, None)
            .await
            .status,
        403
    );
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.kaprodi_x, None)
            .await
            .status,
        200
    );
    let _ = d.prodi_x;
}
