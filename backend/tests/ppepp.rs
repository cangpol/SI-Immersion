//! Tes M9 irisan C: evaluasi PPEPP oleh LPM dan tindakan perbaikan. Butuh PostgreSQL.

mod common;

use common::{panggil, pengguna_dengan_sesi, Respons, Sesi};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

struct Dunia {
    pool: PgPool,
    periode: Uuid,
    prodi: [Uuid; 2],
    instrumen: Uuid,
    instrumen_draf: Uuid,
    staf: Sesi,
    lpm: Sesi,
    kaprodi1: Sesi,
    kaprodi2: Sesi,
    wr: Sesi,
    mhs: Sesi,
}

async fn dunia(pool: PgPool) -> Dunia {
    let mut prodi = Vec::new();
    for kode in ["P1", "P2"] {
        prodi.push(
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $1, 'Fak') RETURNING id",
            )
            .bind(kode)
            .fetch_one(&pool)
            .await
            .unwrap(),
        );
    }
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P1', current_date - 60, current_date + 300) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P2', current_date + 301, current_date + 600)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let sesi = |email: &'static str, peran: &'static str, prodi: Option<Uuid>| {
        let pool = pool.clone();
        async move { pengguna_dengan_sesi(&pool, email, "kampus", &[(peran, prodi, None)]).await }
    };
    let (staf_id, staf) = sesi("staf@uji.test", "staf_biro_immersion", None).await;
    let (_, lpm) = sesi("lpm@uji.test", "lpm", None).await;
    let (_, kaprodi1) = sesi("kp1@uji.test", "kaprodi", Some(prodi[0])).await;
    let (_, kaprodi2) = sesi("kp2@uji.test", "kaprodi", Some(prodi[1])).await;
    let (_, wr) = sesi("wr@uji.test", "wr_akademik", None).await;
    let (_, mhs) = sesi("mhs@uji.test", "mahasiswa", None).await;
    let instrumen: Uuid = sqlx::query_scalar(
        "INSERT INTO instrumen_survei (periode_id, jenis, judul, dibuat_oleh, dibuka_pada, dibuka_oleh)
         VALUES ($1, 'mahasiswa', 'Kepuasan', $2, now(), $2) RETURNING id",
    )
    .bind(periode)
    .bind(staf_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let instrumen_draf: Uuid = sqlx::query_scalar(
        "INSERT INTO instrumen_survei (periode_id, jenis, judul, dibuat_oleh) VALUES ($1, 'mitra', 'Mitra', $2) RETURNING id",
    )
    .bind(periode)
    .bind(staf_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    Dunia {
        pool,
        periode,
        prodi: [prodi[0], prodi[1]],
        instrumen,
        instrumen_draf,
        staf,
        lpm,
        kaprodi1,
        kaprodi2,
        wr,
        mhs,
    }
}

const STANDAR: [&str; 5] = [
    "penetapan",
    "pelaksanaan",
    "evaluasi",
    "pengendalian",
    "peningkatan",
];

fn butir(daftar: &[&str]) -> Value {
    json!({ "butir": daftar.iter().map(|s| json!({ "standar": s, "penilaian": 3, "catatan": "Cukup baik." })).collect::<Vec<_>>() })
}

async fn simpan(d: &Dunia, s: &Sesi, body: Value) -> Respons {
    panggil(
        &d.pool,
        "PUT",
        &format!("/api/outcome/ppepp/{}", d.periode),
        s,
        Some(body),
    )
    .await
}

async fn tetapkan(d: &Dunia, s: &Sesi) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/ppepp/{}/aksi", d.periode),
        s,
        Some(json!({ "aksi": "tetapkan" })),
    )
    .await
}

fn tenggat_depan() -> String {
    "2099-12-31".to_string()
}

async fn buat(d: &Dunia, s: &Sesi, body: Value) -> Respons {
    panggil(&d.pool, "POST", "/api/outcome/tindakan", s, Some(body)).await
}

