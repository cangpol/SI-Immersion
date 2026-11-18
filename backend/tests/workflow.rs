//! Tes mesin status. Tes tabel menjalankan SETIAP baris `transisi_berkas` pada lima skenario:
//! sah (berhasil), urutan salah (409), peran salah (403), di luar cakupan (403), alasan kosong (422).
//! Butuh PostgreSQL (lihat tests/basis_data.rs).

mod common;

use std::{collections::HashMap, str::FromStr};

use axum::{body::Body, http::Request, Router};
use common::{kirim, kirim_json, status, Respons};
use immersion_backend::{
    app::bangun_router,
    auth::pengguna::TipeAkun,
    auth::{middleware::muat_peran, Cakupan, Pengguna, Peran, PeranBerlaku},
    error::GalatApi,
    konteks::{KonteksPermintaan, Pelaku},
    workflow::{jalankan_aksi, Aksi, Pemicu, StatusBerkas},
};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

type PeranUji<'a> = (&'a str, Option<Uuid>, Option<&'a str>, Option<Uuid>);
type BarisMentah = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    bool,
    bool,
    bool,
    bool,
);

// ------------------------------------------------------------ dunia uji

struct Dunia {
    pool: PgPool,
    /// Pasangan (dari, ke) semua transisi; dipakai mencari jalur ke status tertentu.
    kanten: Vec<(String, String)>,
    periode: Uuid,
    program: Uuid,
    prodi_x: Uuid,
    staf: Pengguna,
    kepala: Pengguna,
    kaprodi_x: Pengguna,
    baa: Pengguna,
    rektor: Pengguna,
    pic: Pengguna,
    kemahasiswaan: Pengguna,
    bks: Pengguna,
    lpm: Pengguna,
    /// Kaprodi prodi Y yang juga memegang peran LPM (boleh membaca semua berkas, tetapi cakupan kaprodinya salah).
    kaprodi_y_lpm: Pengguna,
    /// Mahasiswa lain yang juga memegang peran LPM.
    mahasiswa_lain_lpm: Pengguna,
}

async fn pengguna_baru(pool: &PgPool, email: &str, tipe: &str, peran: &[PeranUji<'_>]) -> Pengguna {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, nama, email) VALUES ($1::tipe_akun, $2, $2) RETURNING id",
    )
    .bind(tipe)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();
    for (nama, prodi, fakultas, mitra) in peran {
        sqlx::query(
            "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, fakultas, mitra_id) VALUES ($1, $2::peran, $3, $4, $5)",
        )
        .bind(id)
        .bind(nama)
        .bind(prodi)
        .bind(fakultas)
        .bind(mitra)
        .execute(pool)
        .await
        .unwrap();
    }
    Pengguna {
        id,
        nama: email.into(),
        email: email.into(),
        tipe: if tipe == "mitra" {
            TipeAkun::Mitra
        } else {
            TipeAkun::Kampus
        },
        sesi_id: Uuid::new_v4(),
        peran: muat_peran(pool, id).await.unwrap(),
    }
}

async fn dunia(pool: PgPool) -> Dunia {
    let prodi_x: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('X', 'Prodi X', 'F1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let prodi_y: Uuid = sqlx::query_scalar(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ('Y', 'Prodi Y', 'F2') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let periode: Uuid = sqlx::query_scalar(
        "INSERT INTO periode (nama, tanggal_buka, tanggal_tutup) VALUES ('P', current_date, current_date + 365) RETURNING id",
    )
    .fetch_one(&pool).await.unwrap();
    let skema: Uuid = sqlx::query_scalar("SELECT id FROM skema LIMIT 1")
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
        "INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota) VALUES ($1, $2, $3, 10) RETURNING id",
    )
    .bind(periode).bind(skema).bind(aturan).fetch_one(&pool).await.unwrap();
    let mitra: Uuid = sqlx::query_scalar(
        "INSERT INTO mitra (nama, jenis, status) VALUES ('M', 'industri', 'aktif') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let global = |p: &'static str| [(p, None, None, None)];
    Dunia {
        staf: pengguna_baru(
            &pool,
            "staf@uji.test",
            "kampus",
            &global("staf_biro_immersion"),
        )
        .await,
        kepala: pengguna_baru(
            &pool,
            "kepala@uji.test",
            "kampus",
            &global("kepala_biro_immersion"),
        )
        .await,
        kaprodi_x: pengguna_baru(
            &pool,
            "kaprodi-x@uji.test",
            "kampus",
            &[("kaprodi", Some(prodi_x), None, None)],
        )
        .await,
        baa: pengguna_baru(&pool, "baa@uji.test", "kampus", &global("baa")).await,
        rektor: pengguna_baru(&pool, "rektor@uji.test", "kampus", &global("rektor")).await,
        pic: pengguna_baru(
            &pool,
            "pic@uji.test",
            "mitra",
            &[("pic_mitra", None, None, Some(mitra))],
        )
        .await,
        kemahasiswaan: pengguna_baru(
            &pool,
            "kemahasiswaan@uji.test",
            "kampus",
            &global("biro_kemahasiswaan"),
        )
        .await,
        bks: pengguna_baru(&pool, "bks@uji.test", "kampus", &global("biro_kerja_sama")).await,
        lpm: pengguna_baru(&pool, "lpm@uji.test", "kampus", &global("lpm")).await,
        kaprodi_y_lpm: pengguna_baru(
            &pool,
            "kaprodi-y@uji.test",
            "kampus",
            &[
                ("kaprodi", Some(prodi_y), None, None),
                ("lpm", None, None, None),
            ],
        )
        .await,
        mahasiswa_lain_lpm: pengguna_baru(
            &pool,
            "mhs-lain@uji.test",
            "kampus",
            &[("mahasiswa", None, None, None), ("lpm", None, None, None)],
        )
        .await,
        kanten: sqlx::query_as(
            "SELECT DISTINCT dari_status::text, ke_status::text FROM transisi_berkas",
        )
        .fetch_all(&pool)
        .await
        .unwrap(),
        pool,
        periode,
        program,
        prodi_x,
    }
}

/// Cookie sesi dan token CSRF milik pengguna uji.
struct Sesi {
    token: String,
    csrf: String,
}

struct Kasus {
    id: Uuid,
    /// Sesi mahasiswa pemilik berkas, dibuat langsung di basis data (tanpa login).
    sesi: Sesi,
    /// Versi berkas saat dibuat di status ini (1 + jumlah langkah yang ditempuh).
    versi: i32,
    mahasiswa: Pengguna,
}

