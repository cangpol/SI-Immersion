//! Tes Prompt 8a dan R5: syarat dasar 80 SKS lulus, snapshot saat ajukan, urutan approval setelah dikembalikan,
//! tenggat di Inbox, job kedaluwarsa revisi, jendela pengajuan, dan Tolak oleh Staf Biro. Cek SKS pada paket Gate
//! diuji di tests/gate.rs, dan batas Aturan Skema di tests/program.rs. Butuh PostgreSQL.

mod common;

use chrono::{Duration, NaiveDate};
use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use immersion_backend::{
    jobs::pendaftaran::kedaluwarsakan_revisi, modules::presensi::jadwal::tambah_hari_kerja,
    workflow::tenggat::tenggat_revisi,
};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

const PESAN_79: &str =
    "SKS lulus Anda 79 dari minimal 80. Anda bisa mendaftar setelah nilai semester ini masuk SIAKAD.";

struct Dunia {
    pool: PgPool,
    prodi: Uuid,
    aturan: Uuid,
    program: Uuid,
    staf: Sesi,
    kaprodi: Sesi,
}

struct Mhs {
    sesi: Sesi,
    berkas: Uuid,
    nim: String,
}

/// Aturan Skema sengaja TANPA kunci SKS dan tanpa dokumen wajib, supaya yang diuji syarat dasar universitas.
async fn dunia(pool: PgPool, syarat: Value) -> Dunia {
    let prodi: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'Fak 1') RETURNING id",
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
        "INSERT INTO aturan_skema (skema_id, periode_id, syarat_eligibilitas) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(skema)
    .bind(periode)
    .bind(syarat)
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
    let (_, staf) = pengguna_dengan_sesi(
        &pool,
        "staf@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None)],
    )
    .await;
    let (_, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kaprodi@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi), None)],
    )
    .await;
    Dunia {
        pool,
        prodi,
        aturan,
        program,
        staf,
        kaprodi,
    }
}

/// Mahasiswa dengan `sks` SKS lulus yang sudah memulai pendaftaran lewat API (berkas draf).
async fn mahasiswa(d: &Dunia, nim: &str, sks: i16) -> Mhs {
    let (pengguna, sesi) = pengguna_dengan_sesi(
        &d.pool,
        &format!("{nim}@mhs.test"),
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, 'Mahasiswa ' || $1, $2, 5, 3.50, $3, true, $4)",
    )
    .bind(nim)
    .bind(d.prodi)
    .bind(sks)
    .bind(pengguna)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        &sesi,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    // Memulai dan menyimpan draf tetap boleh walau SKS kurang.
    assert_eq!(r.status, 201, "{}", r.json());
    Mhs {
        sesi,
        berkas: r.json()["id"].as_str().unwrap().parse().unwrap(),
        nim: nim.into(),
    }
}

async fn aksi(d: &Dunia, sesi: &Sesi, berkas: Uuid, aksi: &str, alasan: Option<&str>) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{berkas}/aksi"),
        sesi,
        Some(json!({ "aksi": aksi, "alasan": alasan })),
    )
    .await
}

async fn berhasil(d: &Dunia, sesi: &Sesi, berkas: Uuid, nama: &str, alasan: Option<&str>) {
    let r = aksi(d, sesi, berkas, nama, alasan).await;
    assert_eq!(r.status, 200, "{nama}: {}", r.json());
}

async fn ubah_sks(d: &Dunia, nim: &str, sks: i16) {
    sqlx::query("UPDATE mahasiswa_siakad SET sks_lulus = $2 WHERE nim = $1")
        .bind(nim)
        .bind(sks)
        .execute(&d.pool)
        .await
        .unwrap();
}

async fn ubah_program(d: &Dunia, status: &str) {
    sqlx::query("UPDATE program SET status = $2::status_program WHERE id = $1")
        .bind(d.program)
        .bind(status)
        .execute(&d.pool)
        .await
        .unwrap();
}

