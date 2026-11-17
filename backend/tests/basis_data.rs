//! Tes skema basis data. Butuh PostgreSQL dengan role dari deploy/initdb/01-roles.sh.
//! Jalankan dengan DATABASE_URL = URL immersion_migrator (perlu CREATEDB; `sqlx::test` membuat DB sekali pakai):
//!   DATABASE_URL=$MIGRATOR_DATABASE_URL cargo test --test basis_data

use sqlx::{types::Uuid, Connection, PgPool};

fn kode(e: &sqlx::Error) -> String {
    e.as_database_error()
        .and_then(|d| d.code())
        .map(|c| c.to_string())
        .unwrap_or_else(|| format!("bukan galat database: {e}"))
}

fn constraint(e: &sqlx::Error) -> String {
    e.as_database_error()
        .and_then(|d| d.constraint())
        .unwrap_or_default()
        .to_string()
}

async fn id(pool: &PgPool, sql: &str) -> Uuid {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

async fn prodi(pool: &PgPool) -> Uuid {
    id(pool, "INSERT INTO prodi (kode, nama, fakultas) VALUES ('T1', 'Prodi Tes', 'Fakultas Tes') RETURNING id").await
}

async fn mahasiswa(pool: &PgPool, prodi: Uuid, nim: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif)
         VALUES ($1, 'Mahasiswa Tes', $2, 5, 3.50, 90, true) RETURNING id",
    )
    .bind(nim)
    .bind(prodi)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn periode(pool: &PgPool, nama: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup)
         VALUES ($1, current_date, current_date + 365) RETURNING id",
    )
    .bind(nama)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn aturan(pool: &PgPool, periode: Uuid) -> (Uuid, Uuid) {
    let skema = id(pool, "SELECT id FROM skema WHERE jenis = 'internship_coop'").await;
    let aturan = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(skema)
    .bind(periode)
    .fetch_one(pool)
    .await
    .unwrap();
    (skema, aturan)
}

async fn program(pool: &PgPool, periode: Uuid) -> Uuid {
    let (skema, aturan) = aturan(pool, periode).await;
    sqlx::query_scalar(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, 10) RETURNING id",
    )
    .bind(periode)
    .bind(skema)
    .bind(aturan)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn mitra(pool: &PgPool, nama: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ($1, 'industri', 'aktif') RETURNING id",
    )
    .bind(nama)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// `status` dan selisih hari dari hari ini (WIB) untuk mulai dan berakhir.
async fn pks(pool: &PgPool, mitra: Uuid, status: &str, mulai: i32, berakhir: i32) {
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, gen_random_uuid()::text,
                 (now() AT TIME ZONE 'Asia/Jakarta')::date + $3,
                 (now() AT TIME ZONE 'Asia/Jakarta')::date + $4, $2::status_pks)",
    )
    .bind(mitra)
    .bind(status)
    .bind(mulai)
    .bind(berakhir)
    .execute(pool)
    .await
    .unwrap();
}

async fn lowongan(pool: &PgPool, mitra: Uuid, program: Uuid) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'Lowongan Tes', 2) RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .fetch_one(pool)
    .await
}

async fn berkas(pool: &PgPool, mahasiswa: Uuid, periode: Uuid) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(mahasiswa)
    .bind(periode)
    .fetch_one(pool)
    .await
}

// ---------------------------------------------------------------- Berkas

#[sqlx::test]
async fn berkas_kedua_untuk_mahasiswa_dan_periode_sama_ditolak(pool: PgPool) {
    let m = mahasiswa(&pool, prodi(&pool).await, "N1").await;
    let p = periode(&pool, "P1").await;

    berkas(&pool, m, p)
        .await
        .expect("berkas pertama harus berhasil");
    let galat = berkas(&pool, m, p)
        .await
        .expect_err("berkas kedua harus ditolak");

    assert_eq!(kode(&galat), "23505", "unique_violation");
    assert_eq!(constraint(&galat), "berkas_satu_per_mahasiswa_periode");
}

#[sqlx::test]
async fn berkas_di_periode_berbeda_dan_mahasiswa_berbeda_diizinkan(pool: PgPool) {
    let pr = prodi(&pool).await;
    let (m1, m2) = (
        mahasiswa(&pool, pr, "N1").await,
        mahasiswa(&pool, pr, "N2").await,
    );
    let (p1, p2) = (periode(&pool, "P1").await, periode(&pool, "P2").await);

    berkas(&pool, m1, p1).await.unwrap();
    berkas(&pool, m1, p2).await.unwrap();
    berkas(&pool, m2, p1).await.unwrap();
}

