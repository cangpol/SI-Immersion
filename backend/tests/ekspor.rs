//! Tes M12 irisan D4: ekspor CSV dan PDF. Isi berkas harus sama dengan layar, peran dan cakupan mengikuti halaman yang
//! sama, setiap unduhan tercatat di audit, dan sel CSV tidak boleh menjalankan rumus. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    staf: Sesi,
    lpm: Sesi,
    wr: Sesi,
    kaprodi1: Sesi,
    keuangan: Sesi,
    mhs: Sesi,
    pic: Sesi,
    bks: Sesi,
}

async fn jalankan(pool: &PgPool, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

async fn berkas(
    pool: &PgPool,
    periode: Uuid,
    program: Uuid,
    nim: &str,
    prodi: Uuid,
    status: &str,
) -> Uuid {
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif)
         VALUES ($1, $1, $2, 5, 3.5, 90, true)",
    )
    .bind(nim)
    .bind(prodi)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id, status)
         SELECT id, $2, $3, $4::text::status_berkas FROM mahasiswa_siakad WHERE nim = $1 RETURNING id",
    )
    .bind(nim)
    .bind(periode)
    .bind(program)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// P1: A1 direkognisi, A2 berjalan. P2: B1 selesai. Mitra bernama "=CMD()" (uji injeksi rumus) dengan satu peserta.
/// CPL1 milik P1. Evaluasi PPEPP periode ini sudah ditetapkan dan punya satu tindakan perbaikan.
async fn dunia(pool: PgPool) -> Dunia {
    jalankan(
        &pool,
        "ALTER TABLE berkas_immersion DISABLE TRIGGER berkas_jaga_status",
    )
    .await;
    let mut prodi = Vec::new();
    for (kode, fak) in [("P1", "Fak A"), ("P2", "Fak B")] {
        prodi.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, $2) RETURNING id",
            )
            .bind(kode)
            .bind(fak)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('Angkatan 2026', current_date - 120, current_date + 200) RETURNING id",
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
    let sesi = |email: &'static str, peran: &'static str, prodi: Option<Uuid>| {
        let pool = pool.clone();
        async move { pengguna_dengan_sesi(&pool, email, "kampus", &[(peran, prodi, None)]).await }
    };
    let (staf_id, staf) = sesi("staf@uji.test", "staf_biro_immersion", None).await;
    let (lpm_id, lpm) = sesi("lpm@uji.test", "lpm", None).await;
    let (_, wr) = sesi("wr@uji.test", "wr_akademik", None).await;
    let (_, kaprodi1) = sesi("kp1@uji.test", "kaprodi", Some(prodi[0])).await;
    let (_, keuangan) = sesi("keu@uji.test", "biro_keuangan", None).await;
    let (_, mhs) = sesi("mhs@uji.test", "mahasiswa", None).await;
    let (_, bks) = sesi("bks@uji.test", "biro_kerja_sama", None).await;
    let mitra: Uuid = sqlx::query_scalar("INSERT INTO mitra (nama, jenis, status) VALUES ('=CMD()', 'industri', 'aktif') RETURNING id")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (_, pic) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra))],
    )
    .await;
    jalankan(
        &pool,
        &format!("INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status) VALUES ('{mitra}', 'PKS-1', current_date - 30, current_date + 600, 'berlaku')"),
    )
    .await;
    let lowongan: Uuid = sqlx::query_scalar("INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'L', 5) RETURNING id")
        .bind(mitra)
        .bind(program)
        .fetch_one(&pool)
        .await
        .unwrap();
    let a1 = berkas(&pool, periode, program, "A1", prodi[0], "direkognisi").await;
    berkas(&pool, periode, program, "A2", prodi[0], "berjalan").await;
    berkas(&pool, periode, program, "B1", prodi[1], "selesai").await;
    sqlx::query("INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date - 100)")
        .bind(a1)
        .bind(lowongan)
        .execute(&pool)
        .await
        .unwrap();
    jalankan(
        &pool,
        &format!(
            "INSERT INTO cpl (prodi_id, kode, deskripsi) VALUES ('{}', 'CPL1', 'Analisis')",
            prodi[0]
        ),
    )
    .await;

    let evaluasi: Uuid = sqlx::query_scalar(
        "INSERT INTO evaluasi_ppepp (periode_id, dibuat_oleh) VALUES ($1, $2) RETURNING id",
    )
    .bind(periode)
    .bind(lpm_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    for s in [
        "penetapan",
        "pelaksanaan",
        "evaluasi",
        "pengendalian",
        "peningkatan",
    ] {
        sqlx::query("INSERT INTO butir_ppepp (evaluasi_id, standar, penilaian, catatan) VALUES ($1, $2::text::standar_ppepp, 3, $3)")
            .bind(evaluasi)
            .bind(s)
            .bind(format!("Catatan {s}"))
            .execute(&pool)
            .await
            .unwrap();
    }
    jalankan(
        &pool,
        &format!("UPDATE evaluasi_ppepp SET status = 'ditetapkan', ditetapkan_oleh = '{lpm_id}', ditetapkan_pada = now() WHERE id = '{evaluasi}'"),
    )
    .await;
    sqlx::query(
        "INSERT INTO tindakan_perbaikan (periode_id, sumber, evaluasi_id, standar, temuan, sasaran, tenggat, dibuat_oleh)
         VALUES ($1, 'ppepp', $2, 'evaluasi', 'Evaluasi formatif belum merata', 'm2', current_date + 30, $3)",
    )
    .bind(periode)
    .bind(evaluasi)
    .bind(lpm_id)
    .execute(&pool)
    .await
    .unwrap();
    let _ = staf_id;

    Dunia {
        pool,
        periode,
        staf,
        lpm,
        wr,
        kaprodi1,
        keuangan,
        mhs,
        pic,
        bks,
    }
}