async fn status_db(d: &Dunia, berkas: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn snapshot(d: &Dunia, berkas: Uuid) -> (Option<i16>, Option<String>) {
    sqlx::query_as(
        "SELECT sks_lulus_saat_ajukan, ipk_saat_ajukan::text FROM berkas_immersion WHERE id = $1",
    )
    .bind(berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

async fn detail(d: &Dunia, sesi: &Sesi, berkas: Uuid) -> Value {
    let r = panggil(&d.pool, "GET", &format!("/api/berkas/{berkas}"), sesi, None).await;
    assert_eq!(r.status, 200, "{}", r.json());
    r.json()["pendaftaran"].clone()
}

fn baris_sks(p: &Value) -> Value {
    let semua: Vec<&Value> = p["eligibilitas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kunci"] == "sks_lulus_minimum")
        .collect();
    assert_eq!(semua.len(), 1, "tepat satu baris SKS: {p}");
    semua[0].clone()
}

#[sqlx::test]
async fn sks_79_ditolak_409_dan_80_lolos_walau_aturan_skema_tidak_menyebut_sks(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let kurang = mahasiswa(&d, "N79", 79).await;

    // Panel syarat: pemilik mendapat pesan posisinya; peninjau kalimat netral.
    let s = baris_sks(&detail(&d, &kurang.sesi, kurang.berkas).await);
    assert_eq!(s["lolos"], false);
    assert_eq!(s["nilai_dibaca"], "79");
    assert_eq!(s["nilai_syarat"], "80");
    assert_eq!(s["keterangan"], PESAN_79);
    let s = baris_sks(&detail(&d, &d.staf, kurang.berkas).await);
    assert_eq!(s["keterangan"], "SKS lulus 79 kurang dari minimum 80");
    // Daftar program menampilkan batas yang berlaku.
    let r = panggil(&d.pool, "GET", "/api/pendaftaran/saya", &kurang.sesi, None).await;
    assert_eq!(
        r.json()["program_tersedia"][0]["syarat_eligibilitas"]["sks_lulus_minimum"],
        80
    );

    // Dipaksa lewat API tetap ditolak, dan tidak ada yang berubah.
    let r = aksi(&d, &kurang.sesi, kurang.berkas, "ajukan", None).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert_eq!(r.json()["kode"], "SKS_BELUM_CUKUP");
    assert_eq!(r.json()["pesan"], PESAN_79);
    assert_eq!(status_db(&d, kurang.berkas).await, "draf");
    assert_eq!(snapshot(&d, kurang.berkas).await, (None, None));
    let jejak: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM riwayat_status WHERE entitas_id = $1 AND aksi = 'ajukan')
              + (SELECT count(*) FROM hasil_eligibilitas WHERE berkas_id = $1)",
    )
    .bind(kurang.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(jejak, 0);

    let tepat = mahasiswa(&d, "N80", 80).await;
    berhasil(&d, &tepat.sesi, tepat.berkas, "ajukan", None).await;
    assert_eq!(status_db(&d, tepat.berkas).await, "diajukan");
    assert_eq!(
        snapshot(&d, tepat.berkas).await,
        (Some(80), Some("3.50".into()))
    );
}

#[sqlx::test]
async fn aturan_skema_hanya_bisa_memperketat_dan_batas_periode_yang_dipakai(pool: PgPool) {
    let d = dunia(pool, json!({ "sks_lulus_minimum": 100 })).await;
    // Di antara batas universitas dan batas skema: tetap 422 prasyarat, bukan SKS_BELUM_CUKUP.
    let m = mahasiswa(&d, "A90", 90).await;
    let r = aksi(&d, &m.sesi, m.berkas, "ajukan", None).await;
    assert_eq!(r.status, 422, "{}", r.json());
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("SKS lulus 90 kurang dari minimum 100"));
    assert_eq!(
        baris_sks(&detail(&d, &m.sesi, m.berkas).await)["nilai_syarat"],
        "100"
    );
    let rendah = mahasiswa(&d, "A74", 74).await;
    let r = aksi(&d, &rendah.sesi, rendah.berkas, "ajukan", None).await;
    assert_eq!(r.json()["kode"], "SKS_BELUM_CUKUP");
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .starts_with("SKS lulus Anda 74 dari minimal 80."));

    // Angka rendah yang terlanjur ada di basis data tidak menurunkan batas.
    sqlx::query(
        "UPDATE aturan_skema SET syarat_eligibilitas = '{\"sks_lulus_minimum\": 60}' WHERE id = $1",
    )
    .bind(d.aturan)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = aksi(&d, &rendah.sesi, rendah.berkas, "ajukan", None).await;
    assert_eq!(r.status, 409, "{}", r.json());
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;

    // Batas dibaca dari periode, bukan angka tertulis di kode; nol atau negatif ditolak basis data.
    sqlx::query("UPDATE periode SET min_sks_lulus = 90")
        .execute(&d.pool)
        .await
        .unwrap();
    let n85 = mahasiswa(&d, "A85", 85).await;
    let r = aksi(&d, &n85.sesi, n85.berkas, "ajukan", None).await;
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("85 dari minimal 90"));
    assert!(sqlx::query("UPDATE periode SET min_sks_lulus = 0")
        .execute(&d.pool)
        .await
        .is_err());
}

