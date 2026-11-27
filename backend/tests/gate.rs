//! Tes M10 Gate (irisan A): kriteria kelayakan, penyusunan paket, cakupan, dan pagar basis data. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    prodi_f1: Uuid,
    prodi_f2: Uuid,
    program: Uuid,
    lowongan: Uuid,
    pic_id: Uuid,
    kaprodi_id: Uuid,
    staf: Sesi,
    kepala: Sesi,
    dekan_f1: Sesi,
    dekan_f2: Sesi,
    wr: Sesi,
    rektor: Sesi,
    kaprodi: Sesi,
    mahasiswa: Sesi,
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for (kode, fak) in [("F1A", "Fak 1"), ("F2A", "Fak 2")] {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, $2) RETURNING id",
        )
        .bind(kode)
        .bind(fak)
        .fetch_one(&pool)
        .await
        .unwrap();
        prodi.push(id);
    }
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date + 30, current_date + 395) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let skema: Uuid =
        sqlx::query_scalar("SELECT id FROM skema WHERE jenis = 'internship_coop'::jenis_skema")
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
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('PT Alfa', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO pks (mitra_id, nomor, tanggal_mulai, tanggal_berakhir, status)
         VALUES ($1, 'PKS/Alfa', current_date - 30, current_date + 300, 'berlaku')",
    )
    .bind(mitra)
    .execute(&pool)
    .await
    .unwrap();
    let lowongan: Uuid = sqlx::query_scalar(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, status)
         VALUES ($1, $2, 'Analis', 'Deskripsi', 'SQL', 50, 'Jakarta', 'dipublikasikan') RETURNING id",
    )
    .bind(mitra)
    .bind(program)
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
    let (_, kepala) = pengguna_dengan_sesi(
        &pool,
        "kepala@uji.test",
        "kampus",
        &[("kepala_biro_immersion", None, None)],
    )
    .await;
    let (_, wr) = pengguna_dengan_sesi(
        &pool,
        "wr@uji.test",
        "kampus",
        &[("wr_akademik", None, None)],
    )
    .await;
    let (_, rektor) = pengguna_dengan_sesi(
        &pool,
        "rektor@uji.test",
        "kampus",
        &[("rektor", None, None)],
    )
    .await;
    let (kaprodi_id, kaprodi) = pengguna_dengan_sesi(
        &pool,
        "kaprodi@uji.test",
        "kampus",
        &[("kaprodi", Some(prodi[0]), None)],
    )
    .await;
    let (_, mahasiswa) = pengguna_dengan_sesi(
        &pool,
        "mhs-sesi@uji.test",
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    let (pic_id, _) = pengguna_dengan_sesi(
        &pool,
        "pic@uji.test",
        "mitra",
        &[("pic_mitra", None, Some(mitra))],
    )
    .await;
    let mut dekan = Vec::new();
    for (email, fak) in [("dekan1@uji.test", "Fak 1"), ("dekan2@uji.test", "Fak 2")] {
        let (id, sesi) = pengguna_dengan_sesi(&pool, email, "kampus", &[]).await;
        sqlx::query(
            "INSERT INTO peran_pengguna (pengguna_id, peran, fakultas) VALUES ($1, 'dekan', $2)",
        )
        .bind(id)
        .bind(fak)
        .execute(&pool)
        .await
        .unwrap();
        dekan.push(sesi);
    }
    let dekan_f2 = dekan.pop().unwrap();
    let dekan_f1 = dekan.pop().unwrap();
    Dunia {
        pool,
        periode,
        prodi_f1: prodi[0],
        prodi_f2: prodi[1],
        program,
        lowongan,
        pic_id,
        kaprodi_id,
        staf,
        kepala,
        dekan_f1,
        dekan_f2,
        wr,
        rektor,
        kaprodi,
        mahasiswa,
    }
}

const JALUR: [&str; 7] = [
    "diajukan",
    "terverifikasi",
    "eligible",
    "matching",
    "diterima_mitra",
    "ditempatkan",
    "la_lengkap",
];

/// Berkas mahasiswa baru pada `status`, ditempatkan dengan menyusuri transisi sah (pemicu basis data ikut teruji).
async fn berkas(d: &Dunia, nama: &str, prodi: Uuid, status: &str) -> Uuid {
    let (mhs_id, _) = pengguna_dengan_sesi(
        &d.pool,
        &format!("{nama}@uji.test"),
        "kampus",
        &[("mahasiswa", None, None)],
    )
    .await;
    sqlx::query(
        "INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
         VALUES ($1, $1, $2, 5, 3.5, 90, true, $3)",
    )
    .bind(nama)
    .bind(prodi)
    .bind(mhs_id)
    .execute(&d.pool)
    .await
    .unwrap();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
         SELECT m.id, $2, $3 FROM mahasiswa_siakad m WHERE m.pengguna_id = $1 RETURNING id",
    )
    .bind(mhs_id)
    .bind(d.periode)
    .bind(d.program)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    if status != "draf" {
        let akhir = JALUR
            .iter()
            .position(|s| *s == status)
            .expect("status uji dikenal");
        for s in &JALUR[..=akhir] {
            sqlx::query(&format!(
                "UPDATE berkas_immersion SET status = '{s}' WHERE id = $1"
            ))
            .bind(id)
            .execute(&d.pool)
            .await
            .unwrap();
        }
    }
    id
}

/// Penempatan aktif dan LA versi 1 untuk berkas yang sudah Ditempatkan, dengan tanda tangan sebanyak `tanda_tangan`
/// (0 sampai 3). Tiga tanda tangan membuat LA berlaku; urutan dan hash mengikuti pagar basis data.
async fn penempatan_la(d: &Dunia, berkas: Uuid, mahasiswa: Uuid, tanda_tangan: i16) {
    let penempatan: Uuid = sqlx::query_scalar(
        "INSERT INTO penempatan (berkas_id, lowongan_id, tanggal_mulai, tanggal_selesai)
         VALUES ($1, $2, current_date, current_date + 300) RETURNING id",
    )
    .bind(berkas)
    .bind(d.lowongan)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let la: Uuid = sqlx::query_scalar(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah)
         VALUES ($1, 1, 'Isi LA', sha256('Isi LA'::bytea), '[]'::jsonb, '[]'::jsonb) RETURNING id",
    )
    .bind(penempatan)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let pelaku = [
        (mahasiswa, "mahasiswa"),
        (d.pic_id, "pic_mitra"),
        (d.kaprodi_id, "kaprodi"),
    ];
    let status_sesudah = ["ttd_mahasiswa", "ttd_mitra", "berlaku"];
    for i in 0..usize::try_from(tanda_tangan).unwrap() {
        sqlx::query(
            "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi, persetujuan_lokasi)
             VALUES ($1, $2, $3, $4::peran, sha256('Isi LA'::bytea), true, true)",
        )
        .bind(la)
        .bind(i16::try_from(i + 1).unwrap())
        .bind(pelaku[i].0)
        .bind(pelaku[i].1)
        .execute(&d.pool)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE learning_agreement SET status = $2::status_la,
                    berlaku_pada = CASE WHEN $2 = 'berlaku' THEN now() END WHERE id = $1",
        )
        .bind(la)
        .bind(status_sesudah[i])
        .execute(&d.pool)
        .await
        .unwrap();
    }
}

async fn mahasiswa_id(d: &Dunia, berkas: Uuid) -> Uuid {
    sqlx::query_scalar(
        "SELECT m.pengguna_id FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id WHERE b.id = $1",
    )
    .bind(berkas)
    .fetch_one(&d.pool)
    .await
    .unwrap()
}

/// Berkas LA Lengkap lengkap dengan LA berlaku bertiga tanda tangan.
async fn berkas_la_lengkap(d: &Dunia, nama: &str, prodi: Uuid) -> Uuid {
    let b = berkas(d, nama, prodi, "la_lengkap").await;
    let m = mahasiswa_id(d, b).await;
    penempatan_la(d, b, m, 3).await;
    b
}

async fn susun(d: &Dunia, sesi: &Sesi, jenis: &str, susulan: bool) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        "/api/gate/paket",
        sesi,
        Some(json!({ "jenis": jenis, "periode_id": d.periode, "susulan": susulan })),
    )
    .await
}

fn id_berkas_paket(j: &Value) -> Vec<String> {
    let mut v: Vec<String> = j["paket"]["berkas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["berkas_id"].as_str().unwrap().to_string())
        .collect();
    v.sort();
    v
}

fn urut(ids: &[Uuid]) -> Vec<String> {
    let mut v: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    v.sort();
    v
}

/// Memajukan paket ke `ditetapkan` lewat SQL (rantai keputusan resmi baru ada di irisan berikutnya).
async fn tetapkan_langsung(d: &Dunia, paket: &str, nomor: &str) {
    let uid: Uuid = sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'rektor@uji.test'")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    for sql in [
        "UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = $2, diajukan_pada = now(), peran_penetap = 'rektor' WHERE id = $1",
        "UPDATE paket_gate SET status = 'direkomendasikan', direkomendasikan_oleh = $2, direkomendasikan_pada = now() WHERE id = $1",
    ] {
        sqlx::query(sql).bind(paket.parse::<Uuid>().unwrap()).bind(uid).execute(&d.pool).await.unwrap();
    }
    sqlx::query(
        "UPDATE paket_gate SET status = 'ditetapkan', nomor_sk = $3, ditetapkan_oleh = $2, ditetapkan_pada = now() WHERE id = $1",
    )
    .bind(paket.parse::<Uuid>().unwrap())
    .bind(uid)
    .bind(nomor)
    .execute(&d.pool)
    .await
    .unwrap();
}