fn jalur(kanten: &[(String, String)], dari: &str, ke: &str) -> Vec<String> {
    use std::collections::{HashSet, VecDeque};
    let mut induk: HashMap<String, String> = HashMap::new();
    let mut kunjung = HashSet::from([dari.to_string()]);
    let mut antre = VecDeque::from([dari.to_string()]);
    while let Some(s) = antre.pop_front() {
        if s == ke {
            break;
        }
        for (a, b) in kanten {
            if *a == s && kunjung.insert(b.clone()) {
                induk.insert(b.clone(), s.clone());
                antre.push_back(b.clone());
            }
        }
    }
    let mut langkah = Vec::new();
    let mut sekarang = ke.to_string();
    while sekarang != dari {
        langkah.push(sekarang.clone());
        sekarang = induk
            .get(&sekarang)
            .unwrap_or_else(|| panic!("tidak ada jalur ke {ke}"))
            .clone();
    }
    langkah.reverse();
    langkah
}

/// Berkas baru (milik mahasiswa baru di prodi X) yang langsung diletakkan pada `status`, dibuat dengan
/// SATU round-trip ke database (banyak pernyataan sekaligus). Status dicapai dengan menyusuri transisi
/// yang sah dari draf, sehingga pemicu basis data ikut teruji dan tidak ada DDL.
async fn berkas_di(d: &Dunia, status: &str) -> Kasus {
    let (uid, mhs_id, id) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let email = format!("{uid}@mhs.uji.test");
    let langkah = if status == "draf" {
        Vec::new()
    } else {
        jalur(&d.kanten, "draf", status)
    };
    let sesi = Sesi {
        token: format!("t{}", Uuid::new_v4().simple()),
        csrf: format!("c{}", Uuid::new_v4().simple()),
    };

    let mut sql = format!(
        "INSERT INTO pengguna (id, tipe, nama, email) VALUES ('{uid}', 'kampus', '{email}', '{email}');
         INSERT INTO peran_pengguna (pengguna_id, peran) VALUES ('{uid}', 'mahasiswa');
         INSERT INTO sesi (pengguna_id, token_hash, csrf_hash)
           VALUES ('{uid}', sha256('{tok}'::bytea), sha256('{csrf}'::bytea));
         INSERT INTO mahasiswa_siakad (id, nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
           VALUES ('{mhs_id}', '{email}', '{email}', '{prodi}', 5, 3.50, 90, true, '{uid}');
         INSERT INTO berkas_immersion (id, mahasiswa_id, periode_id, program_id)
           VALUES ('{id}', '{mhs_id}', '{periode}', '{program}');",
        prodi = d.prodi_x,
        periode = d.periode,
        program = d.program,
        tok = sesi.token,
        csrf = sesi.csrf,
    );
    for l in &langkah {
        sql.push_str(&format!(
            "UPDATE berkas_immersion SET status = '{l}' WHERE id = '{id}';"
        ));
    }
    sqlx::raw_sql(&sql).execute(&d.pool).await.unwrap();

    Kasus {
        id,
        sesi,
        versi: 1 + langkah.len() as i32,
        mahasiswa: Pengguna {
            id: uid,
            nama: email.clone(),
            email,
            tipe: TipeAkun::Kampus,
            sesi_id: Uuid::new_v4(),
            peran: vec![PeranBerlaku {
                peran: Peran::Mahasiswa,
                cakupan: Cakupan::Global,
            }],
        },
    }
}

/// Berkas per status dipakai ulang oleh skenario yang hanya menguji PENOLAKAN (status tidak berubah).
#[derive(Default)]
struct Pabrik {
    cache: HashMap<String, Kasus>,
}

impl Pabrik {
    async fn ambil(&mut self, d: &Dunia, status: &str) -> &Kasus {
        if !self.cache.contains_key(status) {
            self.cache
                .insert(status.to_string(), berkas_di(d, status).await);
        }
        &self.cache[status]
    }
}

async fn status_sekarang(d: &Dunia, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM berkas_immersion WHERE id = $1")
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

async fn hitung(d: &Dunia, tabel: &str, id: Uuid) -> i64 {
    let kolom = if tabel == "riwayat_status" || tabel == "jejak_audit" {
        "entitas_id"
    } else {
        "berkas_id"
    };
    sqlx::query_scalar(&format!("SELECT count(*) FROM {tabel} WHERE {kolom} = $1"))
        .bind(id)
        .fetch_one(&d.pool)
        .await
        .unwrap()
}

#[derive(Debug, Clone)]
struct Baris {
    dari: String,
    aksi: String,
    ke: String,
    peran: Option<String>,
    kondisi: Option<String>,
    oleh_sistem: bool,
    gate: bool,
    modul: bool,
    wajib_alasan: bool,
}

impl Baris {
    fn kategori(&self) -> &'static str {
        if self.oleh_sistem {
            "sistem"
        } else if self.gate {
            "gate"
        } else if self.kondisi.is_some() {
            "kasus"
        } else if self.modul {
            "modul"
        } else {
            "biasa"
        }
    }
    fn nama(&self) -> String {
        format!(
            "{} --{}{}--> {}",
            self.dari,
            self.aksi,
            self.kondisi
                .as_deref()
                .map(|k| format!("[{k}]"))
                .unwrap_or_default(),
            self.ke
        )
    }
}

async fn semua_baris(pool: &PgPool) -> Vec<Baris> {
    let rows: Vec<BarisMentah> = sqlx::query_as(
        "SELECT dari_status::text, aksi, ke_status::text, peran::text, kondisi, oleh_sistem, melalui_paket_gate, hanya_modul, wajib_alasan
         FROM transisi_berkas ORDER BY id",
    )
    .fetch_all(pool).await.unwrap();
    rows.into_iter()
        .map(
            |(dari, aksi, ke, peran, kondisi, oleh_sistem, gate, modul, wajib_alasan)| Baris {
                dari,
                aksi,
                ke,
                peran,
                kondisi,
                oleh_sistem,
                gate,
                modul,
                wajib_alasan,
            },
        )
        .collect()
}

/// Pemilik aksi baris ini (None = sistem).
fn pemilik<'a>(d: &'a Dunia, k: &'a Kasus, b: &Baris) -> Option<&'a Pengguna> {
    Some(match b.peran.as_deref()? {
        "mahasiswa" => &k.mahasiswa,
        "staf_biro_immersion" => &d.staf,
        "kepala_biro_immersion" => &d.kepala,
        "kaprodi" => &d.kaprodi_x,
        "baa" => &d.baa,
        "rektor" => &d.rektor,
        "pic_mitra" => &d.pic,
        "biro_kemahasiswaan" => &d.kemahasiswaan,
        "biro_kerja_sama" => &d.bks,
        lain => panic!("peran {lain} belum dipetakan di tes"),
    })
}

fn pemicu<'a>(b: &'a Baris, p: Option<&'a Pengguna>) -> Pemicu<'a> {
    match (b.kategori(), p) {
        ("sistem", _) => Pemicu::Sistem,
        ("gate", Some(p)) => Pemicu::Gate {
            pengguna: p,
            peran: immersion_backend::auth::Peran::Rektor,
        },
        ("kasus", Some(p)) => Pemicu::Kasus {
            pengguna: p,
            kondisi: b.kondisi.as_deref().unwrap(),
        },
        ("modul", Some(p)) => Pemicu::Modul(p),
        (_, Some(p)) => Pemicu::Pengguna(p),
        (_, None) => panic!("baris {} tanpa pelaku", b.nama()),
    }
}

fn ctx(p: Option<&Pengguna>) -> KonteksPermintaan {
    KonteksPermintaan {
        id_permintaan: "tes-workflow".into(),
        ip: None,
        pelaku: p.map(|p| Pelaku { pengguna_id: p.id }),
    }
}

fn aksi_dari(b: &Baris) -> Aksi {
    Aksi::from_str(&b.aksi).unwrap_or_else(|_| panic!("aksi {} tidak dikenal enum Aksi", b.aksi))
}

async fn jalan(
    d: &Dunia,
    p: Pemicu<'_>,
    pelaku: Option<&Pengguna>,
    id: Uuid,
    aksi: Aksi,
    alasan: Option<&str>,
) -> Result<immersion_backend::workflow::HasilAksi, GalatApi> {
    jalankan_aksi(&d.pool, &ctx(pelaku), p, id, aksi, alasan).await
}

// ======================================================= tes tabel

#[sqlx::test]
async fn sah_semua_baris_berhasil_dan_tercatat(pool: PgPool) {
    let d = dunia(pool).await;
    let baris = semua_baris(&d.pool).await;
    assert_eq!(
        baris.len(),
        52,
        "jumlah baris transisi berubah: perbarui tes ini bersama spesifikasi"
    );

    for b in &baris {
        let k = berkas_di(&d, &b.dari).await;
        let p = pemilik(&d, &k, b);
        let alasan = b.wajib_alasan.then_some("alasan uji");
        let hasil = jalan(&d, pemicu(b, p), p, k.id, aksi_dari(b), alasan)
            .await
            .unwrap_or_else(|e| panic!("{} seharusnya sah, tetapi: {e:?}", b.nama()));

        assert_eq!(
            (hasil.dari.sebagai_str(), hasil.ke.sebagai_str()),
            (b.dari.as_str(), b.ke.as_str()),
            "{}",
            b.nama()
        );
        assert_eq!(status_sekarang(&d, k.id).await, b.ke, "{}", b.nama());
        assert_eq!(hasil.versi, k.versi + 1, "{}: versi naik satu", b.nama());

        let (dari, ke, aksi, pelaku, peran, alasan_tersimpan): (Option<String>, String, String, Option<Uuid>, Option<String>, Option<String>) =
            sqlx::query_as("SELECT dari_status, ke_status, aksi, pelaku_id, peran::text, alasan FROM riwayat_status WHERE entitas_id = $1")
                .bind(k.id).fetch_one(&d.pool).await.unwrap_or_else(|e| panic!("{}: riwayat: {e}", b.nama()));
        assert_eq!(
            (dari.as_deref(), ke.as_str(), aksi.as_str()),
            (Some(b.dari.as_str()), b.ke.as_str(), b.aksi.as_str()),
            "{}",
            b.nama()
        );
        assert_eq!(pelaku, p.map(|x| x.id), "{}", b.nama());
        assert_eq!(peran, b.peran, "{}", b.nama());
        assert_eq!(alasan_tersimpan.is_some(), b.wajib_alasan, "{}", b.nama());

        let (aksi_audit, lama, baru): (String, Value, Value) = sqlx::query_as(
            "SELECT aksi, nilai_lama, nilai_baru FROM jejak_audit WHERE entitas_id = $1",
        )
        .bind(k.id)
        .fetch_one(&d.pool)
        .await
        .unwrap_or_else(|e| panic!("{}: audit: {e}", b.nama()));
        assert_eq!(aksi_audit, b.aksi);
        assert_eq!(lama["status"], b.dari.as_str(), "{}", b.nama());
        assert_eq!(baru["status"], b.ke.as_str(), "{}", b.nama());
    }
}

#[sqlx::test]
async fn urutan_salah_ditolak_409(pool: PgPool) {
    let d = dunia(pool).await;
    let mut pabrik = Pabrik::default();
    for b in &semua_baris(&d.pool).await {
        // 'ditutup' adalah status akhir: tidak ada aksi yang sah dari sana.
        let k = pabrik.ambil(&d, "ditutup").await;
        let p = pemilik(&d, k, b);
        let alasan = b.wajib_alasan.then_some("alasan uji");
        let hasil = jalan(&d, pemicu(b, p), p, k.id, aksi_dari(b), alasan).await;
        assert!(
            matches!(hasil, Err(GalatApi::UrutanTidakSah(_))),
            "{}: {hasil:?}",
            b.nama()
        );
        assert_eq!(status_sekarang(&d, k.id).await, "ditutup");
        assert_eq!(hitung(&d, "riwayat_status", k.id).await, 0);
    }
}

#[sqlx::test]
async fn peran_salah_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let mut pabrik = Pabrik::default();
    let mut diuji = 0;
    for b in &semua_baris(&d.pool).await {
        if b.oleh_sistem {
            continue; // dijalankan sistem: tidak ada pelaku manusia
        }
        let k = pabrik.ambil(&d, &b.dari).await;
        // LPM boleh MEMBACA semua berkas tetapi tidak pernah menjadi pemilik aksi apa pun.
        let alasan = b.wajib_alasan.then_some("alasan uji");
        let hasil = jalan(
            &d,
            pemicu(b, Some(&d.lpm)),
            Some(&d.lpm),
            k.id,
            aksi_dari(b),
            alasan,
        )
        .await;
        assert!(
            matches!(hasil, Err(GalatApi::Dilarang(_))),
            "{}: {hasil:?}",
            b.nama()
        );
        assert_eq!(status_sekarang(&d, k.id).await, b.dari, "{}", b.nama());
        assert_eq!(hitung(&d, "riwayat_status", k.id).await, 0);
        diuji += 1;
    }
    assert_eq!(diuji, 49, "52 baris dikurangi 3 baris sistem (kedaluwarsa)");
}