#[sqlx::test]
async fn kaprodi_memeriksa_ulang_sks_saat_menyetujui(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "N1", 80).await;
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;
    berhasil(&d, &d.staf, m.berkas, "verifikasi", None).await;
    ubah_sks(&d, &m.nim, 79).await;

    // Peran diperiksa lebih dulu daripada SKS.
    for sesi in [&d.staf, &m.sesi] {
        let r = aksi(&d, sesi, m.berkas, "setujui_eligibilitas", None).await;
        assert_eq!(r.status, 403, "{}", r.json());
    }
    let r = aksi(&d, &d.kaprodi, m.berkas, "setujui_eligibilitas", None).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert_eq!(r.json()["kode"], "SKS_BELUM_CUKUP");
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(
        pesan.contains("Mahasiswa N1 baru 79 dari minimal 80") && !pesan.contains("Anda"),
        "{pesan}"
    );
    assert_eq!(status_db(&d, m.berkas).await, "terverifikasi");

    ubah_sks(&d, &m.nim, 80).await;
    berhasil(&d, &d.kaprodi, m.berkas, "setujui_eligibilitas", None).await;
    // Snapshot tetap angka saat diajukan.
    assert_eq!(snapshot(&d, m.berkas).await.0, Some(80));
}

#[sqlx::test]
async fn ajukan_ulang_setelah_dikembalikan_kaprodi_melewati_staf_biro_lagi(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "N1", 82).await;
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;
    berhasil(&d, &d.staf, m.berkas, "verifikasi", None).await;
    berhasil(
        &d,
        &d.kaprodi,
        m.berkas,
        "kembalikan",
        Some("Perbaiki motivasi."),
    )
    .await;

    // Cek otomatis diulang: SKS yang turun sesudah dikembalikan menahan pengajuan ulang.
    ubah_sks(&d, &m.nim, 79).await;
    let r = aksi(&d, &m.sesi, m.berkas, "ajukan", None).await;
    assert_eq!(r.json()["kode"], "SKS_BELUM_CUKUP", "{}", r.json());

    ubah_sks(&d, &m.nim, 95).await;
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;
    assert_eq!(status_db(&d, m.berkas).await, "diajukan");
    assert_eq!(snapshot(&d, m.berkas).await.0, Some(95));
    // Walau Kaprodi yang mengembalikan, ia tidak bisa menyetujui sebelum Staf Biro memverifikasi lagi.
    let r = aksi(&d, &d.kaprodi, m.berkas, "setujui_eligibilitas", None).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert_eq!(r.json()["kode"], "urutan_tidak_sah");
    berhasil(&d, &d.staf, m.berkas, "verifikasi", None).await;
    berhasil(&d, &d.kaprodi, m.berkas, "setujui_eligibilitas", None).await;
}

#[sqlx::test]
async fn tidak_ada_isian_untuk_mengubah_atau_mengabaikan_syarat_sks(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "N1", 50).await;
    let r = panggil(
        &d.pool,
        "POST",
        &format!("/api/berkas/{}/aksi", m.berkas),
        &m.sesi,
        Some(json!({ "aksi": "ajukan", "abaikan_sks": true })),
    )
    .await;
    assert_eq!(r.status, 422, "{}", r.json());
    let periode: Uuid = sqlx::query_scalar("SELECT id FROM periode")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let (_, wr) = pengguna_dengan_sesi(
        &d.pool,
        "wr@uji.test",
        "kampus",
        &[("wr_akademik", None, None)],
    )
    .await;
    let (_, kepala) = pengguna_dengan_sesi(
        &d.pool,
        "kepala@uji.test",
        "kampus",
        &[("kepala_biro_immersion", None, None)],
    )
    .await;
    for sesi in [&wr, &kepala, &d.staf] {
        let r = panggil(
            &d.pool,
            "PUT",
            &format!("/api/periode/{periode}"),
            sesi,
            Some(json!({ "nama": "P", "tanggal_buka": "2026-01-01", "tanggal_tutup": "2027-01-01", "min_sks_lulus": 10 })),
        )
        .await;
        assert!(r.status == 403 || r.status == 422, "{}", r.json());
    }
    let batas: i32 = sqlx::query_scalar("SELECT min_sks_lulus FROM periode")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(batas, 80);
}