async fn galat_db(
    f: impl std::future::Future<Output = Result<sqlx::postgres::PgQueryResult, sqlx::Error>>,
) -> String {
    f.await
        .expect_err("pagar basis data seharusnya menolak")
        .to_string()
}

// ============================================================ kriteria dan penyusunan

#[sqlx::test]
async fn eligibility_hanya_berkas_eligible_dan_cek_ulang_data_siakad(pool: PgPool) {
    let d = dunia(pool).await;
    let layak = berkas(&d, "layak", d.prodi_f1, "eligible").await;
    let diajukan = berkas(&d, "diajukan", d.prodi_f1, "diajukan").await;
    let draf = berkas(&d, "draf", d.prodi_f1, "draf").await;
    let nonaktif = berkas(&d, "nonaktif", d.prodi_f2, "eligible").await;
    let sudah_lewat = berkas(&d, "lewat", d.prodi_f1, "matching").await;
    // Data SIAKAD berubah sesudah Kaprodi menyetujui: dihitung ulang saat paket disusun.
    sqlx::query("UPDATE mahasiswa_siakad SET status_aktif = false WHERE nim = 'nonaktif'")
        .execute(&d.pool)
        .await
        .unwrap();

    let r = susun(&d, &d.staf, "eligibility", false).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(id_berkas_paket(&j), urut(&[layak]));
    assert_eq!(j["paket"]["status"], "disusun");
    assert_eq!(j["paket"]["jenis"], "eligibility");
    assert_eq!(j["paket"]["susulan"], false);
    assert_eq!(j["paket"]["jumlah_berkas"], 1);
    assert_eq!(j["paket"]["berkas"][0]["status_saat_disusun"], "eligible");
    assert_eq!(j["paket"]["belum_tersedia"].as_array().unwrap().len(), 0);

    // Berkas yang belum memenuhi kriteria dilaporkan dengan alasan; berkas yang sudah lewat gate tidak dinilai.
    let tl = j["tidak_layak"].as_array().unwrap();
    let ids: Vec<String> = tl
        .iter()
        .map(|x| x["berkas_id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(urut(&[diajukan, draf, nonaktif]), {
        let mut v = ids.clone();
        v.sort();
        v
    });
    assert!(!ids.contains(&sudah_lewat.to_string()));
    let alasan_dari = |id: Uuid| -> String {
        tl.iter()
            .find(|x| x["berkas_id"] == id.to_string())
            .unwrap()["alasan"]
            .to_string()
    };
    assert!(
        alasan_dari(diajukan).contains("Diajukan"),
        "{}",
        alasan_dari(diajukan)
    );
    assert!(alasan_dari(draf).contains("Draf"));
    assert!(
        alasan_dari(nonaktif).contains("tidak berstatus aktif"),
        "{}",
        alasan_dari(nonaktif)
    );

    // Riwayat dan jejak audit tercatat dalam transaksi yang sama.
    let paket = j["paket"]["id"].as_str().unwrap();
    let riwayat: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE entitas = 'paket_gate' AND entitas_id = $1::uuid AND dari_status IS NULL AND ke_status = 'disusun' AND aksi = 'susun'",
    )
    .bind(paket)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE entitas = 'paket_gate' AND entitas_id = $1::uuid AND aksi = 'susun_paket_gate'",
    )
    .bind(paket)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((riwayat, audit), (1, 1));
}