fn dari_ppepp(evaluasi: Uuid, sasaran: &str, prodi: Option<Uuid>) -> Value {
    json!({ "sumber": "ppepp", "evaluasi_id": evaluasi, "standar": "evaluasi", "temuan": "Evaluasi formatif belum merata.",
            "sasaran": sasaran, "prodi_id": prodi, "tenggat": tenggat_depan() })
}

fn dari_survei(instrumen: Uuid, sasaran: &str, prodi: Option<Uuid>) -> Value {
    json!({ "sumber": "survei", "instrumen_id": instrumen, "temuan": "Kepuasan bimbingan rendah.",
            "sasaran": sasaran, "prodi_id": prodi, "tenggat": tenggat_depan() })
}

async fn aksi(d: &Dunia, s: &Sesi, id: &str, aksi: &str, catatan: Option<&str>) -> Respons {
    panggil(
        &d.pool,
        "POST",
        &format!("/api/outcome/tindakan/{id}/aksi"),
        s,
        Some(json!({ "aksi": aksi, "catatan": catatan })),
    )
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn evaluasi_selalu_lima_standar_dan_hanya_lpm_mengisi(pool: PgPool) {
    let d = dunia(pool).await;
    let url = format!("/api/outcome/ppepp?periode_id={}", d.periode);
    let r = panggil(&d.pool, "GET", &url, &d.staf, None).await;
    assert_eq!(r.status, 200);
    let j = r.json();
    assert_eq!(j["status"], "belum_ada");
    assert_eq!(j["butir"].as_array().unwrap().len(), 5);
    assert!(j["aksi_tersedia"].as_array().unwrap().is_empty());
    // LPM melihat aksi simpan; peran lain tidak boleh mengisi atau membaca.
    let j = panggil(&d.pool, "GET", &url, &d.lpm, None).await.json();
    assert_eq!(j["aksi_tersedia"], json!(["simpan"]));
    for s in [&d.staf, &d.kaprodi1, &d.wr, &d.mhs] {
        assert_eq!(simpan(&d, s, butir(&STANDAR)).await.status, 403);
        assert_eq!(tetapkan(&d, s).await.status, 403);
    }
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.mhs, None).await.status,
        403
    );
    assert_eq!(
        panggil(&d.pool, "GET", &url, &d.kaprodi1, None)
            .await
            .status,
        403
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn isi_evaluasi_divalidasi(pool: PgPool) {
    let d = dunia(pool).await;
    assert_eq!(simpan(&d, &d.lpm, json!({ "butir": [] })).await.status, 422);
    let ganda = butir(&["evaluasi", "evaluasi"]);
    assert_eq!(simpan(&d, &d.lpm, ganda).await.status, 422);
    let salah = json!({ "butir": [{ "standar": "evaluasi", "penilaian": 5, "catatan": "x" }] });
    assert_eq!(simpan(&d, &d.lpm, salah).await.status, 422);
    let kosong = json!({ "butir": [{ "standar": "evaluasi", "penilaian": 2, "catatan": "   " }] });
    assert_eq!(simpan(&d, &d.lpm, kosong).await.status, 422);
    let tak_dikenal = json!({ "butir": [{ "standar": "lain", "penilaian": 2, "catatan": "x" }] });
    assert!(simpan(&d, &d.lpm, tak_dikenal).await.status.as_u16() >= 400);
    let periode_lain = panggil(
        &d.pool,
        "PUT",
        &format!("/api/outcome/ppepp/{}", Uuid::new_v4()),
        &d.lpm,
        Some(butir(&STANDAR)),
    )
    .await;
    assert_eq!(periode_lain.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn evaluasi_baru_ditetapkan_bila_lima_standar_lengkap_lalu_terkunci(pool: PgPool) {
    let d = dunia(pool).await;
    // Belum disimpan sama sekali: 404 dengan petunjuk.
    assert_eq!(tetapkan(&d, &d.lpm).await.status, 404);
    // Sebagian: simpan boleh, tetapkan ditolak 422 dengan daftar yang kurang.
    let r = simpan(&d, &d.lpm, butir(&["penetapan", "pelaksanaan"])).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "draf");
    assert_eq!(r.json()["aksi_tersedia"], json!(["simpan"]));
    assert_eq!(tetapkan(&d, &d.lpm).await.status, 422);
    // Simpan ulang standar yang sama mengubah isinya (satu butir per standar).
    let ubah = json!({ "butir": [{ "standar": "penetapan", "penilaian": 1, "catatan": "Perlu perbaikan." }] });
    assert_eq!(simpan(&d, &d.lpm, ubah).await.status, 200);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM butir_ppepp")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    let r = simpan(&d, &d.lpm, butir(&STANDAR)).await;
    assert_eq!(r.json()["aksi_tersedia"], json!(["simpan", "tetapkan"]));
    let r = tetapkan(&d, &d.lpm).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditetapkan");
    assert!(r.json()["aksi_tersedia"].as_array().unwrap().is_empty());
    // Terkunci: tidak dapat disimpan atau ditetapkan lagi (urutan salah = 409).
    assert_eq!(simpan(&d, &d.lpm, butir(&["evaluasi"])).await.status, 409);
    assert_eq!(tetapkan(&d, &d.lpm).await.status, 409);
    // Pagar basis data: ubah langsung pun ditolak.
    let langsung = sqlx::query("UPDATE butir_ppepp SET penilaian = 1")
        .execute(&d.pool)
        .await;
    assert!(langsung.is_err());
    let hapus = sqlx::query("DELETE FROM evaluasi_ppepp")
        .execute(&d.pool)
        .await;
    assert!(hapus.is_err());
    // Riwayat dan audit tercatat.
    let riwayat: Vec<String> = sqlx::query_scalar(
        "SELECT ke_status FROM riwayat_status WHERE entitas = 'evaluasi_ppepp' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(riwayat, vec!["draf", "ditetapkan"]);
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'tetapkan_evaluasi_ppepp'",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn tindakan_dari_ppepp_butuh_evaluasi_ditetapkan_dan_lpm(pool: PgPool) {
    let d = dunia(pool).await;
    simpan(&d, &d.lpm, butir(&STANDAR)).await;
    let evaluasi: Uuid = sqlx::query_scalar("SELECT id FROM evaluasi_ppepp")
        .fetch_one(&d.pool)
        .await
        .unwrap();
    // Draf belum boleh menjadi sumber (urutan salah = 409).
    let r = buat(&d, &d.lpm, dari_ppepp(evaluasi, "m2", None)).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    assert_eq!(tetapkan(&d, &d.lpm).await.status, 200);
    // Peran salah = 403: Biro tidak membuat tindakan dari PPEPP; Kaprodi, WR, mahasiswa tidak membuat tindakan sama sekali.
    for s in [&d.staf, &d.kaprodi1, &d.wr, &d.mhs] {
        let r = buat(&d, s, dari_ppepp(evaluasi, "m2", None)).await;
        assert_eq!(r.status, 403);
    }
    let r = buat(&d, &d.lpm, dari_ppepp(evaluasi, "m2", None)).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    let j = r.json();
    assert_eq!(j["status"], "terbuka");
    assert_eq!(j["sumber"], "ppepp");
    assert_eq!(j["standar"], "evaluasi");
    assert_eq!(j["periode"], "P1");
    // Periode sasaran dihitung server: periode berikutnya, bukan dikirim klien.
    assert_eq!(j["periode_sasaran"], "P2");
    // LPM adalah pembuat, bukan pemilik sasaran M2: tidak ada aksi tersedia.
    assert!(j["aksi_tersedia"].as_array().unwrap().is_empty());
    // Evaluasi tidak ada = 404.
    let r = buat(&d, &d.lpm, dari_ppepp(Uuid::new_v4(), "m2", None)).await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn tindakan_dari_survei_butuh_instrumen_dibuka_dan_biro(pool: PgPool) {
    let d = dunia(pool).await;
    let r = buat(&d, &d.staf, dari_survei(d.instrumen_draf, "m2", None)).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    for s in [&d.lpm, &d.kaprodi1, &d.wr, &d.mhs] {
        let r = buat(&d, s, dari_survei(d.instrumen, "m2", None)).await;
        assert_eq!(r.status, 403);
    }
    let r = buat(&d, &d.staf, dari_survei(d.instrumen, "m2", None)).await;
    assert_eq!(r.status, 201, "{:?}", r.json());
    assert_eq!(r.json()["instrumen"], "Kepuasan");
    let r = buat(&d, &d.staf, dari_survei(Uuid::new_v4(), "m2", None)).await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn isian_tindakan_divalidasi(pool: PgPool) {
    let d = dunia(pool).await;
    let p1 = Some(d.prodi[0]);
    // M1 wajib prodi; M2 dilarang prodi.
    assert_eq!(
        buat(&d, &d.staf, dari_survei(d.instrumen, "m1", None))
            .await
            .status,
        422
    );
    assert_eq!(
        buat(&d, &d.staf, dari_survei(d.instrumen, "m2", p1))
            .await
            .status,
        422
    );
    assert_eq!(
        buat(
            &d,
            &d.staf,
            dari_survei(d.instrumen, "m1", Some(Uuid::new_v4()))
        )
        .await
        .status,
        404
    );
    // Tenggat harus di depan, dan formatnya benar.
    for tenggat in ["2020-01-01", "bukan tanggal", ""] {
        let mut b = dari_survei(d.instrumen, "m2", None);
        b["tenggat"] = json!(tenggat);
        assert_eq!(buat(&d, &d.staf, b).await.status, 422, "{tenggat}");
    }
    // Temuan wajib.
    let mut b = dari_survei(d.instrumen, "m2", None);
    b["temuan"] = json!("   ");
    assert_eq!(buat(&d, &d.staf, b).await.status, 422);
    // Sumber yang tidak cocok dengan isian: survei tidak boleh membawa evaluasi.
    let mut b = dari_survei(d.instrumen, "m2", None);
    b["evaluasi_id"] = json!(Uuid::new_v4());
    assert_eq!(buat(&d, &d.staf, b).await.status, 422);
}

#[sqlx::test(migrations = "./migrations")]
async fn alur_tindakan_m1_dikerjakan_kaprodi_prodinya(pool: PgPool) {
    let d = dunia(pool).await;
    let r = buat(
        &d,
        &d.staf,
        dari_survei(d.instrumen, "m1", Some(d.prodi[0])),
    )
    .await;
    let id = r.json()["id"].as_str().unwrap().to_string();
    // Di luar cakupan = 403: Kaprodi prodi lain. Peran salah = 403: LPM, WR, mahasiswa.
    for s in [&d.kaprodi2, &d.lpm, &d.wr, &d.mhs] {
        assert_eq!(aksi(&d, s, &id, "mulai", None).await.status, 403);
    }
    // Urutan salah = 409: tidak bisa selesaikan sebelum mulai.
    let r = aksi(&d, &d.kaprodi1, &id, "selesaikan", Some("Sudah.")).await;
    assert_eq!(r.status, 409, "{:?}", r.json());
    let r = aksi(&d, &d.kaprodi1, &id, "mulai", None).await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "dikerjakan");
    assert_eq!(r.json()["aksi_tersedia"], json!(["selesaikan", "tolak"]));
    // Mulai dua kali = 409.
    assert_eq!(aksi(&d, &d.kaprodi1, &id, "mulai", None).await.status, 409);
    // Hasil wajib diisi.
    assert_eq!(
        aksi(&d, &d.kaprodi1, &id, "selesaikan", None).await.status,
        422
    );
    assert_eq!(
        aksi(&d, &d.kaprodi1, &id, "selesaikan", Some("  "))
            .await
            .status,
        422
    );
    let r = aksi(
        &d,
        &d.kaprodi1,
        &id,
        "selesaikan",
        Some("CPL diperbarui di kurikulum."),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "selesai");
    assert_eq!(r.json()["hasil"], "CPL diperbarui di kurikulum.");
    assert!(r.json()["aksi_tersedia"].as_array().unwrap().is_empty());
    // Status akhir: tidak ada aksi lagi.
    for a in ["mulai", "tolak"] {
        assert_eq!(aksi(&d, &d.kaprodi1, &id, a, Some("x")).await.status, 409);
    }
    let riwayat: Vec<String> = sqlx::query_scalar(
        "SELECT ke_status FROM riwayat_status WHERE entitas = 'tindakan_perbaikan' ORDER BY id",
    )
    .fetch_all(&d.pool)
    .await
    .unwrap();
    assert_eq!(riwayat, vec!["terbuka", "dikerjakan", "selesai"]);
    // Tidak ada penghapusan, dan hasil tidak dapat ditulis ulang.
    assert!(sqlx::query("DELETE FROM tindakan_perbaikan")
        .execute(&d.pool)
        .await
        .is_err());
    assert!(
        sqlx::query("UPDATE tindakan_perbaikan SET status = 'terbuka'")
            .execute(&d.pool)
            .await
            .is_err()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn tolak_wajib_alasan_dan_pembuat_tidak_mengerjakan_tindakannya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    // Staf Biro membuat tindakan M2 yang pemiliknya juga Biro: pembuat tidak boleh mengerjakannya sendiri.
    let r = buat(&d, &d.staf, dari_survei(d.instrumen, "m2", None)).await;
    let id = r.json()["id"].as_str().unwrap().to_string();
    assert!(r.json()["aksi_tersedia"].as_array().unwrap().is_empty());
    let r = aksi(&d, &d.staf, &id, "mulai", None).await;
    assert_eq!(r.status, 403, "{:?}", r.json());
    // Biro lain (bukan pembuat) boleh.
    let (_, staf2) = pengguna_dengan_sesi(
        &d.pool,
        "staf2@uji.test",
        "kampus",
        &[("kepala_biro_immersion", None, None)],
    )
    .await;
    assert_eq!(aksi(&d, &staf2, &id, "tolak", None).await.status, 422);
    let r = aksi(
        &d,
        &staf2,
        &id,
        "tolak",
        Some("Sudah ditangani di tindakan lain."),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json());
    assert_eq!(r.json()["status"], "ditolak");
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM jejak_audit WHERE aksi = 'tolak_tindakan_perbaikan' AND alasan IS NOT NULL",
    )
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn daftar_tindakan_disaring_cakupan_dan_menunggu_saya(pool: PgPool) {
    let d = dunia(pool).await;
    buat(
        &d,
        &d.staf,
        dari_survei(d.instrumen, "m1", Some(d.prodi[0])),
    )
    .await;
    buat(
        &d,
        &d.staf,
        dari_survei(d.instrumen, "m1", Some(d.prodi[1])),
    )
    .await;
    buat(&d, &d.staf, dari_survei(d.instrumen, "m2", None)).await;
    // Peran baca penuh melihat semuanya; pembuat tidak punya tugas dari tindakannya sendiri.
    for s in [&d.lpm, &d.staf, &d.wr] {
        assert_eq!(ambil(&d, s, "").await.json().as_array().unwrap().len(), 3);
    }
    assert!(ambil(&d, &d.staf, "?menunggu_saya=true")
        .await
        .json()
        .as_array()
        .unwrap()
        .is_empty());
    // Kaprodi hanya melihat tindakan M1 prodinya.
    let j = ambil(&d, &d.kaprodi1, "").await.json();
    assert_eq!(j.as_array().unwrap().len(), 1);
    assert_eq!(j[0]["prodi_id"], json!(d.prodi[0]));
    assert_eq!(
        ambil(&d, &d.kaprodi1, "?menunggu_saya=true")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        ambil(&d, &d.kaprodi2, "")
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Mahasiswa tidak berwenang.
    assert_eq!(ambil(&d, &d.mhs, "").await.status, 403);
    // Penyaring status dan periode.
    let j = ambil(&d, &d.lpm, "?status=selesai").await.json();
    assert!(j.as_array().unwrap().is_empty());
    let url = format!("?periode_id={}", d.periode);
    assert_eq!(
        ambil(&d, &d.lpm, &url)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

async fn ambil(d: &Dunia, s: &Sesi, q: &str) -> Respons {
    panggil(
        &d.pool,
        "GET",
        &format!("/api/outcome/tindakan{q}"),
        s,
        None,
    )
    .await
}