// ============================================================ tenggat

async fn hari_ini(d: &Dunia) -> NaiveDate {
    let t: String = sqlx::query_scalar(
        "SELECT to_char((now() AT TIME ZONE 'Asia/Jakarta')::date, 'YYYY-MM-DD')",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    t.parse().unwrap()
}

#[sqlx::test]
async fn inbox_menampilkan_tenggat_pemeriksa_dan_penanda_lewat(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "N1", 90).await;
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;
    let hari = hari_ini(&d).await;
    let tugas = |sesi: &Sesi| {
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        let pool = d.pool.clone();
        async move {
            panggil(&pool, "GET", "/api/inbox", &sesi, None)
                .await
                .json()["tugas"][0]
                .clone()
        }
    };

    let t = tugas(&d.staf).await;
    assert_eq!(t["tenggat"], tambah_hari_kerja(hari, 3).to_string());
    assert_eq!(t["lewat_tenggat"], false);
    sqlx::query(
        "UPDATE berkas_immersion SET status_sejak = now() - interval '20 days' WHERE id = $1",
    )
    .bind(m.berkas)
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(tugas(&d.staf).await["lewat_tenggat"], true);

    berhasil(&d, &d.staf, m.berkas, "verifikasi", None).await;
    let t = tugas(&d.kaprodi).await;
    assert_eq!(t["tenggat"], tambah_hari_kerja(hari, 2).to_string());
    assert_eq!(t["lewat_tenggat"], false);

    // Tugas milik mahasiswa (draf) tidak punya tenggat pemeriksa.
    let draf = mahasiswa(&d, "N2", 90).await;
    assert_eq!(tugas(&draf.sesi).await["tenggat"], Value::Null);
}

/// Berkas yang dikembalikan Staf Biro. Bila `tanggal` diisi, pengembaliannya dicatat pada tanggal itu. Riwayat hanya
/// bisa ditambah, jadi baris bertanggal lama disisipkan sebagai catatan terbaru.
async fn dikembalikan(d: &Dunia, nim: &str, tanggal: Option<NaiveDate>) -> Mhs {
    let m = mahasiswa(d, nim, 90).await;
    berhasil(d, &m.sesi, m.berkas, "ajukan", None).await;
    berhasil(
        d,
        &d.staf,
        m.berkas,
        "kembalikan",
        Some("CV belum lengkap."),
    )
    .await;
    if let Some(t) = tanggal {
        sqlx::query(
            "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, alasan, waktu)
             VALUES ('berkas_immersion', $1, 'diajukan', 'draf', 'kembalikan', 'CV belum lengkap.',
                     ($2::date + time '10:00') AT TIME ZONE 'Asia/Jakarta')",
        )
        .bind(m.berkas)
        .bind(t)
        .execute(&d.pool)
        .await
        .unwrap();
    }
    m
}

/// Tanggal pengembalian terbaru yang tenggat revisinya sudah lewat menurut `hari`.
fn terakhir_yang_lewat(hari: NaiveDate) -> NaiveDate {
    (1..30)
        .map(|n| hari - Duration::days(n))
        .find(|t| tenggat_revisi(*t) < hari)
        .unwrap()
}