#[sqlx::test]
async fn placement_butuh_la_berlaku_bertiga_tanda_tangan(pool: PgPool) {
    let d = dunia(pool).await;
    let lengkap = berkas_la_lengkap(&d, "lengkap", d.prodi_f1).await;
    // LA belum berlaku (baru dua tanda tangan) padahal status berkas sudah LA Lengkap: tidak layak.
    let b2 = berkas(&d, "kurang", d.prodi_f1, "la_lengkap").await;
    let m2 = mahasiswa_id(&d, b2).await;
    penempatan_la(&d, b2, m2, 2).await;
    // Tanpa penempatan sama sekali.
    let b3 = berkas(&d, "tanpa", d.prodi_f1, "la_lengkap").await;
    let ditempatkan = berkas(&d, "ditempatkan", d.prodi_f1, "ditempatkan").await;
    let eligible = berkas(&d, "eligible", d.prodi_f1, "eligible").await;

    let r = susun(&d, &d.kepala, "placement", false).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(id_berkas_paket(&j), urut(&[lengkap]));
    let tl = j["tidak_layak"].as_array().unwrap();
    let alasan = |id: Uuid| {
        tl.iter()
            .find(|x| x["berkas_id"] == id.to_string())
            .unwrap()["alasan"]
            .to_string()
    };
    assert!(
        alasan(b2).contains("tidak ada Learning Agreement yang berlaku"),
        "{}",
        alasan(b2)
    );
    assert!(
        alasan(b3).contains("belum memiliki penempatan aktif"),
        "{}",
        alasan(b3)
    );
    assert!(alasan(ditempatkan).contains("Ditempatkan"));
    assert!(
        tl.iter().all(|x| x["berkas_id"] != eligible.to_string()),
        "berkas Eligible bukan urusan Gate Placement"
    );
    // KRS dan status biaya belum ada datanya: ditampilkan apa adanya, tidak dinilai.
    let belum: Vec<String> = j["paket"]["belum_tersedia"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    assert_eq!(belum.len(), 2);
    assert!(belum[0].contains("KRS") && belum[1].contains("biaya"));
}

#[sqlx::test]
async fn hanya_biro_yang_menyusun_paket(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    for (nama, sesi) in [
        ("mahasiswa", &d.mahasiswa),
        ("kaprodi", &d.kaprodi),
        ("dekan", &d.dekan_f1),
        ("wr", &d.wr),
        ("rektor", &d.rektor),
    ] {
        let r = susun(&d, sesi, "eligibility", false).await;
        assert_eq!(r.status, 403, "{nama}: {:?}", r.json());
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM paket_gate")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "penolakan tidak boleh meninggalkan paket");
    assert_eq!(susun(&d, &d.staf, "eligibility", false).await.status, 200);
}

#[sqlx::test]
async fn berkas_yang_tidak_memenuhi_kriteria_tidak_bisa_masuk_paket(pool: PgPool) {
    let d = dunia(pool).await;
    // Tidak ada satu pun berkas layak: 422 dengan penjelasan, tanpa paket.
    berkas(&d, "diajukan", d.prodi_f1, "diajukan").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    assert_eq!(r.status, 422);
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(
        pesan.contains("diajukan") && pesan.contains("Diajukan"),
        "{pesan}"
    );
    // Periode tanpa berkas sama sekali: 422; periode tidak ada: 404.
    let kosong: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('Kosong', current_date + 500, current_date + 800) RETURNING id",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let r = panggil(
        &d.pool,
        "POST",
        "/api/gate/paket",
        &d.staf,
        Some(json!({ "jenis": "eligibility", "periode_id": kosong })),
    )
    .await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    let r = panggil(
        &d.pool,
        "POST",
        "/api/gate/paket",
        &d.staf,
        Some(json!({ "jenis": "eligibility", "periode_id": Uuid::new_v4() })),
    )
    .await;
    assert_eq!(r.status, 404);
    // Jenis gate yang belum aktif ditolak sebagai isian tidak valid.
    let r = panggil(
        &d.pool,
        "POST",
        "/api/gate/paket",
        &d.staf,
        Some(json!({ "jenis": "completion", "periode_id": d.periode })),
    )
    .await;
    assert_eq!(r.status, 422);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM paket_gate")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);

    // Pagar basis data: berkas yang statusnya tidak sesuai tidak bisa dimasukkan ke paket lewat jalan pintas.
    let layak = berkas(&d, "layak", d.prodi_f1, "eligible").await;
    let salah = berkas(&d, "salah", d.prodi_f1, "terverifikasi").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    assert_eq!(r.status, 200);
    let paket: Uuid = r.json()["paket"]["id"].as_str().unwrap().parse().unwrap();
    let e = galat_db(
        sqlx::query(
            "INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun) VALUES ($1, $2, $3, 'terverifikasi')",
        )
        .bind(paket)
        .bind(salah)
        .bind(d.periode)
        .execute(&d.pool),
    )
    .await;
    assert!(e.contains("tidak memenuhi kriteria gate"), "{e}");
    assert_eq!(id_berkas_paket(&r.json()), urut(&[layak]));
}

#[sqlx::test]
async fn paket_utama_satu_per_gate_dan_periode_susulan_setelah_penetapan(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    assert_eq!(r.status, 200);
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();

    // Paket utama kedua: 409. Susulan sebelum paket utama ditetapkan: 409.
    assert_eq!(susun(&d, &d.kepala, "eligibility", false).await.status, 409);
    let r = susun(&d, &d.staf, "eligibility", true).await;
    assert_eq!(r.status, 409);
    assert!(
        r.json()["pesan"].as_str().unwrap().contains("disusun"),
        "{:?}",
        r.json()
    );
    // Susulan tanpa paket utama sama sekali (gate lain): 409.
    assert_eq!(susun(&d, &d.staf, "placement", true).await.status, 409);

    // Setelah paket utama ditetapkan, susulan hanya memuat berkas baru yang layak, bukan yang sudah di paket utama.
    tetapkan_langsung(&d, &paket, "SK/UJI/1").await;
    let baru = berkas(&d, "baru", d.prodi_f2, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", true).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["paket"]["susulan"], true);
    assert_eq!(id_berkas_paket(&j), urut(&[baru]));
    let tl = j["tidak_layak"].as_array().unwrap();
    let a_alasan =
        tl.iter().find(|x| x["berkas_id"] == a.to_string()).unwrap()["alasan"].to_string();
    assert!(
        a_alasan.contains("sudah berada di paket gate utama"),
        "{a_alasan}"
    );

    // Paket utama baru setelah ada yang ditetapkan tetap ditolak (satu paket utama per gate dan periode).
    assert_eq!(susun(&d, &d.staf, "eligibility", false).await.status, 409);
}

#[sqlx::test]
async fn dua_penyusunan_bersamaan_hanya_satu_yang_berhasil(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    berkas(&d, "b", d.prodi_f2, "eligible").await;
    let (r1, r2) = tokio::join!(
        susun(&d, &d.staf, "eligibility", false),
        susun(&d, &d.kepala, "eligibility", false)
    );
    let mut kode = [r1.status.as_u16(), r2.status.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [200, 409], "{:?} / {:?}", r1.json(), r2.json());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM paket_gate")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let isi: i64 = sqlx::query_scalar("SELECT count(*) FROM paket_gate_berkas")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!((n, isi), (1, 2));
}

// ============================================================ pembacaan dan cakupan

#[sqlx::test]
async fn daftar_dan_rincian_menurut_peran_dan_cakupan_dekan(pool: PgPool) {
    let d = dunia(pool).await;
    let b1 = berkas(&d, "satu", d.prodi_f1, "eligible").await;
    let b2 = berkas(&d, "dua", d.prodi_f2, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();
    // Dua catatan Dekan dari fakultas berbeda (jalur pemberian catatan menyusul; di sini ditulis langsung).
    let uid = |email: &'static str| {
        let pool = d.pool.clone();
        async move {
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM pengguna WHERE email = $1")
                .bind(email)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let staf_id = uid("staf@uji.test").await;
    sqlx::query("UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = $2, diajukan_pada = now(), peran_penetap = 'rektor' WHERE id = $1")
        .bind(paket.parse::<Uuid>().unwrap())
        .bind(staf_id)
        .execute(&d.pool)
        .await
        .unwrap();
    for (email, fak, isi) in [
        ("dekan1@uji.test", "Fak 1", "Catatan F1"),
        ("dekan2@uji.test", "Fak 2", "Catatan F2"),
    ] {
        sqlx::query("INSERT INTO catatan_dekan (paket_id, fakultas, isi, dibuat_oleh) VALUES ($1, $2, $3, $4)")
            .bind(paket.parse::<Uuid>().unwrap())
            .bind(fak)
            .bind(isi)
            .bind(uid(email).await)
            .execute(&d.pool)
            .await
            .unwrap();
    }

    for (nama, sesi) in [
        ("staf", &d.staf),
        ("kepala", &d.kepala),
        ("wr", &d.wr),
        ("rektor", &d.rektor),
        ("dekan1", &d.dekan_f1),
    ] {
        let l = panggil(&d.pool, "GET", "/api/gate/paket", sesi, None).await;
        assert_eq!(l.status, 200, "{nama}");
        assert_eq!(l.json()["paket"].as_array().unwrap().len(), 1, "{nama}");
    }
    for (nama, sesi) in [("mahasiswa", &d.mahasiswa), ("kaprodi", &d.kaprodi)] {
        assert_eq!(
            panggil(&d.pool, "GET", "/api/gate/paket", sesi, None)
                .await
                .status,
            403,
            "{nama}"
        );
        assert_eq!(
            panggil(
                &d.pool,
                "GET",
                &format!("/api/gate/paket/{paket}"),
                sesi,
                None
            )
            .await
            .status,
            403,
            "{nama}"
        );
    }

    let rincian = |sesi: &Sesi| {
        let pool = d.pool.clone();
        let url = format!("/api/gate/paket/{paket}");
        let sesi = Sesi {
            token: sesi.token.clone(),
            csrf: sesi.csrf.clone(),
        };
        async move { panggil(&pool, "GET", &url, &sesi, None).await }
    };
    let semua = rincian(&d.staf).await.json();
    assert_eq!(semua["berkas"].as_array().unwrap().len(), 2);
    assert_eq!(semua["catatan_dekan"].as_array().unwrap().len(), 2);
    assert_eq!(semua["peran_penetap"], "rektor");
    // Dekan hanya melihat berkas dan catatan fakultasnya.
    let f1 = rincian(&d.dekan_f1).await.json();
    let f2 = rincian(&d.dekan_f2).await.json();
    assert_eq!(
        f1["berkas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["berkas_id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [b1.to_string()]
    );
    assert_eq!(
        f2["berkas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["berkas_id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [b2.to_string()]
    );
    assert_eq!(f1["catatan_dekan"][0]["isi"], "Catatan F1");
    assert_eq!(f1["catatan_dekan"].as_array().unwrap().len(), 1);
    assert_eq!(f2["catatan_dekan"][0]["isi"], "Catatan F2");

    // Penyaringan daftar dan paket yang tidak ada.
    let l = panggil(
        &d.pool,
        "GET",
        &format!("/api/gate/paket?jenis=placement&periode_id={}", d.periode),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(l.json()["paket"].as_array().unwrap().len(), 0);
    let l = panggil(
        &d.pool,
        "GET",
        &format!("/api/gate/paket?jenis=eligibility&periode_id={}", d.periode),
        &d.staf,
        None,
    )
    .await;
    assert_eq!(l.json()["paket"].as_array().unwrap().len(), 1);
    assert_eq!(
        panggil(
            &d.pool,
            "GET",
            &format!("/api/gate/paket/{}", Uuid::new_v4()),
            &d.staf,
            None
        )
        .await
        .status,
        404
    );
}

// ============================================================ pagar basis data

#[sqlx::test]
async fn berkas_tidak_bisa_berada_di_dua_paket_aktif_dan_bebas_setelah_dikembalikan(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let utama: Uuid = r.json()["paket"]["id"].as_str().unwrap().parse().unwrap();
    let staf_id: Uuid = sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'staf@uji.test'")
        .fetch_one(&d.pool)
        .await
        .unwrap();

    // Paket kedua (susulan) disusun langsung di basis data: berkas yang sama ditolak, apa pun jalannya.
    let kedua: Uuid = sqlx::query_scalar(
        "INSERT INTO paket_gate (jenis, periode_id, susulan, disusun_oleh) VALUES ('eligibility', $1, true, $2) RETURNING id",
    )
    .bind(d.periode)
    .bind(staf_id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    let masukkan = |paket: Uuid| {
        sqlx::query(
            "INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun) VALUES ($1, $2, $3, 'eligible')",
        )
        .bind(paket)
        .bind(a)
        .bind(d.periode)
        .execute(&d.pool)
    };
    let e = galat_db(masukkan(kedua)).await;
    assert!(e.contains("sudah berada di paket gate"), "{e}");

    // Paket utama dikembalikan: berkas bebas masuk paket lain.
    for sql in [
        "UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = $2, diajukan_pada = now(), peran_penetap = 'rektor' WHERE id = $1",
        "UPDATE paket_gate SET status = 'dikembalikan', dikembalikan_oleh = $2, dikembalikan_pada = now(), alasan_pengembalian = 'Lengkapi data' WHERE id = $1",
    ] {
        sqlx::query(sql).bind(utama).bind(staf_id).execute(&d.pool).await.unwrap();
    }
    masukkan(kedua).await.unwrap();
    // Paket utama baru juga boleh disusun lagi setelah yang lama dikembalikan.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM paket_gate_berkas WHERE berkas_id = $1")
        .bind(a)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 2, "riwayat paket lama tetap tersimpan");
}

#[sqlx::test]
async fn paket_tidak_bisa_diubah_loncat_status_atau_dihapus_dan_catatan_dekan_hanya_tambah(
    pool: PgPool,
) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket: Uuid = r.json()["paket"]["id"].as_str().unwrap().parse().unwrap();
    let staf_id: Uuid = sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'staf@uji.test'")
        .fetch_one(&d.pool)
        .await
        .unwrap();

    // Loncat status dan identitas.
    let e = galat_db(sqlx::query("UPDATE paket_gate SET status = 'ditetapkan', nomor_sk = 'X', ditetapkan_oleh = $2, ditetapkan_pada = now() WHERE id = $1").bind(paket).bind(staf_id).execute(&d.pool)).await;
    assert!(
        e.contains("tidak diizinkan") || e.contains("violates check"),
        "{e}"
    );
    let e = galat_db(
        sqlx::query("UPDATE paket_gate SET jenis = 'placement' WHERE id = $1")
            .bind(paket)
            .execute(&d.pool),
    )
    .await;
    assert!(e.contains("Identitas paket gate"), "{e}");
    // Catatan Dekan belum boleh saat paket masih disusun.
    let tulis_catatan = || {
        sqlx::query("INSERT INTO catatan_dekan (paket_id, fakultas, isi, dibuat_oleh) VALUES ($1, 'Fak 1', 'Catatan', $2)")
            .bind(paket)
            .bind(staf_id)
            .execute(&d.pool)
    };
    let e = galat_db(tulis_catatan()).await;
    assert!(e.contains("Catatan Dekan hanya dapat diberikan"), "{e}");

    sqlx::query("UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = $2, diajukan_pada = now(), peran_penetap = 'rektor' WHERE id = $1")
        .bind(paket)
        .bind(staf_id)
        .execute(&d.pool)
        .await
        .unwrap();
    // Isi paket tidak bisa ditambah setelah diajukan.
    let b = berkas(&d, "b", d.prodi_f1, "eligible").await;
    let e = galat_db(sqlx::query("INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun) VALUES ($1, $2, $3, 'eligible')").bind(paket).bind(b).bind(d.periode).execute(&d.pool)).await;
    assert!(
        e.contains("hanya dapat ditambah saat paket masih disusun"),
        "{e}"
    );
    // Pencoretan baru boleh saat direkomendasikan.
    let e = galat_db(sqlx::query("UPDATE paket_gate_berkas SET dicoret = true, alasan_coret = 'x' WHERE paket_id = $1 AND berkas_id = $2").bind(paket).bind(a).execute(&d.pool)).await;
    assert!(e.contains("Pencoretan hanya dapat dilakukan"), "{e}");

    // Catatan Dekan sekarang boleh, tetapi tidak bisa diubah atau dihapus.
    tulis_catatan().await.unwrap();
    let e = galat_db(sqlx::query("UPDATE catatan_dekan SET isi = 'diubah'").execute(&d.pool)).await;
    assert!(e.contains("hanya menerima INSERT"), "{e}");
    let e = galat_db(sqlx::query("DELETE FROM catatan_dekan").execute(&d.pool)).await;
    assert!(e.contains("hanya menerima INSERT"), "{e}");

    // Sesudah ditetapkan paket beku: tidak bisa diubah, tidak bisa dihapus, isinya tidak bisa dihapus.
    tetapkan_lanjut(&d, paket, staf_id).await;
    let e = galat_db(
        sqlx::query("UPDATE paket_gate SET catatan_biro = 'ubah' WHERE id = $1")
            .bind(paket)
            .execute(&d.pool),
    )
    .await;
    assert!(e.contains("tidak boleh diubah lagi"), "{e}");
    let e = galat_db(
        sqlx::query("DELETE FROM paket_gate WHERE id = $1")
            .bind(paket)
            .execute(&d.pool),
    )
    .await;
    assert!(e.contains("tidak boleh dihapus"), "{e}");
    let e = galat_db(
        sqlx::query("DELETE FROM paket_gate_berkas WHERE paket_id = $1")
            .bind(paket)
            .execute(&d.pool),
    )
    .await;
    assert!(e.contains("tidak boleh dihapus"), "{e}");
    // Nomor SK tidak boleh kembar.
    let lain: Uuid = sqlx::query_scalar("INSERT INTO paket_gate (jenis, periode_id, susulan, disusun_oleh, nomor_sk) VALUES ('placement', $1, false, $2, 'SK/UJI/9') RETURNING id")
        .bind(d.periode)
        .bind(staf_id)
        .fetch_one(&d.pool)
        .await
        .unwrap();
    let e = galat_db(
        sqlx::query("UPDATE paket_gate SET nomor_sk = 'SK/UJI/2' WHERE id = $1")
            .bind(lain)
            .execute(&d.pool),
    )
    .await;
    assert!(e.contains("duplicate key") || e.contains("unique"), "{e}");
}

async fn tetapkan_lanjut(d: &Dunia, paket: Uuid, uid: Uuid) {
    sqlx::query("UPDATE paket_gate SET status = 'direkomendasikan', direkomendasikan_oleh = $2, direkomendasikan_pada = now() WHERE id = $1")
        .bind(paket)
        .bind(uid)
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE paket_gate SET status = 'ditetapkan', nomor_sk = 'SK/UJI/2', ditetapkan_oleh = $2, ditetapkan_pada = now() WHERE id = $1")
        .bind(paket)
        .bind(uid)
        .execute(&d.pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn konfigurasi_penetap_hanya_rektor_atau_wr_akademik(pool: PgPool) {
    let d = dunia(pool).await;
    let baris: Vec<(String, String)> = sqlx::query_as(
        "SELECT jenis_gate::text, peran_penetap::text FROM konfigurasi_gate ORDER BY 1",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        baris,
        [
            ("eligibility".into(), "rektor".into()),
            ("placement".into(), "rektor".into())
        ]
    );
    sqlx::query(
        "UPDATE konfigurasi_gate SET peran_penetap = 'wr_akademik' WHERE jenis_gate = 'placement'",
    )
    .execute(&d.pool)
    .await
    .unwrap();
    let e = galat_db(
        sqlx::query(
            "UPDATE konfigurasi_gate SET peran_penetap = 'kaprodi' WHERE jenis_gate = 'placement'",
        )
        .execute(&d.pool),
    )
    .await;
    assert!(e.contains("violates check"), "{e}");
}

// ============================================================ irisan B: rantai keputusan

async fn aksi_paket(d: &Dunia, sesi: &Sesi, paket: &str, isi: Value) -> common::Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/gate/paket/{paket}/aksi"),
        sesi,
        Some(isi),
    )
    .await
}

async fn aksi_sederhana(d: &Dunia, sesi: &Sesi, paket: &str, aksi: &str) -> common::Respons {
    aksi_paket(d, sesi, paket, json!({ "aksi": aksi })).await
}

async fn status_berkas(d: &Dunia, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn status_paket(d: &Dunia, paket: &str) -> (String, Option<String>) {
    sqlx::query_as("SELECT status::text, nomor_sk FROM paket_gate WHERE id = $1::uuid")
        .bind(paket)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

/// Paket baru sampai `ajukan` (dan `rekomendasikan` bila `sampai_rekomendasi`), lewat API sungguhan.
async fn paket_siap(d: &Dunia, jenis: &str, sampai_rekomendasi: bool) -> String {
    let r = susun(d, &d.staf, jenis, false).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();
    let r = aksi_sederhana(d, &d.staf, &paket, "ajukan").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    if sampai_rekomendasi {
        let r = aksi_sederhana(d, &d.wr, &paket, "rekomendasikan").await;
        assert_eq!(r.status, 200, "{:?}", r.json());
    }
    paket
}

fn kode(r: &common::Respons) -> u16 {
    r.status.as_u16()
}

fn salin(s: &Sesi) -> Sesi {
    Sesi {
        token: s.token.clone(),
        csrf: s.csrf.clone(),
    }
}

#[sqlx::test]
async fn rantai_eligibility_penuh_memindahkan_status_semua_berkas_sekaligus(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let b = berkas(&d, "b", d.prodi_f2, "eligible").await;
    let c = berkas(&d, "c", d.prodi_f1, "eligible").await;

    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();
    let r = aksi_sederhana(&d, &d.kepala, &paket, "ajukan").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "diajukan");
    assert_eq!(
        r.json()["peran_penetap"],
        "rektor",
        "penetap dibekukan saat diajukan"
    );

    // Dekan memberi catatan (bukan persetujuan): status paket tidak berubah.
    for (sesi, isi) in [(&d.dekan_f1, "F1 siap"), (&d.dekan_f2, "F2 siap")] {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/gate/paket/{paket}/catatan"),
            sesi,
            Some(json!({ "isi": isi })),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json());
        assert_eq!(r.json()["status"], "diajukan");
    }
    let r = aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "direkomendasikan");
    assert_eq!(r.json()["catatan_dekan"].as_array().unwrap().len(), 2);

    let r = aksi_paket(
        &d,
        &d.rektor,
        &paket,
        json!({ "aksi": "tetapkan", "coret": [{ "berkas_id": c, "alasan": "Dokumen pendukung belum lengkap" }] }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["status"], "ditetapkan");
    let tahun: String =
        sqlx::query_scalar("SELECT to_char(now() AT TIME ZONE 'Asia/Jakarta', 'YYYY')")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    assert_eq!(j["nomor_sk"], format!("SK/GATE-ELIG/{tahun}/0001"));

    // Status semua berkas berpindah sekaligus: yang lolos ke Matching, yang dicoret ke Tidak Lolos dengan alasan.
    assert_eq!(status_berkas(&d, a).await, "matching");
    assert_eq!(status_berkas(&d, b).await, "matching");
    assert_eq!(status_berkas(&d, c).await, "tidak_lolos");
    let berkas_paket = j["berkas"].as_array().unwrap();
    let kini = |id: Uuid| {
        berkas_paket
            .iter()
            .find(|x| x["berkas_id"] == id.to_string())
            .unwrap()
            .clone()
    };
    assert_eq!(kini(c)["dicoret"], true);
    assert_eq!(kini(c)["alasan_coret"], "Dokumen pendukung belum lengkap");
    assert_eq!(kini(a)["dicoret"], false);

    // Pelaku, peran, dan waktu dari sesi dan server; riwayat berkas memuat alasan coret.
    let rektor_id: Uuid =
        sqlx::query_scalar("SELECT id FROM pengguna WHERE email = 'rektor@uji.test'")
            .fetch_one(&d.pool)
            .await
            .unwrap();
    let (oleh, waktu_ada): (Uuid, bool) = sqlx::query_as(
        "SELECT ditetapkan_oleh, ditetapkan_pada IS NOT NULL FROM paket_gate WHERE id = $1::uuid",
    )
    .bind(&paket)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!((oleh, waktu_ada), (rektor_id, true));
    let lolos: (String, Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT ke_status, pelaku_id, peran::text FROM riwayat_status
         WHERE entitas = 'berkas_immersion' AND entitas_id = $1 AND aksi = 'tetapkan_gate'",
    )
    .bind(a)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        lolos,
        ("matching".into(), Some(rektor_id), Some("rektor".into()))
    );
    let dicoret: (String, Option<String>) = sqlx::query_as(
        "SELECT ke_status, alasan FROM riwayat_status
         WHERE entitas = 'berkas_immersion' AND entitas_id = $1 AND aksi = 'coret_gate'",
    )
    .bind(c)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        dicoret,
        (
            "tidak_lolos".into(),
            Some("Dokumen pendukung belum lengkap".into())
        )
    );
    let langkah: Vec<String> =
        sqlx::query_scalar("SELECT aksi FROM riwayat_status WHERE entitas = 'paket_gate' AND entitas_id = $1::uuid ORDER BY id")
            .bind(&paket)
            .fetch_all(&d.pool)
            .await
            .unwrap();
    assert_eq!(langkah, ["susun", "ajukan", "rekomendasikan", "tetapkan"]);
}

#[sqlx::test]
async fn aksi_paket_peran_urutan_dan_isian_dijaga_server(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();

    // Peran di luar gate: 403 untuk aksi apa pun.
    for (nama, sesi) in [
        ("mahasiswa", &d.mahasiswa),
        ("kaprodi", &d.kaprodi),
        ("dekan", &d.dekan_f1),
    ] {
        assert_eq!(
            kode(&aksi_sederhana(&d, sesi, &paket, "ajukan").await),
            403,
            "{nama}"
        );
    }
    // Urutan salah dari `disusun`: 409.
    for (nama, sesi, aksi) in [
        ("wr", &d.wr, "rekomendasikan"),
        ("rektor", &d.rektor, "tetapkan"),
        ("wr", &d.wr, "kembalikan"),
    ] {
        assert_eq!(
            kode(&aksi_sederhana(&d, sesi, &paket, aksi).await),
            409,
            "{nama} {aksi}"
        );
    }
    // Peran salah pada status yang sah: hanya Biro yang mengajukan.
    for (nama, sesi) in [("wr", &d.wr), ("rektor", &d.rektor)] {
        assert_eq!(
            kode(&aksi_sederhana(&d, sesi, &paket, "ajukan").await),
            403,
            "{nama}"
        );
    }
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.staf, &paket, "ajukan").await),
        200
    );
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.kepala, &paket, "ajukan").await),
        409,
        "ajukan dua kali"
    );

    // Saat diajukan: hanya WR yang merekomendasikan atau mengembalikan; penetapan belum boleh.
    for (nama, sesi, aksi) in [
        ("staf", &d.staf, "rekomendasikan"),
        ("rektor", &d.rektor, "rekomendasikan"),
        ("rektor", &d.rektor, "kembalikan"),
    ] {
        assert_eq!(
            kode(&aksi_paket(&d, sesi, &paket, json!({ "aksi": aksi, "alasan": "x" })).await),
            403,
            "{nama} {aksi}"
        );
    }
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await),
        409,
        "belum direkomendasikan"
    );
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket, "tetapkan").await),
        409,
        "WR bukan penetap, dan belum direkomendasikan"
    );
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await),
        200
    );

    // Saat direkomendasikan: hanya penetap yang menetapkan atau mengembalikan.
    for (nama, sesi) in [("wr", &d.wr), ("staf", &d.staf), ("kepala", &d.kepala)] {
        assert_eq!(
            kode(&aksi_sederhana(&d, sesi, &paket, "tetapkan").await),
            403,
            "{nama} tetapkan"
        );
        assert_eq!(
            kode(
                &aksi_paket(
                    &d,
                    sesi,
                    &paket,
                    json!({ "aksi": "kembalikan", "alasan": "x" })
                )
                .await
            ),
            403,
            "{nama} kembalikan"
        );
    }
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await),
        409,
        "rekomendasi dua kali"
    );

    // Isian: status dari klien dan field asing ditolak; coret hanya untuk tetapkan; alasan wajib saat kembalikan.
    for isi in [
        json!({ "aksi": "tetapkan", "status": "ditetapkan" }),
        json!({ "aksi": "tetapkan", "nomor_sk": "SK/X/1" }),
        json!({ "aksi": "ditetapkan" }),
        json!({ "aksi": "kembalikan", "alasan": "   " }),
        json!({ "aksi": "kembalikan", "alasan": "x", "coret": [] }),
    ] {
        assert_eq!(
            kode(&aksi_paket(&d, &d.rektor, &paket, isi.clone()).await),
            422,
            "{isi}"
        );
    }
    assert_eq!(
        status_paket(&d, &paket).await,
        ("direkomendasikan".into(), None),
        "penolakan tidak mengubah apa pun"
    );

    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await),
        200
    );
    // Sesudah ditetapkan semua aksi ditolak 409, termasuk oleh pemilik langkah.
    for (sesi, aksi) in [
        (&d.staf, "ajukan"),
        (&d.wr, "rekomendasikan"),
        (&d.rektor, "tetapkan"),
        (&d.rektor, "kembalikan"),
    ] {
        assert_eq!(
            kode(&aksi_paket(&d, sesi, &paket, json!({ "aksi": aksi, "alasan": "x" })).await),
            409,
            "{aksi}"
        );
    }
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.staf, &Uuid::new_v4().to_string(), "ajukan").await),
        404
    );
}