#[sqlx::test]
async fn berkas_baru_harus_berstatus_draf(pool: PgPool) {
    let m = mahasiswa(&pool, prodi(&pool).await, "N1").await;
    let p = periode(&pool, "P1").await;
    let galat = sqlx::query(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, status) VALUES ($1, $2, 'berjalan')",
    )
    .bind(m)
    .bind(p)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(kode(&galat), "23514");
}

#[sqlx::test]
async fn status_berkas_hanya_bergerak_lewat_transisi_terdaftar(pool: PgPool) {
    let m = mahasiswa(&pool, prodi(&pool).await, "N1").await;
    let p = periode(&pool, "P1").await;
    let b = berkas(&pool, m, p).await.unwrap();

    // draf -> berjalan melompati tahap: ditolak
    let galat = sqlx::query("UPDATE berkas_immersion SET status = 'berjalan' WHERE id = $1")
        .bind(b)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(kode(&galat), "23514");

    // draf -> diajukan: terdaftar, versi naik, tahap terhitung otomatis
    sqlx::query("UPDATE berkas_immersion SET status = 'diajukan' WHERE id = $1")
        .bind(b)
        .execute(&pool)
        .await
        .unwrap();
    let (versi, tahap): (i32, i16) =
        sqlx::query_as("SELECT versi, tahap FROM berkas_immersion WHERE id = $1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((versi, tahap), (2, 3));
}

#[sqlx::test]
async fn berkas_dengan_program_dari_periode_lain_ditolak(pool: PgPool) {
    let m = mahasiswa(&pool, prodi(&pool).await, "N1").await;
    let (p1, p2) = (periode(&pool, "P1").await, periode(&pool, "P2").await);
    let program_p2 = program(&pool, p2).await;

    let galat = sqlx::query(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id) VALUES ($1, $2, $3)",
    )
    .bind(m)
    .bind(p1)
    .bind(program_p2)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(kode(&galat), "23503", "foreign_key_violation");
}

// ------------------------------------------------------------ Penempatan

#[sqlx::test]
async fn satu_penempatan_aktif_per_berkas(pool: PgPool) {
    let m = mahasiswa(&pool, prodi(&pool).await, "N1").await;
    let p = periode(&pool, "P1").await;
    let b = berkas(&pool, m, p).await.unwrap();
    let mt = mitra(&pool, "Mitra Tes").await;
    pks(&pool, mt, "berlaku", -30, 365).await;
    let pg = program(&pool, p).await;
    let l = lowongan(&pool, mt, pg).await.unwrap();

    let tambah = |pool: PgPool| async move {
        sqlx::query("INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date)")
            .bind(b)
            .bind(l)
            .execute(&pool)
            .await
    };

    tambah(pool.clone())
        .await
        .expect("penempatan aktif pertama");
    let galat = tambah(pool.clone())
        .await
        .expect_err("penempatan aktif kedua ditolak");
    assert_eq!(kode(&galat), "23505");
    assert_eq!(constraint(&galat), "penempatan_satu_aktif_per_berkas");

    // Setelah yang lama ditutup (pindah tempat), penempatan baru boleh.
    sqlx::query("UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = 'pindah' WHERE berkas_id = $1")
        .bind(b)
        .execute(&pool)
        .await
        .unwrap();
    tambah(pool.clone())
        .await
        .expect("penempatan baru setelah yang lama ditutup");
}

// -------------------------------------------------------------- Lowongan

#[sqlx::test]
async fn lowongan_ditolak_bila_pks_mitra_tidak_aktif(pool: PgPool) {
    let p = periode(&pool, "P1").await;
    let pg = program(&pool, p).await;

    let tanpa_pks = mitra(&pool, "Tanpa PKS").await;
    let draf = mitra(&pool, "PKS Draf").await;
    pks(&pool, draf, "draf", -30, 365).await;
    let kedaluwarsa_status = mitra(&pool, "PKS Kedaluwarsa").await;
    pks(&pool, kedaluwarsa_status, "kedaluwarsa", -400, -30).await;
    let lewat_tanggal = mitra(&pool, "PKS Lewat Tanggal").await;
    pks(&pool, lewat_tanggal, "berlaku", -400, -1).await;

    for m in [tanpa_pks, draf, kedaluwarsa_status, lewat_tanggal] {
        let galat = lowongan(&pool, m, pg)
            .await
            .expect_err("lowongan harus ditolak");
        assert_eq!(kode(&galat), "23514", "check_violation");
    }

    let aktif = mitra(&pool, "PKS Berlaku").await;
    pks(&pool, aktif, "berlaku", -30, 365).await;
    lowongan(&pool, aktif, pg)
        .await
        .expect("mitra dengan PKS berlaku boleh membuat lowongan");
}