#[sqlx::test]
async fn di_luar_cakupan_ditolak_403(pool: PgPool) {
    let d = dunia(pool).await;
    let mut pabrik = Pabrik::default();
    let mut tidak_berlaku: Vec<String> = Vec::new();
    for b in &semua_baris(&d.pool).await {
        let Some(peran) = b.peran.as_deref() else {
            continue;
        };
        if b.modul || b.kondisi.is_some() {
            continue; // cakupan aksi modul dan kasus dijaga modul pemanggil (matching/LA, kasus), bukan mesin status
        }
        let pelaku = match peran {
            // Memegang peran yang benar, tetapi untuk prodi lain / bukan pemilik berkas ini,
            // dan memegang LPM agar bisa membaca berkas: yang diuji murni cakupan peran pemilik.
            "kaprodi" => &d.kaprodi_y_lpm,
            "mahasiswa" => &d.mahasiswa_lain_lpm,
            _ => {
                if !tidak_berlaku.iter().any(|p| p == peran) {
                    tidak_berlaku.push(peran.to_string());
                }
                continue; // peran tingkat universitas/biro: tidak punya cakupan sempit
            }
        };
        let k = pabrik.ambil(&d, &b.dari).await;
        let alasan = b.wajib_alasan.then_some("alasan uji");
        let hasil = jalan(
            &d,
            pemicu(b, Some(pelaku)),
            Some(pelaku),
            k.id,
            aksi_dari(b),
            alasan,
        )
        .await;
        match &hasil {
            Err(GalatApi::Dilarang(pesan)) => {
                assert!(pesan.contains("di luar cakupan"), "{}: {pesan}", b.nama())
            }
            lain => panic!(
                "{}: seharusnya ditolak karena cakupan, dapat {lain:?}",
                b.nama()
            ),
        }
        assert_eq!(status_sekarang(&d, k.id).await, b.dari);
    }
    // Penjaga: bila ada peran pemilik baru yang bercakupan sempit, tes ini harus diperluas.
    tidak_berlaku.sort();
    assert_eq!(
        tidak_berlaku,
        [
            "baa",
            "kepala_biro_immersion",
            "rektor",
            "staf_biro_immersion"
        ],
        "skenario cakupan tidak berlaku untuk peran tingkat universitas/biro"
    );
}