#[sqlx::test]
async fn job_mengedaluwarsakan_revisi_yang_lewat_tenggat_menurut_waktu_server(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let hari = hari_ini(&d).await;
    let batas = terakhir_yang_lewat(hari);

    let lewat = dikembalikan(&d, "L1", Some(batas)).await;
    // Satu hari sesudahnya, tenggatnya masih hari ini atau nanti.
    let belum = dikembalikan(&d, "L2", Some(batas + Duration::days(1))).await;
    let baru = dikembalikan(&d, "L3", None).await;
    // Layar menampilkan tenggat yang sama dengan yang dipakai job.
    assert_eq!(
        detail(&d, &baru.sesi, baru.berkas).await["tenggat_revisi"],
        tenggat_revisi(hari).to_string()
    );
    // Draf yang belum pernah dikembalikan tidak punya tenggat revisi.
    let segar = mahasiswa(&d, "L4", 90).await;
    assert_eq!(
        detail(&d, &segar.sesi, segar.berkas).await["tenggat_revisi"],
        Value::Null
    );

    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 1);
    assert_eq!(status_db(&d, lewat.berkas).await, "kedaluwarsa");
    for m in [&belum, &baru, &segar] {
        assert_eq!(status_db(&d, m.berkas).await, "draf", "{}", m.nim);
    }
    let (pelaku, alasan): (Option<Uuid>, String) = sqlx::query_as(
        "SELECT pelaku_id, alasan FROM riwayat_status WHERE entitas_id = $1 AND aksi = 'kedaluwarsa'",
    )
    .bind(lewat.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(pelaku, None);
    assert!(alasan.contains("5 hari kerja"), "{alasan}");
    let (audit, pesan): (i64, String) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM jejak_audit WHERE entitas_id = $1 AND aksi = 'kedaluwarsa' AND pelaku_id IS NULL),
                (SELECT pesan FROM antrean_notifikasi WHERE berkas_id = $1 AND jenis = 'kedaluwarsa')",
    )
    .bind(lewat.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
    assert!(pesan.starts_with("Berkas Anda kedaluwarsa."), "{pesan}");
    // Idempoten.
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);
}

#[sqlx::test]
async fn job_tidak_menyentuh_berkas_yang_sudah_diajukan_ulang(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let batas = terakhir_yang_lewat(hari_ini(&d).await);
    // Diajukan ulang tepat waktu, lalu pendaftaran ditutup (pemicu kedaluwarsa kedua).
    let ulang = dikembalikan(&d, "U1", None).await;
    berhasil(&d, &ulang.sesi, ulang.berkas, "ajukan", None).await;
    ubah_program(&d, "pendaftaran_ditutup").await;
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);
    assert_eq!(status_db(&d, ulang.berkas).await, "diajukan");
    ubah_program(&d, "dibuka").await;

    // Pengajuan ulang yang sedang berlangsung (baris terkunci, belum di-commit) juga tidak tersentuh, walau mesin
    // status mengizinkan sistem mengedaluwarsakan berkas Diajukan.
    let balapan = dikembalikan(&d, "U2", Some(batas)).await;
    let mut tx = d.pool.begin().await.unwrap();
    sqlx::query("UPDATE berkas_immersion SET status = 'diajukan' WHERE id = $1")
        .bind(balapan.berkas)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi)
         VALUES ('berkas_immersion', $1, 'draf', 'diajukan', 'ajukan')",
    )
    .bind(balapan.berkas)
    .execute(&mut *tx)
    .await
    .unwrap();
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);
    tx.commit().await.unwrap();
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);
    assert_eq!(status_db(&d, balapan.berkas).await, "diajukan");
}

#[sqlx::test]
async fn job_mengedaluwarsakan_revisi_saat_pendaftaran_program_ditutup(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let revisi = dikembalikan(&d, "T1", None).await;
    let belum_pernah_diajukan = mahasiswa(&d, "T2", 90).await;
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);

    ubah_program(&d, "pendaftaran_ditutup").await;
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 1);
    assert_eq!(status_db(&d, revisi.berkas).await, "kedaluwarsa");
    assert_eq!(status_db(&d, belum_pernah_diajukan.berkas).await, "draf");
    let alasan: String = sqlx::query_scalar(
        "SELECT alasan FROM riwayat_status WHERE entitas_id = $1 AND aksi = 'kedaluwarsa'",
    )
    .bind(revisi.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert!(alasan.contains("ditutup"), "{alasan}");
}

// ---------------------------------------------------------------- jendela pengajuan