#[sqlx::test]
async fn lowongan_tidak_bisa_dipublikasikan_setelah_pks_berakhir(pool: PgPool) {
    let p = periode(&pool, "P1").await;
    let pg = program(&pool, p).await;
    let mt = mitra(&pool, "Mitra Tes").await;
    pks(&pool, mt, "berlaku", -30, 365).await;
    let l = lowongan(&pool, mt, pg).await.unwrap();

    sqlx::query("UPDATE pks SET status = 'kedaluwarsa' WHERE mitra_id = $1")
        .bind(mt)
        .execute(&pool)
        .await
        .unwrap();
    let galat = sqlx::query("UPDATE lowongan SET status = 'dipublikasikan' WHERE id = $1")
        .bind(l)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(kode(&galat), "23514");
}

// ----------------------------------------------------------- Aturan skema

#[sqlx::test]
async fn aturan_skema_terkunci_tidak_bisa_diubah(pool: PgPool) {
    let p = periode(&pool, "P1").await;
    let (_, aturan) = aturan(&pool, p).await;

    sqlx::query("UPDATE aturan_skema SET templat_la = 'v1' WHERE id = $1")
        .bind(aturan)
        .execute(&pool)
        .await
        .expect("sebelum dikunci boleh diubah");
    sqlx::query("UPDATE aturan_skema SET dikunci_pada = now() WHERE id = $1")
        .bind(aturan)
        .execute(&pool)
        .await
        .expect("mengunci boleh");

    let galat = sqlx::query("UPDATE aturan_skema SET templat_la = 'v2' WHERE id = $1")
        .bind(aturan)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(kode(&galat), "23000");
    let galat = sqlx::query("DELETE FROM aturan_skema WHERE id = $1")
        .bind(aturan)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(kode(&galat), "23000");
}

#[sqlx::test]
async fn program_tidak_boleh_memakai_aturan_dari_periode_lain(pool: PgPool) {
    let (p1, p2) = (periode(&pool, "P1").await, periode(&pool, "P2").await);
    let (skema, aturan_p2) = aturan(&pool, p2).await;

    let galat = sqlx::query(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, 5)",
    )
    .bind(p1)
    .bind(skema)
    .bind(aturan_p2)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(kode(&galat), "23503");
}

// ---------------------------------------------------------- Peran dan hak

#[sqlx::test]
async fn peran_kaprodi_wajib_punya_cakupan_prodi(pool: PgPool) {
    let u = id(&pool, "INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', 'U', 'u@contoh.test') RETURNING id").await;
    let galat =
        sqlx::query("INSERT INTO peran_pengguna (pengguna_id, peran) VALUES ($1, 'kaprodi')")
            .bind(u)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(kode(&galat), "23514");
}

/// Sambungan terpisah yang sudah `SET ROLE immersion_app`: persis hak yang dimiliki backend.
async fn sebagai_app(pool: &PgPool) -> sqlx::pool::PoolConnection<sqlx::Postgres> {
    let ada: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app')",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(ada, "role immersion_app belum ada: jalankan deploy/initdb/01-roles.sh (compose dev membuatnya otomatis)");
    let mut c = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE immersion_app")
        .execute(&mut *c)
        .await
        .unwrap();
    c
}

#[sqlx::test]
async fn app_hanya_bisa_insert_di_riwayat_status_dan_jejak_audit(pool: PgPool) {
    let mut app = sebagai_app(&pool).await;

    sqlx::query("INSERT INTO riwayat_status (entitas, entitas_id, ke_status, aksi) VALUES ('berkas_immersion', gen_random_uuid(), 'diajukan', 'ajukan')")
        .execute(&mut *app).await.expect("INSERT riwayat_status");
    sqlx::query("INSERT INTO jejak_audit (aksi, entitas) VALUES ('ajukan', 'berkas_immersion')")
        .execute(&mut *app)
        .await
        .expect("INSERT jejak_audit");
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM riwayat_status")
        .fetch_one(&mut *app)
        .await
        .expect("SELECT riwayat_status");

    for sql in [
        "UPDATE riwayat_status SET aksi = 'x'",
        "DELETE FROM riwayat_status",
        "TRUNCATE riwayat_status",
        "UPDATE jejak_audit SET aksi = 'x'",
        "DELETE FROM jejak_audit",
        "TRUNCATE jejak_audit",
    ] {
        let galat = sqlx::query(sql).execute(&mut *app).await.expect_err(sql);
        assert_eq!(
            kode(&galat),
            "42501",
            "{sql} harus ditolak (insufficient_privilege)"
        );
    }
}

