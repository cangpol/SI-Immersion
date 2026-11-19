//! Tes M12 irisan D1: indikator utama per periode, disaring cakupan peran. Butuh PostgreSQL.
//! Semua angka di bawah dihitung manual dari data uji di `dunia`.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    periode_kosong: Uuid,
    skema: String,
    staf: Sesi,
    lpm: Sesi,
    wr: Sesi,
    rektor: Sesi,
    kaprodi1: Sesi,
    kaprodi2: Sesi,
    dekan_b: Sesi,
    keuangan: Sesi,
    mhs: Sesi,
    pic: Sesi,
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

async fn riwayat(pool: &PgPool, berkas: Uuid, ke: &str, hari_lalu: i32) {
    sqlx::query(
        "INSERT INTO riwayat_status (entitas, entitas_id, ke_status, aksi, waktu)
         VALUES ('berkas_immersion', $1, $2, 'uji', now() - make_interval(days => $3))",
    )
    .bind(berkas)
    .bind(ke)
    .bind(hari_lalu)
    .execute(pool)
    .await
    .unwrap();
}

async fn logbook(
    pool: &PgPool,
    berkas: Uuid,
    penempatan: Uuid,
    minggu_lalu: i32,
    hari_ajukan: Option<i32>,
) {
    sqlx::query(
        "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai, status, diajukan_pada, pertama_diajukan_pada)
         SELECT $1, $2, m, CASE WHEN $4::int IS NULL THEN 'draf' ELSE 'diajukan' END::status_logbook,
                CASE WHEN $4::int IS NULL THEN NULL ELSE m::timestamp + make_interval(days => $4) END,
                CASE WHEN $4::int IS NULL THEN NULL ELSE m::timestamp + make_interval(days => $4) END
         FROM (SELECT (date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date - 7 * $3) AS m) x",
    )
    .bind(berkas)
    .bind(penempatan)
    .bind(minggu_lalu)
    .bind(hari_ajukan)
    .execute(pool)
    .await
    .unwrap();
}

async fn penempatan(pool: &PgPool, berkas: Uuid, lowongan: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai) VALUES ($1, $2, current_date - 100) RETURNING id",
    )
    .bind(berkas)
    .bind(lowongan)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn kasus(pool: &PgPool, berkas: Uuid, jenis: &str, selesai_setelah_hari: Option<i32>) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO kasus (berkas_id, jenis, judul, uraian, dibuka_pada)
         VALUES ($1, $2::text::jenis_kasus, 'J', 'U', now() - interval '50 days') RETURNING id",
    )
    .bind(berkas)
    .bind(jenis)
    .fetch_one(pool)
    .await
    .unwrap();
    if let Some(h) = selesai_setelah_hari {
        sqlx::query(
            "INSERT INTO riwayat_status (entitas, entitas_id, ke_status, aksi, waktu)
             VALUES ('kasus', $1, 'selesai', 'uji', now() - interval '50 days' + make_interval(days => $2))",
        )
        .bind(id)
        .bind(h)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn rekognisi(pool: &PgPool, berkas: Uuid, pengguna: Uuid, jumlah_mk: i32, sks: i32) {
    for i in 1..=jumlah_mk {
        for versi in [1, 2] {
            // Versi lama dan baru ada; hanya versi terbaru yang dihitung.
            sqlx::query(
                "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu, versi, diposting_oleh, referensi_siakad)
                 VALUES ($1, $2, $2, $3, 80, 'A', 4, $4, $5, 'ref')",
            )
            .bind(berkas)
            .bind(format!("MK{i}"))
            .bind(sks)
            .bind(versi)
            .bind(pengguna)
            .execute(pool)
            .await
            .unwrap();
        }
    }
}

async fn instrumen(
    pool: &PgPool,
    periode: Uuid,
    jenis: &str,
    pembuat: Uuid,
    pilihan: bool,
) -> (Uuid, Uuid) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO instrumen_survei (periode_id, jenis, judul, dibuat_oleh) VALUES ($1, $2::text::jenis_survei, 'J', $3) RETURNING id",
    )
    .bind(periode)
    .bind(jenis)
    .bind(pembuat)
    .fetch_one(pool)
    .await
    .unwrap();
    let q: Uuid = if pilihan {
        sqlx::query_scalar(
            "INSERT INTO pertanyaan_survei (instrumen_id, urutan, teks, tipe, opsi, opsi_positif)
             VALUES ($1, 1, 'Status?', 'pilihan', ARRAY['Bekerja', 'Mencari'], ARRAY['Bekerja']) RETURNING id",
        )
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
    } else {
        sqlx::query_scalar(
            "INSERT INTO pertanyaan_survei (instrumen_id, urutan, teks, tipe) VALUES ($1, 1, 'Puas?', 'skala') RETURNING id",
        )
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
    };
    sqlx::query("UPDATE instrumen_survei SET dibuka_pada = now(), dibuka_oleh = $2 WHERE id = $1")
        .bind(id)
        .bind(pembuat)
        .execute(pool)
        .await
        .unwrap();
    (id, q)
}