/// Pengajuan di luar jendela: 422 dengan sebabnya, dan tidak ada yang berubah.
async fn ajukan_ditolak_waktu(d: &Dunia, m: &Mhs, potongan: &str) {
    let hitung = "SELECT (SELECT count(*) FROM riwayat_status WHERE entitas_id = $1)
                       + (SELECT count(*) FROM jejak_audit WHERE entitas_id = $1)";
    let sebelum: i64 = sqlx::query_scalar(hitung)
        .bind(m.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let r = aksi(d, &m.sesi, m.berkas, "ajukan", None).await;
    assert_eq!(r.status, 422, "{}: {}", m.nim, r.json());
    assert_eq!(r.json()["kode"], "data_tidak_valid");
    assert!(
        r.json()["pesan"].as_str().unwrap().contains(potongan),
        "{}",
        r.json()
    );
    assert_eq!(status_db(d, m.berkas).await, "draf");
    let sesudah: i64 = sqlx::query_scalar(hitung)
        .bind(m.berkas)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(sesudah, sebelum);
}

#[sqlx::test]
async fn ajukan_ditolak_saat_pendaftaran_tidak_dibuka(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let baru = mahasiswa(&d, "J1", 90).await;
    let revisi = dikembalikan(&d, "J2", None).await;
    // SKS kurang pun mendapat sebab yang menentukan: pendaftarannya, bukan SKS.
    let kurang = mahasiswa(&d, "J3", 74).await;

    ubah_program(&d, "pendaftaran_ditutup").await;
    for m in [&baru, &revisi, &kurang] {
        ajukan_ditolak_waktu(&d, m, "tidak dibuka").await;
    }
    assert_eq!(snapshot(&d, baru.berkas).await, (None, None));

    ubah_program(&d, "dibuka").await;
    berhasil(&d, &baru.sesi, baru.berkas, "ajukan", None).await;
}

#[sqlx::test]
async fn ajukan_ulang_lewat_tenggat_ditolak_walau_job_belum_berjalan(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let batas = terakhir_yang_lewat(hari_ini(&d).await);
    let lewat = dikembalikan(&d, "K1", Some(batas)).await;
    let belum = dikembalikan(&d, "K2", Some(batas + Duration::days(1))).await;

    ajukan_ditolak_waktu(&d, &lewat, "Tenggat revisi sudah lewat").await;
    berhasil(&d, &belum.sesi, belum.berkas, "ajukan", None).await;

    // Job tetap yang memindahkannya ke Kedaluwarsa.
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 1);
    assert_eq!(status_db(&d, lewat.berkas).await, "kedaluwarsa");
}

// ---------------------------------------------------------------- Tolak