#[sqlx::test]
async fn alasan_kosong_ditolak_422(pool: PgPool) {
    let d = dunia(pool).await;
    let mut pabrik = Pabrik::default();
    let mut diuji = 0;
    for b in semua_baris(&d.pool).await.iter().filter(|b| b.wajib_alasan) {
        for alasan in [None, Some(""), Some("   \n ")] {
            let k = pabrik.ambil(&d, &b.dari).await;
            let p = pemilik(&d, k, b);
            let hasil = jalan(&d, pemicu(b, p), p, k.id, aksi_dari(b), alasan).await;
            assert!(
                matches!(hasil, Err(GalatApi::DataTidakValid(_))),
                "{} dengan alasan {alasan:?}: {hasil:?}",
                b.nama()
            );
            assert_eq!(status_sekarang(&d, k.id).await, b.dari);
            assert_eq!(hitung(&d, "riwayat_status", k.id).await, 0);
        }
        diuji += 1;
    }
    assert!(diuji > 20, "hanya {diuji} baris beralasan wajib diuji");
}

#[sqlx::test]
async fn aksi_tanpa_alasan_wajib_tidak_menolak_alasan_kosong(pool: PgPool) {
    let d = dunia(pool).await;
    let b = semua_baris(&d.pool)
        .await
        .into_iter()
        .find(|b| b.aksi == "verifikasi")
        .unwrap();
    let k = berkas_di(&d, &b.dari).await;
    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Verifikasi,
        None,
    )
    .await
    .unwrap();
}

#[sqlx::test]
async fn alasan_terlalu_panjang_ditolak(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "diajukan").await;
    let panjang = "x".repeat(1001);
    let hasil = jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Kembalikan,
        Some(&panjang),
    )
    .await;
    assert!(matches!(hasil, Err(GalatApi::DataTidakValid(_))));
}

// ======================================================= aturan khusus

#[sqlx::test]
async fn pengaju_tidak_boleh_menyetujui_berkasnya_sendiri(pool: PgPool) {
    let d = dunia(pool).await;
    // Mahasiswa yang juga Kaprodi prodinya: mengajukan berkas sendiri lalu mencoba menyetujuinya.
    let k = berkas_di(&d, "draf").await;
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id) VALUES ($1, 'kaprodi', $2)",
    )
    .bind(k.mahasiswa.id)
    .bind(d.prodi_x)
    .execute(&d.pool)
    .await
    .unwrap();
    let dobel = Pengguna {
        peran: muat_peran(&d.pool, k.mahasiswa.id).await.unwrap(),
        ..k.mahasiswa.clone()
    };

    jalan(
        &d,
        Pemicu::Pengguna(&dobel),
        Some(&dobel),
        k.id,
        Aksi::Ajukan,
        None,
    )
    .await
    .unwrap();
    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Verifikasi,
        None,
    )
    .await
    .unwrap();

    for aksi in [Aksi::SetujuiEligibilitas, Aksi::Tolak, Aksi::Kembalikan] {
        let hasil = jalan(
            &d,
            Pemicu::Pengguna(&dobel),
            Some(&dobel),
            k.id,
            aksi,
            Some("alasan"),
        )
        .await;
        match hasil {
            Err(GalatApi::Dilarang(p)) => assert!(p.contains("Anda sendiri"), "{p}"),
            lain => panic!("{aksi:?}: {lain:?}"),
        }
    }
    assert_eq!(status_sekarang(&d, k.id).await, "terverifikasi");

    // Kaprodi lain boleh
    jalan(
        &d,
        Pemicu::Pengguna(&d.kaprodi_x),
        Some(&d.kaprodi_x),
        k.id,
        Aksi::SetujuiEligibilitas,
        None,
    )
    .await
    .unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "eligible");
}