#[sqlx::test]
async fn aksi_gate_per_berkas_tetap_tidak_tersedia_lewat_pintu_berkas(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    for aksi in ["tetapkan_gate", "coret_gate"] {
        let r = panggil(
            &d.pool,
            "POST",
            &format!("/api/berkas/{a}/aksi"),
            &d.rektor,
            Some(json!({ "aksi": aksi, "alasan": "x" })),
        )
        .await;
        assert_eq!(r.status, 409, "{aksi}: {:?}", r.json());
    }
    assert_eq!(status_berkas(&d, a).await, "eligible");
}

#[sqlx::test]
async fn orang_yang_sama_tidak_bisa_menyusun_lalu_menetapkan(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    // Satu orang memegang peran Biro dan Rektor sekaligus.
    let (_, ganda) = pengguna_dengan_sesi(
        &d.pool,
        "ganda@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None), ("rektor", None, None)],
    )
    .await;
    let r = susun(&d, &ganda, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();
    assert_eq!(
        kode(&aksi_sederhana(&d, &ganda, &paket, "ajukan").await),
        200
    );
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await),
        200
    );
    let r = aksi_sederhana(&d, &ganda, &paket, "tetapkan").await;
    assert_eq!(r.status, 403, "{:?}", r.json());
    assert!(r.json()["pesan"].as_str().unwrap().contains("terlibat"));
    assert_eq!(status_paket(&d, &paket).await.0, "direkomendasikan");
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await),
        200
    );
}

