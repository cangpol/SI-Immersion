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
            "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi)
             VALUES ($1, $2, $3, $4::peran, sha256('Isi LA'::bytea), true)",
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