async fn aksi_tersedia(d: &Dunia, sesi: &Sesi, berkas: Uuid) -> Vec<(String, bool)> {
    let r = panggil(&d.pool, "GET", &format!("/api/berkas/{berkas}"), sesi, None).await;
    r.json()["aksi_tersedia"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["aksi"].as_str().unwrap().to_string(),
                a["wajib_alasan"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test]
async fn tolak_staf_biro_wajib_alasan_lalu_berkas_berakhir(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "R1", 90).await;

    // Belum diajukan: tidak ada aksi tolak (409).
    let r = aksi(&d, &d.staf, m.berkas, "tolak", Some("x")).await;
    assert_eq!(r.status, 409, "{}", r.json());

    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;
    assert!(aksi_tersedia(&d, &d.staf, m.berkas)
        .await
        .contains(&("tolak".into(), true)));

    for alasan in [None, Some(""), Some("  \n ")] {
        let r = aksi(&d, &d.staf, m.berkas, "tolak", alasan).await;
        assert_eq!(r.status, 422, "{alasan:?}: {}", r.json());
    }
    // Kaprodi dan pemilik berkas bukan pemilik aksi pada tahap ini.
    for sesi in [&d.kaprodi, &m.sesi] {
        let r = aksi(&d, sesi, m.berkas, "tolak", Some("alasan")).await;
        assert_eq!(r.status, 403, "{}", r.json());
    }
    assert_eq!(status_db(&d, m.berkas).await, "diajukan");

    let alasan = "Transkrip yang diunggah terbukti palsu.";
    berhasil(&d, &d.staf, m.berkas, "tolak", Some(alasan)).await;
    assert_eq!(status_db(&d, m.berkas).await, "tidak_lolos");

    let (peran, tersimpan): (String, String) = sqlx::query_as(
        "SELECT peran::text, alasan FROM riwayat_status WHERE entitas_id = $1 AND aksi = 'tolak'",
    )
    .bind(m.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(peran, "staf_biro_immersion");
    assert_eq!(tersimpan, alasan);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE entitas_id = $1 AND aksi = 'tolak'",
    )
    .bind(m.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
    let pesan: String = sqlx::query_scalar(
        "SELECT pesan FROM antrean_notifikasi
         WHERE berkas_id = $1 AND jenis = 'status_berubah' AND penerima_pengguna_id IS NOT NULL
         ORDER BY id DESC LIMIT 1",
    )
    .bind(m.berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        pesan,
        "Berkas Anda ditolak dan berstatus Tidak Lolos untuk periode ini. Alasan: Transkrip yang diunggah terbukti \
         palsu. Anda bisa mendaftar lagi pada periode berikutnya."
    );

    // Alasan terlihat di berkas, dan berkas sudah berakhir bagi semua peran.
    for sesi in [&m.sesi, &d.staf] {
        assert_eq!(detail(&d, sesi, m.berkas).await["alasan_penolakan"], alasan);
        assert!(aksi_tersedia(&d, sesi, m.berkas).await.is_empty());
    }
    let r = aksi(&d, &m.sesi, m.berkas, "ajukan", None).await;
    assert_eq!(r.status, 409, "{}", r.json());
    let r = aksi(&d, &d.staf, m.berkas, "tolak", Some("lagi")).await;
    assert_eq!(r.status, 409, "{}", r.json());
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);

    // Satu berkas per periode: tidak bisa mendaftar lagi pada periode yang sama.
    let r = panggil(
        &d.pool,
        "POST",
        "/api/pendaftaran",
        &m.sesi,
        Some(json!({ "program_id": d.program })),
    )
    .await;
    assert_eq!(r.status, 409, "{}", r.json());
}

#[sqlx::test]
async fn tolak_tidak_untuk_pengaju_dan_tiap_tahap_punya_satu_pemilik(pool: PgPool) {
    let d = dunia(pool, json!({})).await;
    let m = mahasiswa(&d, "R2", 90).await;
    berhasil(&d, &m.sesi, m.berkas, "ajukan", None).await;

    // Pengaju yang juga Staf Biro tidak boleh menolak berkasnya sendiri.
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran)
         SELECT pengguna_id, 'staf_biro_immersion' FROM mahasiswa_siakad WHERE nim = $1",
    )
    .bind(&m.nim)
    .execute(&d.pool)
    .await
    .unwrap();
    let r = aksi(&d, &m.sesi, m.berkas, "tolak", Some("alasan")).await;
    assert_eq!(r.status, 403, "{}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("Anda sendiri"));

    // Sesudah diverifikasi, Tolak milik Kaprodi, bukan lagi Staf Biro.
    berhasil(&d, &d.staf, m.berkas, "verifikasi", None).await;
    let r = aksi(&d, &d.staf, m.berkas, "tolak", Some("alasan")).await;
    assert_eq!(r.status, 403, "{}", r.json());
    let sebab = "Prodi tidak membuka skema ini.";
    berhasil(&d, &d.kaprodi, m.berkas, "tolak", Some(sebab)).await;
    assert_eq!(
        detail(&d, &m.sesi, m.berkas).await["alasan_penolakan"],
        sebab
    );

    // Eligible: tidak ada lagi aksi tolak (409).
    let e = mahasiswa(&d, "R3", 90).await;
    berhasil(&d, &e.sesi, e.berkas, "ajukan", None).await;
    berhasil(&d, &d.staf, e.berkas, "verifikasi", None).await;
    berhasil(&d, &d.kaprodi, e.berkas, "setujui_eligibilitas", None).await;
    let r = aksi(&d, &d.staf, e.berkas, "tolak", Some("alasan")).await;
    assert_eq!(r.status, 409, "{}", r.json());

    // Pencoretan pada paket Gate bukan `tolak`: alasannya tidak ditampilkan sebagai alasan penolakan.
    sqlx::raw_sql(&format!(
        "UPDATE berkas_immersion SET status = 'tidak_lolos' WHERE id = '{id}';
         INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, alasan)
         VALUES ('berkas_immersion', '{id}', 'eligible', 'tidak_lolos', 'coret_gate', 'Catatan rapat pimpinan');",
        id = e.berkas
    ))
    .execute(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        detail(&d, &e.sesi, e.berkas).await["alasan_penolakan"],
        Value::Null
    );
}