#[sqlx::test]
async fn pemeriksa_tidak_boleh_menjadi_pemutus_dan_pengaju_tidak_boleh_memeriksa(pool: PgPool) {
    let d = dunia(pool).await;
    // Satu orang memegang Staf Biro dan Kaprodi: memeriksa lalu mencoba memutuskan.
    let ganda = pengguna_baru(
        &d.pool,
        "ganda@uji.test",
        "kampus",
        &[
            ("staf_biro_immersion", None, None, None),
            ("kaprodi", Some(d.prodi_x), None, None),
        ],
    )
    .await;
    let k = berkas_di(&d, "diajukan").await;
    jalan(
        &d,
        Pemicu::Pengguna(&ganda),
        Some(&ganda),
        k.id,
        Aksi::Verifikasi,
        None,
    )
    .await
    .unwrap();
    let hasil = jalan(
        &d,
        Pemicu::Pengguna(&ganda),
        Some(&ganda),
        k.id,
        Aksi::SetujuiEligibilitas,
        None,
    )
    .await;
    assert!(
        matches!(hasil, Err(GalatApi::Dilarang(ref p)) if p.contains("Anda sendiri")),
        "{hasil:?}"
    );

    // Mahasiswa pengaju yang juga Staf Biro tidak boleh memverifikasi berkasnya sendiri
    let k2 = berkas_di(&d, "draf").await;
    sqlx::query(
        "INSERT INTO peran_pengguna (pengguna_id, peran) VALUES ($1, 'staf_biro_immersion')",
    )
    .bind(k2.mahasiswa.id)
    .execute(&d.pool)
    .await
    .unwrap();
    let mhs_staf = Pengguna {
        peran: muat_peran(&d.pool, k2.mahasiswa.id).await.unwrap(),
        ..k2.mahasiswa.clone()
    };
    jalan(
        &d,
        Pemicu::Pengguna(&mhs_staf),
        Some(&mhs_staf),
        k2.id,
        Aksi::Ajukan,
        None,
    )
    .await
    .unwrap();
    let hasil = jalan(
        &d,
        Pemicu::Pengguna(&mhs_staf),
        Some(&mhs_staf),
        k2.id,
        Aksi::Verifikasi,
        None,
    )
    .await;
    assert!(
        matches!(hasil, Err(GalatApi::Dilarang(ref p)) if p.contains("Anda sendiri")),
        "{hasil:?}"
    );
}

#[sqlx::test]
async fn revisi_selalu_kembali_ke_draf_lalu_lewat_urutan_yang_sama(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "draf").await;
    jalan(
        &d,
        Pemicu::Pengguna(&k.mahasiswa),
        Some(&k.mahasiswa),
        k.id,
        Aksi::Ajukan,
        None,
    )
    .await
    .unwrap();
    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Verifikasi,
        None,
    )
    .await
    .unwrap();
    jalan(
        &d,
        Pemicu::Pengguna(&d.kaprodi_x),
        Some(&d.kaprodi_x),
        k.id,
        Aksi::Kembalikan,
        Some("KRS belum lengkap"),
    )
    .await
    .unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "draf");
    // Tidak bisa melompat: langsung disetujui setelah dikembalikan
    let loncat = jalan(
        &d,
        Pemicu::Pengguna(&d.kaprodi_x),
        Some(&d.kaprodi_x),
        k.id,
        Aksi::SetujuiEligibilitas,
        None,
    )
    .await;
    assert!(matches!(loncat, Err(GalatApi::UrutanTidakSah(_))));
    // Putaran kedua melalui urutan yang sama
    jalan(
        &d,
        Pemicu::Pengguna(&k.mahasiswa),
        Some(&k.mahasiswa),
        k.id,
        Aksi::Ajukan,
        None,
    )
    .await
    .unwrap();
    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Verifikasi,
        None,
    )
    .await
    .unwrap();
    jalan(
        &d,
        Pemicu::Pengguna(&d.kaprodi_x),
        Some(&d.kaprodi_x),
        k.id,
        Aksi::SetujuiEligibilitas,
        None,
    )
    .await
    .unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "eligible");
}

#[sqlx::test]
async fn intervensi_adalah_satu_satunya_putaran_di_tengah_pelaksanaan(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "berjalan").await;
    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::BukaIntervensi,
        Some("logbook macet"),
    )
    .await
    .unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "intervensi");
    // Kasus akademik ditutup Kaprodi lewat modul Kasus; pemilik lain ditolak
    let salah = jalan(
        &d,
        Pemicu::Kasus {
            pengguna: &d.bks,
            kondisi: "kasus_akademik",
        },
        Some(&d.bks),
        k.id,
        Aksi::TutupIntervensi,
        None,
    )
    .await;
    assert!(matches!(salah, Err(GalatApi::Dilarang(_))), "{salah:?}");
    jalan(
        &d,
        Pemicu::Kasus {
            pengguna: &d.kaprodi_x,
            kondisi: "kasus_akademik",
        },
        Some(&d.kaprodi_x),
        k.id,
        Aksi::TutupIntervensi,
        None,
    )
    .await
    .unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "berjalan");
}

// ======================================================= prasyarat

async fn atur(d: &Dunia, syarat: Value, dokumen: Value) {
    sqlx::query("UPDATE aturan_skema SET syarat_eligibilitas = $1, dokumen_wajib = $2")
        .bind(syarat)
        .bind(dokumen)
        .execute(&d.pool)
        .await
        .unwrap();
}

async fn dokumen(d: &Dunia, berkas: Uuid, jenis: &str, uploader: Uuid, status: &str, versi: i32) {
    sqlx::query(
        "INSERT INTO dokumen_berkas (berkas_id, jenis, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, status_verifikasi, diunggah_oleh, versi)
         VALUES ($1, $2, gen_random_uuid()::text, 'f.pdf', 'application/pdf', 1000, decode(repeat('ab', 32), 'hex'), $4::status_verifikasi_dokumen, $3, $5)",
    )
    .bind(berkas).bind(jenis).bind(uploader).bind(status).bind(versi).execute(&d.pool).await.unwrap();
}

fn daftar(hasil: Result<immersion_backend::workflow::HasilAksi, GalatApi>) -> Vec<String> {
    match hasil {
        Err(GalatApi::PrasyaratBelumTerpenuhi(daftar)) => daftar,
        lain => panic!("seharusnya prasyarat belum terpenuhi, dapat {lain:?}"),
    }
}

#[sqlx::test]
async fn dokumen_wajib_dari_aturan_skema_diperiksa_saat_ajukan(pool: PgPool) {
    let d = dunia(pool).await;
    atur(&d, json!({}), json!(["cv", "portofolio"])).await;
    let k = berkas_di(&d, "draf").await;
    let ajukan = || {
        jalan(
            &d,
            Pemicu::Pengguna(&k.mahasiswa),
            Some(&k.mahasiswa),
            k.id,
            Aksi::Ajukan,
            None,
        )
    };

    let belum = daftar(ajukan().await);
    assert_eq!(belum.len(), 2, "{belum:?}");
    assert!(
        belum.iter().any(|b| b.contains("cv")) && belum.iter().any(|b| b.contains("portofolio"))
    );
    // Gagal = tidak ada jejak apa pun (atomik)
    assert_eq!(status_sekarang(&d, k.id).await, "draf");
    assert_eq!(
        hitung(&d, "riwayat_status", k.id).await
            + hitung(&d, "jejak_audit", k.id).await
            + hitung(&d, "antrean_notifikasi", k.id).await,
        0
    );

    dokumen(&d, k.id, "cv", k.mahasiswa.id, "menunggu", 1).await;
    dokumen(&d, k.id, "portofolio", k.mahasiswa.id, "ditolak", 1).await; // yang ditolak tidak dihitung
    let belum = daftar(ajukan().await);
    assert_eq!(belum.len(), 1);
    assert!(belum[0].contains("portofolio"));

    dokumen(&d, k.id, "portofolio", k.mahasiswa.id, "menunggu", 2).await;
    ajukan().await.unwrap();
    assert_eq!(status_sekarang(&d, k.id).await, "diajukan");
}