async fn unduh(d: &Dunia, s: &Sesi, jenis: &str, format: &str) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!(
            "/api/laporan/ekspor/{jenis}?periode_id={}&format={format}",
            d.periode
        ),
        s,
        None,
    )
    .await
}

fn teks(r: &Respons) -> String {
    String::from_utf8(r.body.clone()).unwrap()
}

async fn jumlah_audit(d: &Dunia) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'ekspor_laporan'")
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn csv_rekap_periode_sama_dengan_angka_di_layar(pool: PgPool) {
    let d = dunia(pool).await;
    let r = unduh(&d, &d.staf, "rekap_periode", "csv").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type"), Some("text/csv; charset=utf-8"));
    assert_eq!(
        r.header("content-disposition"),
        Some("attachment; filename=\"rekap-periode-angkatan-2026.csv\"")
    );
    assert_eq!(r.header("cache-control"), Some("no-store"));
    let t = teks(&r);
    // BOM untuk Excel, pemisah titik koma, desimal koma.
    assert!(t.starts_with('\u{feff}'));
    assert!(t.contains("Laporan;Rekap Periode Immersion\r\n"));
    assert!(t.contains("Periode;Angkatan 2026\r\n"));
    assert!(t.contains("Tingkat penyelesaian;66,7%;2 dari 3\r\n"));
    // Indikator tanpa data: kosong, bukan 0%.
    assert!(t.contains("Gate Placement;Belum ada data;;0\r\n"));
    // Angka sama dengan endpoint layar.
    let layar = panggil(
        &d.pool,
        "GET",
        &format!("/api/laporan/indikator?periode_id={}", d.periode),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(layar["total_peserta"], 3);
    assert!(t.contains("Peserta;3;"));
    assert!(t.contains("Internship/Co-op;Fak A;2\r\n"));
    assert!(t.contains("Internship/Co-op;Fak B;1\r\n"));
}

#[sqlx::test(migrations = "./migrations")]
async fn pdf_berisi_judul_dan_tabel_dan_berformat_pdf(pool: PgPool) {
    let d = dunia(pool).await;
    let r = unduh(&d, &d.lpm, "rekap_periode", "pdf").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type"), Some("application/pdf"));
    assert_eq!(
        r.header("content-disposition"),
        Some("attachment; filename=\"rekap-periode-angkatan-2026.pdf\"")
    );
    assert!(r.body.starts_with(b"%PDF-"));
    let ada = |kata: &str| r.body.windows(kata.len()).any(|w| w == kata.as_bytes());
    assert!(ada("REKAP PERIODE IMMERSION"));
    assert!(ada("Periode Angkatan 2026"));
    assert!(ada("Tingkat penyelesaian"));
    assert!(ada("66,7%"));
}

#[sqlx::test(migrations = "./migrations")]
async fn cakupan_kaprodi_dan_tindakan_hanya_untuk_peran_baca_penuh(pool: PgPool) {
    let d = dunia(pool).await;
    let kp = teks(&unduh(&d, &d.kaprodi1, "rekap_periode", "csv").await);
    // Kaprodi P1 hanya melihat A1 dan A2, dan tanpa ringkasan tindakan perbaikan.
    assert!(kp.contains("Peserta;2;"));
    assert!(!kp.contains("Fak B"));
    assert!(!kp.contains("Tindakan perbaikan periode ini"));
    let penuh = teks(&unduh(&d, &d.wr, "rekap_periode", "csv").await);
    assert!(penuh.contains("Tindakan perbaikan periode ini"));
    assert!(penuh.contains("Terbuka;1\r\n"));
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_salah_ditolak_dan_tidak_tercatat_sebagai_unduhan(pool: PgPool) {
    let d = dunia(pool).await;
    for jenis in ["rekap_periode", "akreditasi", "ppepp", "mitra"] {
        for s in [&d.mhs, &d.keuangan] {
            assert_eq!(unduh(&d, s, jenis, "csv").await.status, 403, "{jenis}");
        }
    }
    // Kaprodi boleh rekap dan akreditasi untuk prodinya, tetapi bukan evaluasi PPEPP maupun daftar mitra.
    assert_eq!(unduh(&d, &d.kaprodi1, "ppepp", "csv").await.status, 403);
    assert_eq!(unduh(&d, &d.kaprodi1, "mitra", "csv").await.status, 403);
    // Biro Immersion bukan PIC atau Biro Kerja Sama: daftar mitra bukan miliknya.
    assert_eq!(unduh(&d, &d.staf, "mitra", "pdf").await.status, 403);
    assert_eq!(jumlah_audit(&d).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn setiap_unduhan_tercatat_di_audit_dengan_jenis_dan_format(pool: PgPool) {
    let d = dunia(pool).await;
    assert_eq!(unduh(&d, &d.staf, "rekap_periode", "csv").await.status, 200);
    assert_eq!(unduh(&d, &d.staf, "rekap_periode", "pdf").await.status, 200);
    assert_eq!(jumlah_audit(&d).await, 2);
    let baris: Vec<(String, String)> = sqlx::query_as(
        "SELECT nilai_baru->>'jenis', nilai_baru->>'format' FROM jejak_audit WHERE aksi = 'ekspor_laporan' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        baris,
        vec![
            ("rekap-periode".to_string(), "csv".to_string()),
            ("rekap-periode".to_string(), "pdf".to_string())
        ]
    );
    let pelaku: i64 = sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'ekspor_laporan' AND pelaku_id IS NOT NULL AND entitas_id = $1")
        .bind(d.periode)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(pelaku, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn parameter_salah_dijelaskan(pool: PgPool) {
    let d = dunia(pool).await;
    assert_eq!(unduh(&d, &d.staf, "tidak_ada", "csv").await.status, 404);
    let r = unduh(&d, &d.staf, "rekap_periode", "xlsx").await;
    assert_eq!(r.status, 422);
    assert!(r.json()["pesan"].as_str().unwrap().contains("csv atau pdf"));
    let r = panggil(
        &d.pool,
        "GET",
        &format!(
            "/api/laporan/ekspor/rekap_periode?periode_id={}&format=csv",
            Uuid::new_v4()
        ),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    assert_eq!(jumlah_audit(&d).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn sel_csv_tidak_menjalankan_rumus(pool: PgPool) {
    let d = dunia(pool).await;
    // Nama mitra "=CMD()" diawali apostrof sehingga Excel membacanya sebagai teks.
    let t = teks(&unduh(&d, &d.bks, "mitra", "csv").await);
    assert!(t.contains("\r\n'=CMD();0;0;1;0\r\n"), "{t}");
    assert!(!t.contains("\r\n=CMD()"));
    // PIC Mitra hanya mendapat mitranya sendiri.
    let pic = teks(&unduh(&d, &d.pic, "mitra", "csv").await);
    assert!(pic.contains("'=CMD()"));
}

#[sqlx::test(migrations = "./migrations")]
async fn akreditasi_memuat_indikator_dan_ketercapaian_cpl(pool: PgPool) {
    let d = dunia(pool).await;
    let t = teks(&unduh(&d, &d.lpm, "akreditasi", "csv").await);
    assert!(t.contains("Laporan;Data Pendukung Akreditasi dan IKU"));
    assert!(t.contains("Tingkat penyelesaian;66,7%"));
    assert!(t.contains("Ketercapaian CPL (ambang nilai akhir 55,0)"));
    // CPL tanpa peserta: kosong, bukan 0%.
    assert!(
        t.contains("P1;CPL1;0;0;Belum ada data;Belum ada data\r\n"),
        "{t}"
    );
    let pdf = unduh(&d, &d.lpm, "akreditasi", "pdf").await;
    assert_eq!(pdf.status, 200);
    assert!(pdf.body.starts_with(b"%PDF-"));
}

#[sqlx::test(migrations = "./migrations")]
async fn ppepp_memuat_evaluasi_dan_tindakan(pool: PgPool) {
    let d = dunia(pool).await;
    let t = teks(&unduh(&d, &d.lpm, "ppepp", "csv").await);
    assert!(t.contains("Evaluasi PPEPP (status: ditetapkan)"));
    assert!(t.contains("Penetapan;3 Baik;Catatan penetapan\r\n"));
    assert!(t.contains("Peningkatan;3 Baik;Catatan peningkatan\r\n"));
    assert!(t.contains("Evaluasi formatif belum merata;M2 Desain Program;terbuka;"));
    // Biro dan pimpinan boleh membaca laporan PPEPP.
    assert_eq!(unduh(&d, &d.staf, "ppepp", "csv").await.status, 200);
    assert_eq!(unduh(&d, &d.wr, "ppepp", "pdf").await.status, 200);
}