async fn jawab(
    pool: &PgPool,
    ins: (Uuid, Uuid),
    berkas: Uuid,
    pengguna: Uuid,
    skala: Option<i16>,
    pilihan: Option<&str>,
) {
    let j: Uuid = sqlx::query_scalar(
        "INSERT INTO jawaban_survei (instrumen_id, berkas_id, responden_id, peran) VALUES ($1, $2, $3, 'mahasiswa') RETURNING id",
    )
    .bind(ins.0)
    .bind(berkas)
    .bind(pengguna)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO jawaban_butir (jawaban_id, pertanyaan_id, skala, pilihan) VALUES ($1, $2, $3, $4)")
        .bind(j)
        .bind(ins.1)
        .bind(skala)
        .bind(pilihan)
        .execute(pool)
        .await
        .unwrap();
}

/// P1 (Fak A) dan P2 (Fak B). Berkas peserta: A1 (P1, direkognisi), A2 (P1, berjalan), B1 (P2, selesai).
/// A3 (P1, diajukan) bukan peserta. Berkas gate G1, G2 (P1) dan G3 (P2). Responden survei: A3 dan S1 sampai S4 (P1).
async fn dunia(pool: PgPool) -> Dunia {
    // Data uji ditanam langsung: pagar status berkas dan logbook dimatikan hanya di basis data uji ini.
    jalankan(
        &pool,
        "ALTER TABLE berkas_immersion DISABLE TRIGGER berkas_jaga_status",
    )
    .await;
    jalankan(&pool, "ALTER TABLE logbook DISABLE TRIGGER logbook_jaga").await;
    jalankan(
        &pool,
        "ALTER TABLE rekognisi DISABLE TRIGGER rekognisi_versi_dijaga",
    )
    .await;
    jalankan(
        &pool,
        "ALTER TABLE rekognisi DROP CONSTRAINT rekognisi_versi_koreksi",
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
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date - 120, current_date + 300) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode_kosong: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('Kosong', current_date + 301, current_date + 600) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let skema_id: Uuid = sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let skema: String = sqlx::query_scalar("SELECT nama FROM skema WHERE id = $1")
        .bind(skema_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let aturan: Uuid = sqlx::query_scalar(
        "INSERT INTO aturan_skema (skema_id, periode_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(skema_id)
    .bind(periode)
    .fetch_one(&pool)
    .await
    .unwrap();
    let program: Uuid = sqlx::query_scalar(
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status) VALUES ($1, $2, $3, 20, 'dibuka') RETURNING id",
    )
    .bind(periode)
    .bind(skema_id)
    .bind(aturan)
    .fetch_one(&pool)
    .await
    .unwrap();
    let sesi = |email: &'static str, peran: &'static str, prodi: Option<Uuid>| {
        let pool = pool.clone();
        async move { pengguna_dengan_sesi(&pool, email, "kampus", &[(peran, prodi, None)]).await }
    };
    let (staf_id, staf) = sesi("staf@uji.test", "staf_biro_immersion", None).await;
    let (_, lpm) = sesi("lpm@uji.test", "lpm", None).await;
    let (_, wr) = sesi("wr@uji.test", "wr_akademik", None).await;
    let (_, rektor) = sesi("rektor@uji.test", "rektor", None).await;
    let (_, kaprodi1) = sesi("kp1@uji.test", "kaprodi", Some(prodi[0])).await;
    let (_, kaprodi2) = sesi("kp2@uji.test", "kaprodi", Some(prodi[1])).await;
    let (_, keuangan) = sesi("keu@uji.test", "biro_keuangan", None).await;
    let (_, mhs) = sesi("mhs@uji.test", "mahasiswa", None).await;
    let (dekan_id, dekan_b) = pengguna_dengan_sesi(&pool, "dekan@uji.test", "kampus", &[]).await;
    jalankan(
        &pool,
        &format!("INSERT INTO peran_pengguna (pengguna_id, peran, fakultas) VALUES ('{dekan_id}', 'dekan', 'Fak B')"),
    )
    .await;
    let mitra: Uuid = sqlx::query_scalar("INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id")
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
        &format!("INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status) VALUES ('{mitra}', 'PKS-1', current_date - 30, current_date + 300, 'berlaku')"),
    )
    .await;
    let lowongan: Uuid = sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, kuota) VALUES ($1, $2, 'L', 5) RETURNING id",
    )
    .bind(mitra)
    .bind(program)
    .fetch_one(&pool)
    .await
    .unwrap();

    let a1 = berkas(&pool, periode, program, "A1", prodi[0], "direkognisi").await;
    let a2 = berkas(&pool, periode, program, "A2", prodi[0], "berjalan").await;
    let b1 = berkas(&pool, periode, program, "B1", prodi[1], "selesai").await;
    let a3 = berkas(&pool, periode, program, "A3", prodi[0], "diajukan").await;

    // Median hari pengajuan -> LA: A1 10, A2 20, B1 30. A3 belum mencapai LA.
    for (b, hari) in [(a1, 10), (a2, 20), (b1, 30)] {
        riwayat(&pool, b, "diajukan", 100).await;
        riwayat(&pool, b, "la_lengkap", 100 - hari).await;
    }
    riwayat(&pool, a3, "diajukan", 5).await;

    // Logbook: A1 tepat + terlambat, A2 tepat + draf (diabaikan), B1 terlambat.
    let (p1, p2, p3) = (
        penempatan(&pool, a1, lowongan).await,
        penempatan(&pool, a2, lowongan).await,
        penempatan(&pool, b1, lowongan).await,
    );
    logbook(&pool, a1, p1, 5, Some(3)).await;
    logbook(&pool, a1, p1, 4, Some(20)).await;
    logbook(&pool, a2, p2, 5, Some(2)).await;
    logbook(&pool, a2, p2, 4, None).await;
    logbook(&pool, b1, p3, 5, Some(30)).await;

    // Kasus: A1 dua (satu selesai setelah 4 hari), B1 satu (selesai setelah 6 hari).
    kasus(&pool, a1, "mitra", Some(4)).await;
    kasus(&pool, a1, "akademik", None).await;
    kasus(&pool, b1, "mitra", Some(6)).await;

    // Rekognisi: A1 10 mata kuliah x 4 SKS = 40 (penuh); B1 2 x 4 = 8.
    let (pengguna_baa, _) =
        pengguna_dengan_sesi(&pool, "baa@uji.test", "kampus", &[("baa", None, None)]).await;
    rekognisi(&pool, a1, pengguna_baa, 10, 4).await;
    rekognisi(&pool, b1, pengguna_baa, 2, 4).await;

    // Survei: 5 responden mahasiswa (rata-rata 4,4), 4 responden mitra (di bawah minimal), 5 responden tracer (80%).
    let mut responden = vec![a3];
    for n in 1..=4 {
        responden.push(berkas(&pool, periode, program, &format!("S{n}"), prodi[0], "draf").await);
    }
    let ins_mhs = instrumen(&pool, periode, "mahasiswa", staf_id, false).await;
    let ins_mitra = instrumen(&pool, periode, "mitra", staf_id, false).await;
    let ins_tracer = instrumen(&pool, periode, "tracer", staf_id, true).await;
    for (i, b) in responden.iter().enumerate() {
        jawab(&pool, ins_mhs, *b, staf_id, Some([5, 4, 4, 5, 4][i]), None).await;
        if i < 4 {
            jawab(&pool, ins_mitra, *b, staf_id, Some(5), None).await;
        }
        jawab(
            &pool,
            ins_tracer,
            *b,
            staf_id,
            None,
            Some(if i == 0 { "Mencari" } else { "Bekerja" }),
        )
        .await;
    }

    // Gate eligibility: G1 dan G3 lolos, G2 dicoret. Paket ditetapkan.
    let g1 = berkas(&pool, periode, program, "G1", prodi[0], "draf").await;
    let g2 = berkas(&pool, periode, program, "G2", prodi[0], "draf").await;
    let g3 = berkas(&pool, periode, program, "G3", prodi[1], "draf").await;
    for g in [g1, g2, g3] {
        jalankan(
            &pool,
            &format!("UPDATE berkas_immersion SET status = 'eligible' WHERE id = '{g}'"),
        )
        .await;
    }
    let paket: Uuid = sqlx::query_scalar(
        "INSERT INTO paket_gate (jenis, periode_id, disusun_oleh) VALUES ('eligibility', $1, $2) RETURNING id",
    )
    .bind(periode)
    .bind(staf_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    for g in [g1, g2, g3] {
        sqlx::query("INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun) VALUES ($1, $2, $3, 'eligible')")
            .bind(paket)
            .bind(g)
            .bind(periode)
            .execute(&pool)
            .await
            .unwrap();
    }
    for sql in [
        format!("UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = '{staf_id}', diajukan_pada = now(), peran_penetap = 'rektor' WHERE id = '{paket}'"),
        format!("UPDATE paket_gate SET status = 'direkomendasikan', direkomendasikan_oleh = '{staf_id}', direkomendasikan_pada = now() WHERE id = '{paket}'"),
        format!("UPDATE paket_gate_berkas SET dicoret = true, alasan_coret = 'Tidak lengkap' WHERE paket_id = '{paket}' AND berkas_id = '{g2}'"),
        format!("UPDATE paket_gate SET status = 'ditetapkan', nomor_sk = 'SK-1', ditetapkan_oleh = '{staf_id}', ditetapkan_pada = now() WHERE id = '{paket}'"),
    ] {
        jalankan(&pool, &sql).await;
    }

    // Satu tindakan perbaikan terbuka dari survei.
    sqlx::query(
        "INSERT INTO tindakan_perbaikan (periode_id, sumber, instrumen_id, temuan, sasaran, tenggat, dibuat_oleh)
         VALUES ($1, 'survei', $2, 'Temuan', 'm2', current_date + 30, $3)",
    )
    .bind(periode)
    .bind(ins_mhs.0)
    .bind(staf_id)
    .execute(&pool)
    .await
    .unwrap();

    Dunia {
        pool,
        periode,
        periode_kosong,
        skema,
        staf,
        lpm,
        wr,
        rektor,
        kaprodi1,
        kaprodi2,
        dekan_b,
        keuangan,
        mhs,
        pic,
    }
}