#[sqlx::test]
async fn syarat_akademik_dibaca_dari_siakad_saat_validasi_kaprodi(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "terverifikasi").await; // IPK 3,50, SKS 90, semester 5, aktif
    let setujui = || {
        jalan(
            &d,
            Pemicu::Pengguna(&d.kaprodi_x),
            Some(&d.kaprodi_x),
            k.id,
            Aksi::SetujuiEligibilitas,
            None,
        )
    };

    atur(
        &d,
        json!({ "ipk_minimum": 3.9, "sks_lulus_minimum": 100, "semester_minimum": 7 }),
        json!([]),
    )
    .await;
    let belum = daftar(setujui().await);
    assert_eq!(belum.len(), 3, "{belum:?}");
    assert!(
        belum.iter().any(|b| b == "IPK 3,5 kurang dari minimum 3,9"),
        "desimal memakai koma: {belum:?}"
    );

    // Batas tepat dianggap lulus
    atur(
        &d,
        json!({ "ipk_minimum": 3.5, "sks_lulus_minimum": 90, "semester_minimum": 5 }),
        json!([]),
    )
    .await;
    setujui().await.unwrap();
}

#[sqlx::test]
async fn mahasiswa_nonaktif_tidak_lolos_eligibilitas(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "terverifikasi").await;
    sqlx::query("UPDATE mahasiswa_siakad SET status_aktif = false WHERE pengguna_id = $1")
        .bind(k.mahasiswa.id)
        .execute(&d.pool)
        .await
        .unwrap();
    let belum = daftar(
        jalan(
            &d,
            Pemicu::Pengguna(&d.kaprodi_x),
            Some(&d.kaprodi_x),
            k.id,
            Aksi::SetujuiEligibilitas,
            None,
        )
        .await,
    );
    assert!(
        belum.iter().any(|b| b.contains("tidak berstatus aktif")),
        "{belum:?}"
    );
}

#[sqlx::test]
async fn syarat_yang_belum_dikenal_menolak_bukan_meloloskan(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "terverifikasi").await;
    atur(&d, json!({ "toefl_minimum": 500 }), json!([])).await;
    let belum = daftar(
        jalan(
            &d,
            Pemicu::Pengguna(&d.kaprodi_x),
            Some(&d.kaprodi_x),
            k.id,
            Aksi::SetujuiEligibilitas,
            None,
        )
        .await,
    );
    assert!(
        belum[0].contains("belum dapat diperiksa otomatis"),
        "{belum:?}"
    );

    atur(&d, json!({ "ipk_minimum": "tinggi" }), json!([])).await;
    let belum = daftar(
        jalan(
            &d,
            Pemicu::Pengguna(&d.kaprodi_x),
            Some(&d.kaprodi_x),
            k.id,
            Aksi::SetujuiEligibilitas,
            None,
        )
        .await,
    );
    assert!(belum[0].contains("bukan angka"), "{belum:?}");

    atur(&d, json!(["salah-format"]), json!([])).await;
    daftar(
        jalan(
            &d,
            Pemicu::Pengguna(&d.kaprodi_x),
            Some(&d.kaprodi_x),
            k.id,
            Aksi::SetujuiEligibilitas,
            None,
        )
        .await,
    );
}

#[sqlx::test]
async fn berkas_tanpa_program_tidak_bisa_diajukan(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "draf").await;
    sqlx::query("UPDATE berkas_immersion SET program_id = NULL WHERE id = $1")
        .bind(k.id)
        .execute(&d.pool)
        .await
        .unwrap();
    let belum = daftar(
        jalan(
            &d,
            Pemicu::Pengguna(&k.mahasiswa),
            Some(&k.mahasiswa),
            k.id,
            Aksi::Ajukan,
            None,
        )
        .await,
    );
    assert!(belum[0].contains("belum memilih program"));
}

// ======================================================= konsistensi tabel

#[sqlx::test]
async fn tabel_transisi_dan_kode_selalu_sinkron(pool: PgPool) {
    // Setiap aksi di tabel dikenal enum Aksi, dan sebaliknya.
    let di_tabel: Vec<String> = sqlx::query_scalar("SELECT DISTINCT aksi FROM transisi_berkas")
        .fetch_all(&pool)
        .await
        .unwrap();
    for a in &di_tabel {
        assert!(
            Aksi::from_str(a).is_ok(),
            "aksi {a} ada di tabel tetapi tidak di enum Aksi"
        );
    }
    for a in Aksi::SEMUA {
        assert!(
            di_tabel.iter().any(|t| t == a.sebagai_str()),
            "{a:?} ada di enum tetapi tidak di tabel"
        );
    }
    // Enum Rust = ENUM PostgreSQL (nama dan urutan)
    let di_db: Vec<String> =
        sqlx::query_scalar("SELECT unnest(enum_range(NULL::status_berkas))::text")
            .fetch_all(&pool)
            .await
            .unwrap();
    let di_kode: Vec<&str> = StatusBerkas::SEMUA
        .iter()
        .map(|s| s.sebagai_str())
        .collect();
    assert_eq!(di_db, di_kode);
}

// ======================================================= notifikasi

#[sqlx::test]
async fn notifikasi_diantre_untuk_pihak_berikutnya_dan_mahasiswa(pool: PgPool) {
    let d = dunia(pool).await;
    let k = berkas_di(&d, "draf").await;

    jalan(
        &d,
        Pemicu::Pengguna(&k.mahasiswa),
        Some(&k.mahasiswa),
        k.id,
        Aksi::Ajukan,
        None,
    )
    .await
    .unwrap();
    let setelah_ajukan: Vec<(String, Option<String>, Option<Uuid>)> =
        sqlx::query_as("SELECT jenis, penerima_peran::text, penerima_pengguna_id FROM antrean_notifikasi WHERE berkas_id = $1 ORDER BY id")
            .bind(k.id).fetch_all(&d.pool).await.unwrap();
    assert_eq!(
        setelah_ajukan,
        vec![(
            "menunggu_tindakan".to_string(),
            Some("staf_biro_immersion".to_string()),
            None
        )],
        "pelaku tidak diberi tahu tentang aksinya sendiri; pihak berikutnya: Staf Biro"
    );

    jalan(
        &d,
        Pemicu::Pengguna(&d.staf),
        Some(&d.staf),
        k.id,
        Aksi::Kembalikan,
        Some("KTP buram"),
    )
    .await
    .unwrap();
    let (jenis, pesan): (String, String) = sqlx::query_as(
        "SELECT jenis, pesan FROM antrean_notifikasi WHERE penerima_pengguna_id = $1",
    )
    .bind(k.mahasiswa.id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(jenis, "dikembalikan");
    assert!(pesan.contains("KTP buram"), "{pesan}");
}

// ======================================================= lewat HTTP

fn cookie_dari(r: &Respons, nama: &str) -> String {
    r.headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|v| {
            v.split(';')
                .next()?
                .strip_prefix(&format!("{nama}="))
                .map(str::to_string)
        })
        .unwrap_or_else(|| panic!("cookie {nama} tidak ada"))
}