#[sqlx::test]
async fn pemilik_pun_tidak_bisa_mengubah_riwayat_dan_audit(pool: PgPool) {
    sqlx::query("INSERT INTO jejak_audit (aksi, entitas) VALUES ('ajukan', 'berkas_immersion')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO riwayat_status (entitas, entitas_id, ke_status, aksi) VALUES ('berkas_immersion', gen_random_uuid(), 'diajukan', 'ajukan')")
        .execute(&pool).await.unwrap();

    for sql in [
        "UPDATE jejak_audit SET aksi = 'x'",
        "DELETE FROM jejak_audit",
        "TRUNCATE jejak_audit",
        "UPDATE riwayat_status SET aksi = 'x'",
        "DELETE FROM riwayat_status",
        "TRUNCATE riwayat_status",
    ] {
        let galat = sqlx::query(sql).execute(&pool).await.expect_err(sql);
        assert_eq!(kode(&galat), "42501", "{sql} harus ditolak trigger");
    }
}

#[sqlx::test]
async fn cermin_siakad_dan_transisi_read_only_untuk_app(pool: PgPool) {
    let pr = prodi(&pool).await;
    mahasiswa(&pool, pr, "N1").await;
    let mut app = sebagai_app(&pool).await;

    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mahasiswa_siakad")
        .fetch_one(&mut *app)
        .await
        .expect("SELECT boleh");

    for sql in [
        "UPDATE mahasiswa_siakad SET ipk = 4.00",
        "DELETE FROM mahasiswa_siakad",
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif) SELECT 'X', 'X', prodi_id, 1, 1, 1, true FROM mahasiswa_siakad LIMIT 1",
        "UPDATE transisi_berkas SET peran = 'mahasiswa'",
        "DELETE FROM transisi_berkas",
        "UPDATE skema SET nama = 'x'",
    ] {
        let galat = sqlx::query(sql).execute(&mut *app).await.expect_err(sql);
        assert_eq!(kode(&galat), "42501", "{sql} harus ditolak");
    }
}

// ---------------------------------------------------- Seed transisi_berkas

#[sqlx::test]
async fn seed_transisi_membentuk_satu_alur_yang_utuh(pool: PgPool) {
    // Setiap status terjangkau dari 'draf'.
    let tak_terjangkau: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE jangkau(s) AS (
             SELECT 'draf'::status_berkas
             UNION
             SELECT t.ke_status FROM transisi_berkas t JOIN jangkau j ON t.dari_status = j.s
         )
         SELECT e::text FROM unnest(enum_range(NULL::status_berkas)) e
         WHERE e NOT IN (SELECT s FROM jangkau)",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        tak_terjangkau.is_empty(),
        "status tak terjangkau: {tak_terjangkau:?}"
    );

    // Status akhir tidak punya transisi keluar.
    let keluar_dari_akhir: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transisi_berkas
         WHERE dari_status IN ('ditutup','tidak_lolos','kedaluwarsa','mengundurkan_diri','dibatalkan')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(keluar_dari_akhir, 0);

    // Keputusan gate hanya oleh Rektor lewat paket gate; sebaliknya tidak ada aksi lain yang melalui gate.
    let salah_gate: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transisi_berkas
         WHERE (aksi IN ('tetapkan_gate','coret_gate')) <> (melalui_paket_gate AND peran = 'rektor')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(salah_gate, 0);

    // Revisi selalu kembali ke draf (pengaju).
    let revisi_salah: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transisi_berkas WHERE aksi = 'kembalikan' AND (ke_status <> 'draf' OR NOT wajib_alasan)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(revisi_salah, 0);

    // Tolak dan pembatalan wajib beralasan.
    let tanpa_alasan: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transisi_berkas
         WHERE ke_status IN ('tidak_lolos','dibatalkan','mengundurkan_diri') AND NOT wajib_alasan",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tanpa_alasan, 0);
}

#[sqlx::test]
async fn satu_pemilik_per_aksi_dijaga_database(pool: PgPool) {
    let galat = sqlx::query(
        "INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran) VALUES ('draf', 'ajukan', 'diajukan', 'staf_biro_immersion')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        kode(&galat),
        "23505",
        "pemilik kedua untuk aksi yang sama harus ditolak"
    );
}

#[sqlx::test]
async fn data_master_dasar_tersedia(pool: PgPool) {
    let skema: i64 = sqlx::query_scalar("SELECT count(*) FROM skema")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(skema, 4);
    let mut c = pool.acquire().await.unwrap();
    // Koneksi tetap sehat setelah semua tes pemicu (pastikan tidak ada transaksi menggantung).
    c.ping().await.unwrap();
}
