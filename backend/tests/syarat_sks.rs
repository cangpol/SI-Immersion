//! Tes Prompt 8a: syarat dasar 80 SKS lulus, snapshot saat ajukan, urutan approval setelah dikembalikan, tenggat di
//! Inbox, dan job kedaluwarsa revisi. Cek SKS pada paket Gate diuji di tests/gate.rs, dan batas Aturan Skema di
//! tests/program.rs. Butuh PostgreSQL.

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
    let ulang = dikembalikan(&d, "U1", Some(batas)).await;
    berhasil(&d, &ulang.sesi, ulang.berkas, "ajukan", None).await;
    assert_eq!(kedaluwarsakan_revisi(&d.pool).await.unwrap(), 0);
    assert_eq!(status_db(&d, ulang.berkas).await, "diajukan");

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

    sqlx::query("UPDATE program SET status = 'pendaftaran_ditutup' WHERE id = $1")
        .bind(d.program)
        .execute(&d.pool)
        .await
        .unwrap();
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