async fn masuk(r: &Router, email: &str) -> Sesi {
    let res = kirim(
        r,
        kirim_json(
            "POST",
            "/api/auth/dev/masuk",
            &json!({ "email": email }).to_string(),
        ),
    )
    .await;
    assert_eq!(res.status, 200, "login dev {email}");
    Sesi {
        token: cookie_dari(&res, "sesi"),
        csrf: cookie_dari(&res, "csrf"),
    }
}

fn minta(metode: &str, path: &str, sesi: Option<&Sesi>, body: Option<Value>) -> Request<Body> {
    let mut b = Request::builder().method(metode).uri(path);
    if let Some(s) = sesi {
        b = b.header("cookie", format!("sesi={}; csrf={}", s.token, s.csrf));
        if metode != "GET" {
            b = b.header("x-csrf-token", s.csrf.as_str());
        }
    }
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap()
}

fn nama_aksi(j: &Value) -> Vec<String> {
    let mut v: Vec<String> = j["aksi_tersedia"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["aksi"].as_str().unwrap().to_string())
        .collect();
    v.sort();
    v
}

#[sqlx::test]
async fn get_berkas_memuat_aksi_tersedia_sesuai_peran_dan_cakupan(pool: PgPool) {
    let d = dunia(pool).await;
    let r = bangun_router(status(&d.pool, &[]));
    let k = berkas_di(&d, "draf").await;
    let uri = format!("/api/berkas/{}", k.id);

    let mhs = masuk(&r, &k.mahasiswa.email).await;
    let res = kirim(&r, minta("GET", &uri, Some(&mhs), None)).await;
    assert_eq!(res.status, 200);
    let j = res.json();
    assert_eq!(
        (
            j["status"].as_str(),
            j["status_label"].as_str(),
            j["tahap"].as_i64()
        ),
        (Some("draf"), Some("Draf"), Some(3))
    );
    assert_eq!(j["prodi"], "Prodi X");
    assert_eq!(nama_aksi(&j), ["ajukan", "mundur"]);

    // Kaprodi prodi X boleh melihat, tetapi belum ada aksi miliknya pada status draf
    let kaprodi = masuk(&r, &d.kaprodi_x.email).await;
    let j = kirim(&r, minta("GET", &uri, Some(&kaprodi), None))
        .await
        .json();
    assert_eq!(nama_aksi(&j), Vec::<String>::new());

    // Kepala Biro hanya bisa membatalkan pada draf
    let kepala = masuk(&r, &d.kepala.email).await;
    assert_eq!(
        nama_aksi(
            &kirim(&r, minta("GET", &uri, Some(&kepala), None))
                .await
                .json()
        ),
        ["batalkan"]
    );

    // Di luar cakupan / tanpa sesi / tidak ada
    let lain = masuk(&r, &d.mahasiswa_lain_lpm.email).await; // punya LPM -> bisa baca
    assert_eq!(
        kirim(&r, minta("GET", &uri, Some(&lain), None))
            .await
            .status,
        200
    );
    let k2 = berkas_di(&d, "draf").await;
    let asing = masuk(&r, &k2.mahasiswa.email).await;
    let ditolak = kirim(&r, minta("GET", &uri, Some(&asing), None)).await;
    assert_eq!(
        (
            ditolak.status.as_u16(),
            ditolak.json()["kode"].as_str().unwrap().to_string()
        ),
        (403, "dilarang".to_string())
    );
    assert_eq!(kirim(&r, minta("GET", &uri, None, None)).await.status, 401);
    assert_eq!(
        kirim(
            &r,
            minta(
                "GET",
                &format!("/api/berkas/{}", Uuid::new_v4()),
                Some(&kaprodi),
                None
            )
        )
        .await
        .status,
        404
    );

    // Aksi tersedia mengikuti status dan menyembunyikan aksi yang haram bagi pelakunya
    let k3 = berkas_di(&d, "diajukan").await;
    let staf = masuk(&r, &d.staf.email).await;
    let j = kirim(
        &r,
        minta("GET", &format!("/api/berkas/{}", k3.id), Some(&staf), None),
    )
    .await
    .json();
    assert_eq!(nama_aksi(&j), ["kembalikan", "verifikasi"]);
    let kembalikan = j["aksi_tersedia"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["aksi"] == "kembalikan")
        .unwrap();
    assert_eq!(kembalikan["wajib_alasan"], true);
}