#[sqlx::test]
async fn catatan_dekan_hanya_dekan_fakultasnya_dan_hanya_saat_menunggu_keputusan(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await; // hanya fakultas 1
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();
    let url = format!("/api/gate/paket/{paket}/catatan");
    let catat = |sesi: &Sesi, isi: &str| {
        let pool = d.pool.clone();
        let url = url.clone();
        let sesi = salin(sesi);
        let isi = isi.to_string();
        async move { panggil(&pool, "POST", &url, &sesi, Some(json!({ "isi": isi }))).await }
    };
    // Belum diajukan: 409. Peran lain: 403.
    assert_eq!(kode(&catat(&d.dekan_f1, "Catatan").await), 409);
    aksi_sederhana(&d, &d.staf, &paket, "ajukan").await;
    for (nama, sesi) in [
        ("staf", &d.staf),
        ("wr", &d.wr),
        ("rektor", &d.rektor),
        ("kaprodi", &d.kaprodi),
    ] {
        assert_eq!(kode(&catat(sesi, "Catatan").await), 403, "{nama}");
    }
    // Dekan fakultas lain tanpa berkas di paket: di luar cakupan, 403.
    assert_eq!(kode(&catat(&d.dekan_f2, "Catatan").await), 403);
    // Isi kosong: 422. Dekan fakultasnya: 200, dan catatan itu tidak mengubah status paket.
    assert_eq!(kode(&catat(&d.dekan_f1, "   ").await), 422);
    let r = catat(&d.dekan_f1, "Setuju dengan daftar fakultas ini").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "diajukan");
    assert_eq!(r.json()["catatan_dekan"][0]["fakultas"], "Fak 1");
    // Setelah diputuskan: 409.
    aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await;
    aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await;
    assert_eq!(kode(&catat(&d.dekan_f1, "Terlambat").await), 409);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'catatan_dekan_paket_gate'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
}