async fn ambil(d: &Dunia, s: &Sesi, periode: Uuid) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/laporan/indikator?periode_id={periode}"),
        s,
        None,
    )
    .await
}

async fn ok(d: &Dunia, s: &Sesi) -> Value {
    let r = ambil(d, s, d.periode).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    r.json()
}

#[sqlx::test(migrations = "./migrations")]
async fn indikator_dihitung_dari_data_operasional(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.staf).await;
    assert_eq!(j["cakupan"], "semua");
    // Peserta = berkas berjalan sampai ditutup: A1, A2, B1 (A3 masih diajukan, berkas gate dan survei belum jalan).
    assert_eq!(j["total_peserta"], 3);
    let peserta = j["peserta"].as_array().unwrap();
    assert_eq!(peserta.len(), 2);
    assert!(peserta.iter().all(|p| p["skema"] == d.skema.as_str()));
    let fak = |f: &str| peserta.iter().find(|p| p["fakultas"] == f).unwrap()["jumlah"].clone();
    assert_eq!((fak("Fak A"), fak("Fak B")), (2.into(), 1.into()));
    // Selesai: A1 (direkognisi) dan B1 (selesai) dari 3 peserta.
    assert_eq!(j["penyelesaian"]["pembilang"], 2);
    assert_eq!(j["penyelesaian"]["penyebut"], 3);
    assert_eq!(j["penyelesaian"]["persen"], 66.7);
    // Gate eligibility: 2 dari 3 lolos (G2 dicoret); placement belum ada paket, jadi kosong bukan 0%.
    let gate = j["gate"].as_array().unwrap();
    assert_eq!(gate.len(), 2);
    let el = gate.iter().find(|g| g["jenis"] == "eligibility").unwrap();
    assert_eq!(
        (
            el["paket"].as_i64(),
            el["lolos"]["pembilang"].as_i64(),
            el["lolos"]["penyebut"].as_i64()
        ),
        (Some(1), Some(2), Some(3))
    );
    assert_eq!(el["lolos"]["persen"], 66.7);
    let pl = gate.iter().find(|g| g["jenis"] == "placement").unwrap();
    assert_eq!(pl["paket"], 0);
    assert!(pl["lolos"]["persen"].is_null());
    // Median 10, 20, 30 hari = 20; A3 belum mencapai LA sehingga tidak dihitung.
    assert_eq!(j["median_hari_ke_la"]["hari"], 20.0);
    assert_eq!(j["median_hari_ke_la"]["berkas"], 3);
    // Logbook yang pernah diajukan: 4 (draf diabaikan); tepat waktu: 2 (A1 hari ke-3, A2 hari ke-2).
    assert_eq!(j["logbook_tepat_waktu"]["penyebut"], 4);
    assert_eq!(j["logbook_tepat_waktu"]["pembilang"], 2);
    assert_eq!(j["logbook_tepat_waktu"]["persen"], 50.0);
    // Kasus: 3 dibuka, 2 selesai (4 dan 6 hari).
    assert_eq!(j["kasus"]["dibuka"], 3);
    assert_eq!(j["kasus"]["selesai"], 2);
    assert_eq!(j["kasus"]["rata_hari_selesai"], 5.0);
    // Rekognisi penuh: A1 (40 SKS, versi lama diabaikan) dari A1 dan B1 yang selesai.
    assert_eq!(j["rekognisi_penuh"]["pembilang"], 1);
    assert_eq!(j["rekognisi_penuh"]["penyebut"], 2);
    assert_eq!(j["rekognisi_penuh"]["persen"], 50.0);
    // Survei: mahasiswa 5 responden (rata 4,4), mitra 4 responden (disembunyikan), tracer 4 dari 5 bekerja.
    assert_eq!(j["kepuasan_mahasiswa"]["responden"], 5);
    assert_eq!(j["kepuasan_mahasiswa"]["rata"], 4.4);
    assert_eq!(j["kepuasan_mitra"]["responden"], 4);
    assert_eq!(j["kepuasan_mitra"]["cukup"], false);
    assert!(j["kepuasan_mitra"]["rata"].is_null());
    assert_eq!(j["tracer"]["cukup"], true);
    assert_eq!(j["tracer"]["persen"], 80.0);
    assert_eq!(j["tindakan"]["terbuka"], 1);
    assert_eq!(j["tindakan"]["lewat_tenggat"], 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_baca_penuh_melihat_angka_yang_sama(pool: PgPool) {
    let d = dunia(pool).await;
    let acuan = ok(&d, &d.staf).await;
    for s in [&d.lpm, &d.wr, &d.rektor] {
        assert_eq!(ok(&d, s).await, acuan);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn kaprodi_hanya_prodinya_dan_tanpa_ringkasan_tindakan(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.kaprodi1).await;
    assert_eq!(j["cakupan"], "terbatas");
    assert_eq!(j["total_peserta"], 2);
    assert_eq!(j["penyelesaian"]["persen"], 50.0);
    // Gate: G1 lolos, G2 dicoret (prodi P1).
    let el = j["gate"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["jenis"] == "eligibility")
        .unwrap()
        .clone();
    assert_eq!(el["lolos"]["persen"], 50.0);
    // Median A1 (10) dan A2 (20) = 15.
    assert_eq!(j["median_hari_ke_la"]["hari"], 15.0);
    assert_eq!(j["median_hari_ke_la"]["berkas"], 2);
    // Logbook A1 dan A2: 3 diajukan, 2 tepat.
    assert_eq!(j["logbook_tepat_waktu"]["penyebut"], 3);
    assert_eq!(j["kasus"]["dibuka"], 2);
    assert_eq!(j["kasus"]["rata_hari_selesai"], 4.0);
    assert_eq!(j["rekognisi_penuh"]["persen"], 100.0);
    // Ringkasan tindakan hanya untuk peran yang membaca seluruh prodi.
    assert!(j["tindakan"].is_null());
    // Prodi lain tidak bocor: P2 hanya melihat B1.
    let j2 = ok(&d, &d.kaprodi2).await;
    assert_eq!(j2["total_peserta"], 1);
    assert_eq!(j2["median_hari_ke_la"]["hari"], 30.0);
    assert_eq!(j2["kasus"]["dibuka"], 1);
    assert_eq!(j2["rekognisi_penuh"]["persen"], 0.0);
    // Survei: semua responden ada di P1, jadi P2 tidak punya responden dan angkanya tersembunyi.
    assert_eq!(j2["kepuasan_mahasiswa"]["responden"], 0);
    assert!(j2["kepuasan_mahasiswa"]["rata"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn dekan_hanya_fakultasnya(pool: PgPool) {
    let d = dunia(pool).await;
    let j = ok(&d, &d.dekan_b).await;
    assert_eq!(j["cakupan"], "terbatas");
    assert_eq!(j["total_peserta"], 1);
    assert_eq!(j["peserta"][0]["fakultas"], "Fak B");
    assert_eq!(j["logbook_tepat_waktu"]["penyebut"], 1);
    assert_eq!(j["logbook_tepat_waktu"]["persen"], 0.0);
    let el = j["gate"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["jenis"] == "eligibility")
        .unwrap()
        .clone();
    assert_eq!(el["lolos"]["persen"], 100.0);
}

#[sqlx::test(migrations = "./migrations")]
async fn peran_lain_ditolak_dan_periode_tak_dikenal_404(pool: PgPool) {
    let d = dunia(pool).await;
    for s in [&d.keuangan, &d.mhs, &d.pic] {
        assert_eq!(ambil(&d, s, d.periode).await.status, 403);
    }
    assert_eq!(ambil(&d, &d.staf, Uuid::new_v4()).await.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn periode_tanpa_data_menghasilkan_kosong_bukan_nol_persen(pool: PgPool) {
    let d = dunia(pool).await;
    let r = ambil(&d, &d.staf, d.periode_kosong).await;
    assert_eq!(r.status, 200);
    let j = r.json();
    assert_eq!(j["total_peserta"], 0);
    assert!(j["peserta"].as_array().unwrap().is_empty());
    for k in ["penyelesaian", "logbook_tepat_waktu", "rekognisi_penuh"] {
        assert!(j[k]["persen"].is_null(), "{k}");
    }
    assert!(j["median_hari_ke_la"]["hari"].is_null());
    assert!(j["kasus"]["rata_hari_selesai"].is_null());
    assert!(j["tracer"]["persen"].is_null());
    assert!(j["kepuasan_mahasiswa"]["rata"].is_null());
}