#[sqlx::test]
async fn post_aksi_hanya_menerima_aksi_bukan_status(pool: PgPool) {
    let d = dunia(pool).await;
    let r = bangun_router(status(&d.pool, &[]));
    let k = berkas_di(&d, "draf").await;
    let uri = format!("/api/berkas/{}/aksi", k.id);
    let mhs = masuk(&r, &k.mahasiswa.email).await;

    // Mengirim status = ditolak oleh bentuk body
    let res = kirim(
        &r,
        minta(
            "POST",
            &uri,
            Some(&mhs),
            Some(json!({ "aksi": "ajukan", "status": "berjalan" })),
        ),
    )
    .await;
    assert_eq!(
        (
            res.status.as_u16(),
            res.json()["kode"].as_str().unwrap().to_string()
        ),
        (422, "data_tidak_valid".to_string())
    );
    let res = kirim(
        &r,
        minta(
            "POST",
            &uri,
            Some(&mhs),
            Some(json!({ "status": "berjalan" })),
        ),
    )
    .await;
    assert_eq!(res.status, 422);
    assert_eq!(
        kirim(
            &r,
            minta(
                "POST",
                &uri,
                Some(&mhs),
                Some(json!({ "aksi": "hapus_semua" }))
            )
        )
        .await
        .status,
        422
    );
    assert_eq!(status_sekarang(&d, k.id).await, "draf");

    // CSRF wajib
    let tanpa_csrf = Request::post(&uri)
        .header("cookie", format!("sesi={}; csrf={}", mhs.token, mhs.csrf))
        .header("content-type", "application/json")
        .body(Body::from(r#"{"aksi":"ajukan"}"#))
        .unwrap();
    assert_eq!(
        kirim(&r, tanpa_csrf).await.json()["kode"],
        "csrf_tidak_valid"
    );
    // Tanpa sesi
    assert_eq!(
        kirim(
            &r,
            minta("POST", &uri, None, Some(json!({ "aksi": "ajukan" })))
        )
        .await
        .status,
        401
    );

    // Urutan salah dijawab 409 walau perannya benar (mahasiswa mencoba memverifikasi)
    let salah = kirim(
        &r,
        minta(
            "POST",
            &uri,
            Some(&mhs),
            Some(json!({ "aksi": "verifikasi" })),
        ),
    )
    .await;
    assert_eq!(
        (
            salah.status.as_u16(),
            salah.json()["kode"].as_str().unwrap().to_string()
        ),
        (409, "urutan_tidak_sah".to_string())
    );

    // Berhasil, dan respons memuat ringkasan terbaru
    let ok = kirim(
        &r,
        minta("POST", &uri, Some(&mhs), Some(json!({ "aksi": "ajukan" }))),
    )
    .await;
    assert_eq!(ok.status, 200);
    let j = ok.json();
    assert_eq!(
        (j["status"].as_str(), j["versi"].as_i64()),
        (Some("diajukan"), Some(2))
    );
    assert_eq!(nama_aksi(&j), ["mundur"]);

    // Pelaku tercatat di audit dan riwayat sebagai pengguna yang login
    let (pelaku, peran): (Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT pelaku_id, peran::text FROM jejak_audit WHERE aksi = 'ajukan' AND entitas_id = $1",
    )
    .bind(k.id)
    .fetch_one(&d.pool)
    .await
    .unwrap();
    assert_eq!(
        (pelaku, peran.as_deref()),
        (Some(k.mahasiswa.id), Some("mahasiswa"))
    );
}

#[sqlx::test]
async fn semua_baris_lewat_endpoint_sah_atau_ditolak_sesuai_kategori(pool: PgPool) {
    let d = dunia(pool).await;
    let r = bangun_router(status(&d.pool, &[]));
    let mut sesi: HashMap<String, Sesi> = HashMap::new();
    let (mut sah, mut dicadangkan) = (0, 0);

    for b in &semua_baris(&d.pool).await {
        let k = berkas_di(&d, &b.dari).await;
        let p = pemilik(&d, &k, b).unwrap_or(&d.staf); // baris sistem: coba dengan pengguna biasa
        if p.id != k.mahasiswa.id && !sesi.contains_key(&p.email) {
            let s = sesi_langsung(&d.pool, p.id).await;
            sesi.insert(p.email.clone(), s);
        }
        let sesi_pelaku = if p.id == k.mahasiswa.id {
            Some(&k.sesi)
        } else {
            sesi.get(&p.email)
        };
        let body = json!({ "aksi": b.aksi, "alasan": b.wajib_alasan.then_some("alasan uji") });
        let res = kirim(
            &r,
            minta(
                "POST",
                &format!("/api/berkas/{}/aksi", k.id),
                sesi_pelaku,
                Some(body),
            ),
        )
        .await;

        if b.kategori() == "biasa" {
            assert_eq!(
                res.status,
                200,
                "{}: {:?}",
                b.nama(),
                String::from_utf8_lossy(&res.body)
            );
            assert_eq!(res.json()["status"], b.ke.as_str(), "{}", b.nama());
            sah += 1;
        } else {
            // Gate, sistem, kasus, dan modul tidak bisa dipicu lewat endpoint publik, siapa pun pelakunya
            // (PIC Mitra pada tahap matching dan Biro Kerja Sama tidak dapat melihat berkas: ditolak lebih awal, 403)
            let harapan = if matches!(b.peran.as_deref(), Some("pic_mitra" | "biro_kerja_sama")) {
                (403, "dilarang")
            } else {
                (409, "aksi_tidak_tersedia")
            };
            assert_eq!(
                (
                    res.status.as_u16(),
                    res.json()["kode"].as_str().unwrap().to_string()
                ),
                (harapan.0, harapan.1.to_string()),
                "{}",
                b.nama()
            );
            assert_eq!(status_sekarang(&d, k.id).await, b.dari, "{}", b.nama());
            dicadangkan += 1;
        }
    }
    assert_eq!((sah, dicadangkan), (30, 22));
}

#[sqlx::test]
async fn dua_aksi_serentak_pada_berkas_sama_hanya_satu_yang_berhasil(pool: PgPool) {
    let d = dunia(pool).await;
    let staf2 = pengguna_baru(
        &d.pool,
        "staf2@uji.test",
        "kampus",
        &[("staf_biro_immersion", None, None, None)],
    )
    .await;
    let r = bangun_router(status(&d.pool, &[]));
    let k = berkas_di(&d, "diajukan").await;
    let (s1, s2) = (
        masuk(&r, &d.staf.email).await,
        masuk(&r, &staf2.email).await,
    );
    let uri = format!("/api/berkas/{}/aksi", k.id);

    let (a, b) = tokio::join!(
        kirim(
            &r,
            minta(
                "POST",
                &uri,
                Some(&s1),
                Some(json!({ "aksi": "verifikasi" }))
            )
        ),
        kirim(
            &r,
            minta(
                "POST",
                &uri,
                Some(&s2),
                Some(json!({ "aksi": "verifikasi" }))
            )
        ),
    );
    let mut kode = [a.status.as_u16(), b.status.as_u16()];
    kode.sort();
    assert_eq!(kode, [200, 409], "tepat satu yang menang");
    assert_eq!(hitung(&d, "riwayat_status", k.id).await, 1);
    assert_eq!(status_sekarang(&d, k.id).await, "terverifikasi");
}

/// Sesi untuk pengguna yang sudah ada, dibuat langsung di basis data (satu round-trip, tanpa alur login).
async fn sesi_langsung(pool: &PgPool, pengguna_id: Uuid) -> Sesi {
    let sesi = Sesi {
        token: format!("t{}", Uuid::new_v4().simple()),
        csrf: format!("c{}", Uuid::new_v4().simple()),
    };
    sqlx::query("INSERT INTO sesi (pengguna_id, token_hash, csrf_hash) VALUES ($1, sha256($2::text::bytea), sha256($3::text::bytea))")
        .bind(pengguna_id)
        .bind(&sesi.token)
        .bind(&sesi.csrf)
        .execute(pool)
        .await
        .unwrap();
    sesi
}