#[sqlx::test]
async fn kriteria_dinilai_ulang_saat_penetapan_dan_kegagalan_membatalkan_semuanya(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let b = berkas(&d, "b", d.prodi_f1, "eligible").await;
    let paket = paket_siap(&d, "eligibility", true).await;
    // Data SIAKAD berubah sesudah paket direkomendasikan.
    sqlx::query("UPDATE mahasiswa_siakad SET status_aktif = false WHERE nim = 'b'")
        .execute(&d.pool)
        .await
        .unwrap();

    let r = aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await;
    assert_eq!(r.status, 422, "{:?}", r.json());
    let pesan = r.json()["pesan"].as_str().unwrap().to_string();
    assert!(
        pesan.contains("b:")
            && pesan.contains("tidak berstatus aktif")
            && pesan.contains("Coret nama tersebut"),
        "{pesan}"
    );
    // Tidak ada yang setengah jadi.
    assert_eq!(
        status_paket(&d, &paket).await,
        ("direkomendasikan".into(), None)
    );
    assert_eq!(
        (status_berkas(&d, a).await, status_berkas(&d, b).await),
        ("eligible".into(), "eligible".into())
    );
    let riwayat: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM riwayat_status WHERE aksi IN ('tetapkan_gate', 'coret_gate', 'tetapkan')",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(riwayat, 0);

    // Daftar coret yang tidak valid: bukan anggota, ganda, tanpa alasan.
    let asing = Uuid::new_v4();
    for coret in [
        json!([{ "berkas_id": asing, "alasan": "x" }]),
        json!([{ "berkas_id": b, "alasan": "x" }, { "berkas_id": b, "alasan": "y" }]),
        json!([{ "berkas_id": b, "alasan": "  " }]),
    ] {
        let r = aksi_paket(
            &d,
            &d.rektor,
            &paket,
            json!({ "aksi": "tetapkan", "coret": coret }),
        )
        .await;
        assert_eq!(r.status, 422, "{coret}: {:?}", r.json());
    }
    assert_eq!(status_paket(&d, &paket).await.0, "direkomendasikan");

    // Setelah nama itu dicoret, penetapan berhasil untuk sisanya.
    let r = aksi_paket(
        &d,
        &d.rektor,
        &paket,
        json!({ "aksi": "tetapkan", "coret": [{ "berkas_id": b, "alasan": "Tidak aktif di SIAKAD" }] }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(
        (status_berkas(&d, a).await, status_berkas(&d, b).await),
        ("matching".into(), "tidak_lolos".into())
    );
}

#[sqlx::test]
async fn penetap_dapat_didelegasikan_ke_wr_akademik_dan_dibekukan_saat_diajukan(pool: PgPool) {
    let d = dunia(pool).await;
    let ubah = |sesi: &Sesi, jenis: &str, peran: &str| {
        let pool = d.pool.clone();
        let sesi = salin(sesi);
        let (jenis, peran) = (jenis.to_string(), peran.to_string());
        async move {
            panggil(
                &pool,
                "PUT",
                &format!("/api/gate/konfigurasi/{jenis}"),
                &sesi,
                Some(json!({ "peran_penetap": peran })),
            )
            .await
        }
    };
    // Hanya Rektor yang mengubah; peran lain, termasuk WR yang diuntungkan, ditolak.
    for (nama, sesi) in [
        ("staf", &d.staf),
        ("kepala", &d.kepala),
        ("wr", &d.wr),
        ("dekan", &d.dekan_f1),
    ] {
        assert_eq!(
            kode(&ubah(sesi, "placement", "wr_akademik").await),
            403,
            "{nama}"
        );
    }
    assert_eq!(
        kode(&ubah(&d.rektor, "placement", "kaprodi").await),
        422,
        "penetap tidak dikenal"
    );
    assert_eq!(
        kode(&ubah(&d.rektor, "completion", "wr_akademik").await),
        400,
        "jenis gate yang belum aktif"
    );

    // Eligibility diajukan lebih dulu (penetap Rektor), lalu konfigurasinya diubah.
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let paket_elig = paket_siap(&d, "eligibility", true).await;
    let r = ubah(&d.rektor, "eligibility", "wr_akademik").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    // Paket yang sudah diajukan tetap memakai penetap yang dibekukan: WR belum berwenang atasnya.
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket_elig, "tetapkan").await),
        403
    );
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &paket_elig, "tetapkan").await),
        200
    );
    assert_eq!(status_berkas(&d, a).await, "matching");

    // Placement didelegasikan ke WR: paket langsung dari diajukan ke WR, tanpa langkah rekomendasi.
    assert_eq!(
        kode(&ubah(&d.rektor, "placement", "wr_akademik").await),
        200
    );
    let p1 = berkas_la_lengkap(&d, "p1", d.prodi_f1).await;
    let paket = paket_siap(&d, "placement", false).await;
    let det = panggil(
        &d.pool,
        "GET",
        &format!("/api/gate/paket/{paket}"),
        &d.staf,
        None,
    )
    .await
    .json();
    assert_eq!(det["peran_penetap"], "wr_akademik");
    let r = aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await),
        403,
        "Rektor bukan penetap gate ini lagi"
    );
    // Konfigurasi dikembalikan ke Rektor sesudah paket diajukan: paket tetap milik WR.
    assert_eq!(kode(&ubah(&d.rektor, "placement", "rektor").await), 200);
    let r = aksi_sederhana(&d, &d.wr, &paket, "tetapkan").await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(status_berkas(&d, p1).await, "berjalan");
    let peran: Option<String> = sqlx::query_scalar(
        "SELECT peran::text FROM riwayat_status
         WHERE entitas = 'berkas_immersion' AND entitas_id = $1 AND aksi = 'tetapkan_gate'",
    )
    .bind(p1)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        peran.as_deref(),
        Some("wr_akademik"),
        "riwayat mencatat peran yang sebenarnya dipakai"
    );

    // Perubahan konfigurasi tercatat di audit dengan nilai lama dan baru.
    let (lama, baru): (Value, Value) = sqlx::query_as(
        "SELECT nilai_lama, nilai_baru FROM jejak_audit WHERE aksi = 'ubah_konfigurasi_gate' ORDER BY id LIMIT 1",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(lama["peran_penetap"], "rektor");
    assert_eq!(baru["peran_penetap"], "wr_akademik");
    let r = panggil(&d.pool, "GET", "/api/gate/konfigurasi", &d.dekan_f1, None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["konfigurasi"].as_array().unwrap().len(), 2);
    assert_eq!(
        kode(&panggil(&d.pool, "GET", "/api/gate/konfigurasi", &d.mahasiswa, None).await),
        403
    );
}

#[sqlx::test]
async fn placement_yang_dicoret_tetap_di_tahap_4_dan_masuk_paket_susulan(pool: PgPool) {
    let d = dunia(pool).await;
    let p1 = berkas_la_lengkap(&d, "p1", d.prodi_f1).await;
    let p2 = berkas_la_lengkap(&d, "p2", d.prodi_f1).await;
    let paket = paket_siap(&d, "placement", true).await;
    let r = aksi_paket(
        &d,
        &d.rektor,
        &paket,
        json!({ "aksi": "tetapkan", "coret": [{ "berkas_id": p2, "alasan": "KRS belum terpasang" }] }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(
        r.json()["nomor_sk"].as_str().unwrap().split('/').nth(1),
        Some("GATE-PLCM")
    );
    assert_eq!(status_berkas(&d, p1).await, "berjalan");
    assert_eq!(
        status_berkas(&d, p2).await,
        "la_lengkap",
        "berkas yang dicoret tetap di Tahap 4"
    );

    let r = susun(&d, &d.staf, "placement", true).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(
        id_berkas_paket(&r.json()),
        urut(&[p2]),
        "berkas yang dicoret ikut paket susulan"
    );
}

#[sqlx::test]
async fn nomor_sk_berurutan_per_jenis_dan_tahun(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    let p1 = paket_siap(&d, "eligibility", true).await;
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &p1, "tetapkan").await),
        200
    );
    berkas(&d, "b", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", true).await;
    let p2 = r.json()["paket"]["id"].as_str().unwrap().to_string();
    aksi_sederhana(&d, &d.staf, &p2, "ajukan").await;
    aksi_sederhana(&d, &d.wr, &p2, "rekomendasikan").await;
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &p2, "tetapkan").await),
        200
    );
    berkas_la_lengkap(&d, "c", d.prodi_f1).await;
    let p3 = paket_siap(&d, "placement", true).await;
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.rektor, &p3, "tetapkan").await),
        200
    );
    let nomor: Vec<String> = sqlx::query_scalar(
        "SELECT nomor_sk FROM paket_gate WHERE nomor_sk IS NOT NULL ORDER BY nomor_sk",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    let akhiran: Vec<&str> = nomor
        .iter()
        .map(|n| n.rsplit_once('/').unwrap().1)
        .collect();
    assert_eq!(akhiran, ["0001", "0002", "0001"]);
    assert!(
        nomor[0].contains("GATE-ELIG")
            && nomor[1].contains("GATE-ELIG")
            && nomor[2].contains("GATE-PLCM")
    );
}

#[sqlx::test]
async fn paket_dikembalikan_dengan_alasan_membebaskan_berkas_untuk_paket_baru(pool: PgPool) {
    let d = dunia(pool).await;
    let a = berkas(&d, "a", d.prodi_f1, "eligible").await;
    let paket = paket_siap(&d, "eligibility", false).await;
    // WR mengembalikan saat diajukan: alasan wajib dan tercatat.
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.wr, &paket, "kembalikan").await),
        422
    );
    let r = aksi_paket(
        &d,
        &d.wr,
        &paket,
        json!({ "aksi": "kembalikan", "alasan": "Lengkapi lampiran Dekan" }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(status_paket(&d, &paket).await.0, "dikembalikan");
    let alasan: Option<String> = sqlx::query_scalar(
        "SELECT alasan FROM riwayat_status WHERE entitas = 'paket_gate' AND entitas_id = $1::uuid AND aksi = 'kembalikan'",
    )
    .bind(&paket)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(alasan.as_deref(), Some("Lengkapi lampiran Dekan"));
    assert_eq!(
        status_berkas(&d, a).await,
        "eligible",
        "mengembalikan paket tidak mengubah status berkas"
    );
    // Paket yang dikembalikan tidak bisa dilanjutkan; Biro menyusun paket baru, dan berkasnya bebas.
    assert_eq!(
        kode(&aksi_sederhana(&d, &d.staf, &paket, "ajukan").await),
        409
    );
    let paket2 = paket_siap(&d, "eligibility", true).await;
    // Penetap juga dapat mengembalikan saat direkomendasikan.
    let r = aksi_paket(
        &d,
        &d.rektor,
        &paket2,
        json!({ "aksi": "kembalikan", "alasan": "Tunggu keputusan Senat" }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(status_paket(&d, &paket2).await.0, "dikembalikan");
}

// ============================================================ irisan C: SK PDF

async fn unduh_sk(d: &Dunia, sesi: &Sesi, paket: &str) -> common::Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/gate/paket/{paket}/sk.pdf"),
        sesi,
        None,
    )
    .await
}

fn mengandung(isi: &[u8], cari: &[u8]) -> bool {
    isi.windows(cari.len()).any(|w| w == cari)
}

/// Semua teks yang tampil di PDF: operand string tiap perintah `Tj`, dilepas dari tanda lolos dan digabung dengan
/// spasi (baris yang dipotong menjadi satu kalimat lagi). Bita dibaca sebagai Latin-1/WinAnsi.
fn teks_pdf(pdf: &[u8]) -> String {
    let mut hasil: Vec<String> = Vec::new();
    for baris in pdf.split(|b| *b == b'\n') {
        // Teks dengan bita di luar ASCII ditulis sebagai string heksadesimal `<52656e e9...> Tj`.
        if let Some(hex) = baris
            .strip_suffix(b"> Tj")
            .and_then(|b| b.strip_prefix(b"<"))
        {
            let teks: String = hex
                .chunks(2)
                .filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
                .map(char::from)
                .collect();
            hasil.push(teks);
            continue;
        }
        let Some(isi) = baris.strip_suffix(b") Tj") else {
            continue;
        };
        let Some(awal) = isi.iter().position(|b| *b == b'(') else {
            continue;
        };
        let mut teks = String::new();
        let mut i = awal + 1;
        while i < isi.len() {
            if isi[i] == b'\\' && i + 1 < isi.len() {
                // Bita di luar ASCII ditulis sebagai \ddd (oktal); lainnya (\\, \(, \)) hanya dilepas tanda lolosnya.
                if i + 3 < isi.len() && isi[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c))
                {
                    let nilai = isi[i + 1..i + 4]
                        .iter()
                        .fold(0_u32, |a, c| a * 8 + u32::from(c - b'0'));
                    teks.push(char::from_u32(nilai).unwrap_or('?'));
                    i += 4;
                    continue;
                }
                i += 1;
            }
            teks.push(char::from(isi[i]));
            i += 1;
        }
        hasil.push(teks);
    }
    hasil.join(" ")
}

fn hitung(isi: &[u8], cari: &[u8]) -> usize {
    isi.windows(cari.len()).filter(|w| *w == cari).count()
}

/// Struktur PDF yang benar: penanda awal dan akhir, `startxref` menunjuk tabel `xref`, dan tiap offset objek
/// menunjuk objek bernomor itu. Mengembalikan jumlah halaman.
fn periksa_struktur(pdf: &[u8]) -> usize {
    assert!(pdf.starts_with(b"%PDF-"), "tanpa penanda awal");
    let akhir = String::from_utf8_lossy(&pdf[pdf.len().saturating_sub(64)..]).to_string();
    assert!(akhir.trim_end().ends_with("%%EOF"), "tanpa penanda akhir");
    // Offset berupa bita, jadi hanya bagian ASCII (tabel xref dan sesudahnya) yang diubah menjadi teks.
    let sx = pdf
        .windows(9)
        .rposition(|w| w == b"startxref")
        .expect("startxref");
    let sesudah = String::from_utf8_lossy(&pdf[sx + 9..]).to_string();
    let offset: usize = sesudah
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        pdf[offset..].starts_with(b"xref"),
        "startxref tidak menunjuk tabel xref"
    );
    let tabel = String::from_utf8_lossy(&pdf[offset..sx]).to_string();
    let mut baris = tabel.lines().skip(1);
    let kepala: Vec<&str> = baris.next().unwrap().split_whitespace().collect();
    assert_eq!(kepala[0], "0");
    let jumlah: usize = kepala[1].parse().unwrap();
    let entri: Vec<&str> = baris
        .filter(|l| {
            let k: Vec<&str> = l.split_whitespace().collect();
            k.len() == 3 && k[0].len() == 10 && (k[2] == "n" || k[2] == "f")
        })
        .collect();
    assert_eq!(entri.len(), jumlah, "jumlah entri xref");
    for (nomor, e) in entri.iter().enumerate().skip(1) {
        let kolom: Vec<&str> = e.split_whitespace().collect();
        if kolom[2] != "n" {
            continue; // objek bebas
        }
        let o: usize = kolom[0].parse().unwrap();
        let awal = format!("{nomor} 0 obj");
        assert!(
            pdf[o..].starts_with(awal.as_bytes()),
            "offset objek {nomor} salah"
        );
    }
    // Objek halaman memakai "/Type /Page" diikuti baris baru; "/Type /Pages" adalah pohon halaman.
    hitung(
        pdf,
        b"/Type /Page
",
    )
}

#[sqlx::test]
async fn sk_hanya_untuk_paket_ditetapkan_dan_peran_berwenang(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "a", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", false).await;
    let paket = r.json()["paket"]["id"].as_str().unwrap().to_string();

    // Belum ditetapkan di tiap tahap: 409 dengan penjelasan.
    assert_eq!(kode(&unduh_sk(&d, &d.staf, &paket).await), 409, "disusun");
    aksi_sederhana(&d, &d.staf, &paket, "ajukan").await;
    assert_eq!(
        kode(&unduh_sk(&d, &d.rektor, &paket).await),
        409,
        "diajukan"
    );
    aksi_sederhana(&d, &d.wr, &paket, "rekomendasikan").await;
    let r = unduh_sk(&d, &d.rektor, &paket).await;
    assert_eq!(r.status, 409, "direkomendasikan");
    assert!(r.json()["pesan"]
        .as_str()
        .unwrap()
        .contains("setelah paket ditetapkan"));
    aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await;

    for (nama, sesi) in [
        ("staf", &d.staf),
        ("kepala", &d.kepala),
        ("wr", &d.wr),
        ("rektor", &d.rektor),
    ] {
        assert_eq!(kode(&unduh_sk(&d, sesi, &paket).await), 200, "{nama}");
    }
    for (nama, sesi) in [
        ("dekan", &d.dekan_f1),
        ("kaprodi", &d.kaprodi),
        ("mahasiswa", &d.mahasiswa),
    ] {
        assert_eq!(kode(&unduh_sk(&d, sesi, &paket).await), 403, "{nama}");
    }
    assert_eq!(
        kode(&unduh_sk(&d, &d.staf, &Uuid::new_v4().to_string()).await),
        404
    );

    // Paket yang dikembalikan tidak pernah punya SK.
    berkas(&d, "b", d.prodi_f1, "eligible").await;
    let r = susun(&d, &d.staf, "eligibility", true).await;
    let p2 = r.json()["paket"]["id"].as_str().unwrap().to_string();
    aksi_sederhana(&d, &d.staf, &p2, "ajukan").await;
    aksi_paket(
        &d,
        &d.wr,
        &p2,
        json!({ "aksi": "kembalikan", "alasan": "Tunda" }),
    )
    .await;
    assert_eq!(kode(&unduh_sk(&d, &d.staf, &p2).await), 409, "dikembalikan");
}

#[sqlx::test]
async fn sk_memuat_keputusan_yang_tercatat_dengan_struktur_pdf_yang_benar(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "lolos satu", d.prodi_f1, "eligible").await;
    berkas(&d, "lolos dua", d.prodi_f2, "eligible").await;
    let dicoret = berkas(&d, "dicoret tiga", d.prodi_f1, "eligible").await;
    let paket = paket_siap(&d, "eligibility", true).await;
    panggil(
        &d.pool,
        "POST",
        &format!("/api/gate/paket/{paket}/catatan"),
        &d.dekan_f1,
        Some(json!({ "isi": "Fakultas 1 siap" })),
    )
    .await;
    let r = aksi_paket(
        &d,
        &d.rektor,
        &paket,
        json!({ "aksi": "tetapkan", "coret": [{ "berkas_id": dicoret, "alasan": "Dokumen pendukung belum lengkap" }] }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let nomor = r.json()["nomor_sk"].as_str().unwrap().to_string();

    let r = unduh_sk(&d, &d.staf, &paket).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type"), Some("application/pdf"));
    assert_eq!(r.header("cache-control"), Some("no-store"));
    let nama_berkas = nomor.replace('/', "-");
    assert_eq!(
        r.header("content-disposition"),
        Some(format!("attachment; filename=\"{nama_berkas}.pdf\"").as_str())
    );
    assert_eq!(periksa_struktur(&r.body), 1);

    let teks = teks_pdf(&r.body);
    for harus in [
        nomor.as_str(),
        "SURAT KEPUTUSAN REKTOR",
        "PENETAPAN GATE ELIGIBILITY PROGRAM IMMERSION PERIODE P",
        "2 berkas dinyatakan lolos Gate Eligibility",
        "Matching dan Penempatan (Tahap 4)",
        "1 berkas dicoret dan dinyatakan tidak lolos",
        "lolos satu",
        "lolos dua",
        "dicoret tiga",
        "Alasan: Dokumen pendukung belum lengkap",
        "Fak 1 (dekan1@uji.test): Fakultas 1 siap",
        "Ditetapkan secara elektronik pada",
        "oleh rektor@uji.test, Rektor.",
        "Disusun oleh staf@uji.test; diajukan oleh staf@uji.test; direkomendasikan oleh wr@uji.test",
    ] {
        assert!(teks.contains(harus), "SK tidak memuat: {harus}");
    }
    // Tanggal dokumen dari waktu penetapan, bukan jam unduh: dua unduhan menghasilkan byte yang sama.
    let lagi = unduh_sk(&d, &d.kepala, &paket).await;
    assert_eq!(lagi.body, r.body, "keluaran harus deterministik");

    // Setiap unduhan tercatat dengan pelaku dan peran.
    let audit: Vec<(Option<String>, Value)> = sqlx::query_as(
        "SELECT peran::text, nilai_baru FROM jejak_audit WHERE aksi = 'unduh_sk_gate' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[0].0.as_deref(), Some("staf_biro_immersion"));
    assert_eq!(audit[1].0.as_deref(), Some("kepala_biro_immersion"));
    assert_eq!(audit[0].1["nomor_sk"], nomor);
}

#[sqlx::test]
async fn sk_placement_menurut_penetap_dan_status_susulan(pool: PgPool) {
    let d = dunia(pool).await;
    panggil(
        &d.pool,
        "PUT",
        "/api/gate/konfigurasi/placement",
        &d.rektor,
        Some(json!({ "peran_penetap": "wr_akademik" })),
    )
    .await;
    berkas_la_lengkap(&d, "tempat satu", d.prodi_f1).await;
    let dicoret = berkas_la_lengkap(&d, "tempat dua", d.prodi_f1).await;
    let paket = paket_siap(&d, "placement", false).await;
    let r = aksi_paket(
        &d,
        &d.wr,
        &paket,
        json!({ "aksi": "tetapkan", "coret": [{ "berkas_id": dicoret, "alasan": "KRS belum terpasang" }] }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let sk = unduh_sk(&d, &d.rektor, &paket).await;
    assert_eq!(sk.status, 200);
    periksa_struktur(&sk.body);
    let teks = teks_pdf(&sk.body);
    for harus in [
        "SURAT KEPUTUSAN WAKIL REKTOR AKADEMIK",
        "PENETAPAN GATE PLACEMENT",
        "Pelaksanaan (Tahap 5)",
        "tetap berada di Tahap 4",
        "paket susulan",
        "oleh wr@uji.test, Wakil Rektor Akademik.",
    ] {
        assert!(teks.contains(harus), "SK tidak memuat: {harus}");
    }
    assert!(
        !teks.contains("dinyatakan tidak lolos"),
        "Placement tidak menyatakan tidak lolos"
    );
    assert!(!teks.contains("PAKET SUSULAN"));

    // Paket susulan diberi tanda di judul.
    let r = susun(&d, &d.staf, "placement", true).await;
    let susulan = r.json()["paket"]["id"].as_str().unwrap().to_string();
    aksi_sederhana(&d, &d.staf, &susulan, "ajukan").await;
    aksi_sederhana(&d, &d.wr, &susulan, "tetapkan").await;
    let sk = unduh_sk(&d, &d.staf, &susulan).await;
    assert!(teks_pdf(&sk.body).contains("(PAKET SUSULAN)"));
}

#[sqlx::test]
async fn sk_meloloskan_karakter_khusus_dan_mengganti_aksara_di_luar_winansi(pool: PgPool) {
    let d = dunia(pool).await;
    berkas(&d, "Ana (Budi) \\ Cantik", d.prodi_f1, "eligible").await;
    berkas(&d, "Tanda ) Tutup", d.prodi_f1, "eligible").await;
    berkas(&d, "René Müller", d.prodi_f1, "eligible").await;
    berkas(&d, "Li 漢字", d.prodi_f1, "eligible").await;
    let paket = paket_siap(&d, "eligibility", true).await;
    aksi_sederhana(&d, &d.rektor, &paket, "tetapkan").await;
    let sk = unduh_sk(&d, &d.staf, &paket).await;
    assert_eq!(sk.status, 200);
    periksa_struktur(&sk.body);
    let teks = teks_pdf(&sk.body);
    // Tanda kurung dan garis miring terbalik di nama dibaca utuh (yang tidak berpasangan diloloskan di berkasnya).
    assert!(teks.contains("Ana (Budi) \\ Cantik"), "{teks}");
    assert!(teks.contains("Tanda ) Tutup"));
    assert!(
        mengandung(&sk.body, b"Tanda \\) Tutup"),
        "kurung tak berpasangan harus diloloskan"
    );
    // Aksen Latin-1 tampil sebagai satu bita WinAnsi (bukan UTF-8 dua bita).
    assert!(teks.contains("René Müller"), "{teks:?}");
    assert!(!mengandung(&sk.body, "é".as_bytes()));
    // Aksara di luar WinAnsi diganti tanda tanya, bukan dibuang atau merusak berkas.
    assert!(teks.contains("Li ??"));
}

#[sqlx::test]
async fn menu_gate_hanya_untuk_peran_yang_terlibat_di_gate(pool: PgPool) {
    let d = dunia(pool).await;
    // Biro (Staf dan Kepala) menyusun dan mengajukan paket, jadi keduanya harus menemukan menunya.
    for (nama, sesi, harus) in [
        ("staf", &d.staf, true),
        ("kepala", &d.kepala, true),
        ("wr", &d.wr, true),
        ("rektor", &d.rektor, true),
        ("dekan", &d.dekan_f1, true),
        ("kaprodi", &d.kaprodi, false),
        ("mahasiswa", &d.mahasiswa, false),
    ] {
        let r = panggil(&d.pool, "GET", "/api/saya", sesi, None).await;
        assert_eq!(r.status, 200, "{nama}");
        let ada = r.json()["menu"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m == "gate");
        assert_eq!(ada, harus, "menu gate untuk {nama}");
    }
}

/// Syarat dasar 80 SKS dicek ulang saat paket Gate Eligibility disusun, walau Aturan Skema tidak menyebut SKS.
#[sqlx::test]
async fn paket_eligibility_tidak_memuat_berkas_yang_sks_lulusnya_di_bawah_batas(pool: PgPool) {
    let d = dunia(pool).await;
    let layak = berkas(&d, "cukup", d.prodi_f1, "eligible").await;
    berkas(&d, "kurang", d.prodi_f1, "eligible").await;
    sqlx::query("UPDATE mahasiswa_siakad SET sks_lulus = 80 WHERE nim = 'cukup'")
        .execute(&d.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE mahasiswa_siakad SET sks_lulus = 79 WHERE nim = 'kurang'")
        .execute(&d.pool)
        .await
        .unwrap();

    let r = susun(&d, &d.staf, "eligibility", false).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    let j = r.json();
    assert_eq!(id_berkas_paket(&j), urut(&[layak]));
    assert!(
        j.to_string()
            .contains("SKS lulus 79 kurang dari minimum 80"),
        "{j}"
    );
}
