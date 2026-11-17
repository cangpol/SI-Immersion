//! Tes M4: impor cermin SIAKAD. Butuh PostgreSQL dengan role immersion_sinkron (deploy/initdb/01-roles.sh).
//! Impor dijalankan dengan role `immersion_sinkron` sungguhan, jadi hak aksesnya ikut teruji.

use immersion_backend::jobs::siakad::{impor, BacaanSiakad, GalatImpor, SiakadSource, SumberCsv};
use sqlx::{postgres::PgPoolOptions, types::Uuid, PgPool};

const JUDUL: &str = "nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif";

/// Pool yang semua sambungannya `SET ROLE immersion_sinkron`: persis hak job impor di produksi.
async fn pool_sinkron(pool: &PgPool) -> PgPool {
    let ada: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_sinkron')",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(
        ada,
        "role immersion_sinkron belum ada: lihat README bagian Basis data"
    );
    PgPoolOptions::new()
        .max_connections(2)
        .after_connect(|c, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE immersion_sinkron").execute(c).await?;
                Ok(())
            })
        })
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap()
}

async fn buat_prodi(pool: &PgPool) {
    for (k, n) in [("TI", "Teknik Informatika"), ("MJ", "Manajemen")] {
        sqlx::query("INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, $2, 'Fakultas Tes')")
            .bind(k)
            .bind(n)
            .execute(pool)
            .await
            .unwrap();
    }
}

fn folder_baru() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("siakad-tes-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[sqlx::test]
async fn impor_membuat_lalu_idempoten_lalu_memperbarui(pool: PgPool) {
    buat_prodi(&pool).await;
    let sinkron = pool_sinkron(&pool).await;
    let dir = folder_baru();
    let sumber = SumberCsv {
        folder: dir.clone(),
    };

    std::fs::write(
        dir.join("siakad-2026-11-01.csv"),
        format!("{JUDUL}\n2201,Ani,TI,5,\"3,75\",100,aktif\n2202,Budi,MJ,6,3.10,110,1\n"),
    )
    .unwrap();
    let h = impor(&sinkron, &sumber).await.unwrap();
    assert_eq!((h.dibuat, h.diperbarui, h.tetap), (2, 0, 0));
    assert!(h.ditolak.is_empty());
    let ipk: String =
        sqlx::query_scalar("SELECT ipk::text FROM mahasiswa_siakad WHERE nim = '2201'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ipk, "3.75");

    // Akun login yang sudah ditautkan tidak boleh tersentuh oleh impor.
    let pengguna: Uuid = sqlx::query_scalar(
        "INSERT INTO pengguna (tipe, email, nama) VALUES ('kampus', 'ani@contoh.test', 'Ani') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE mahasiswa_siakad SET pengguna_id = $1 WHERE nim = '2201'")
        .bind(pengguna)
        .execute(&pool)
        .await
        .unwrap();

    // Ulang dengan data sama: tidak ada yang berubah, tidak ada audit baru.
    let audit_sebelum: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'sinkron_siakad'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let h = impor(&sinkron, &sumber).await.unwrap();
    assert_eq!((h.dibuat, h.diperbarui, h.tetap), (0, 0, 2));
    let audit_sesudah: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jejak_audit WHERE aksi = 'sinkron_siakad'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((audit_sebelum, audit_sesudah), (1, 1));

    // Berkas yang lebih baru: IPK Ani naik, Cici baru.
    std::fs::write(
        dir.join("siakad-2026-11-02.csv"),
        format!("{JUDUL}\n2201,Ani,TI,6,3.80,110,aktif\n2202,Budi,MJ,6,3.10,110,1\n2203,Cici,TI,3,3.50,50,1\n"),
    )
    .unwrap();
    let h = impor(&sinkron, &sumber).await.unwrap();
    assert_eq!((h.dibuat, h.diperbarui, h.tetap), (1, 1, 1));
    let (ipk, sem, tertaut): (String, i16, Option<Uuid>) = sqlx::query_as(
        "SELECT ipk::text, semester, pengguna_id FROM mahasiswa_siakad WHERE nim = '2201'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((ipk.as_str(), sem, tertaut), ("3.80", 6, Some(pengguna)));
    let (aksi, nilai): (String, serde_json::Value) = sqlx::query_as(
        "SELECT aksi, nilai_baru FROM jejak_audit WHERE aksi = 'sinkron_siakad' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(aksi, "sinkron_siakad");
    assert_eq!(nilai["dibuat"], 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[sqlx::test]
async fn baris_tidak_sah_dan_prodi_tak_dikenal_dilaporkan_yang_sah_tetap_masuk(pool: PgPool) {
    buat_prodi(&pool).await;
    let sinkron = pool_sinkron(&pool).await;
    let dir = folder_baru();
    std::fs::write(
        dir.join("a.csv"),
        format!("{JUDUL}\n1,Ani,TI,5,3.5,100,1\n2,Budi,XX,5,3.5,100,1\n3,Cici,TI,5,9,100,1\n"),
    )
    .unwrap();
    let h = impor(
        &sinkron,
        &SumberCsv {
            folder: dir.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(h.dibuat, 1);
    assert_eq!(h.ditolak.len(), 2);
    assert_eq!(h.ditolak[0].nomor, 3);
    assert!(h.ditolak[0].alasan.contains("kode_prodi \"XX\""));
    assert_eq!(h.ditolak[1].nomor, 4);
    assert!(h.ditolak[1].alasan.contains("IPK"));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM mahasiswa_siakad")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[sqlx::test]
async fn folder_kosong_bukan_galat_dan_berkas_salah_judul_ditolak_utuh(pool: PgPool) {
    buat_prodi(&pool).await;
    let sinkron = pool_sinkron(&pool).await;
    let dir = folder_baru();
    let sumber = SumberCsv {
        folder: dir.clone(),
    };
    let h = impor(&sinkron, &sumber).await.unwrap();
    assert_eq!(h.sumber, None);

    std::fs::write(dir.join("a.csv"), "nim,nama\n1,Ani\n").unwrap();
    let e = impor(&sinkron, &sumber).await.unwrap_err();
    assert!(e.to_string().contains("kode_prodi"), "{e}");

    let hilang = SumberCsv {
        folder: dir.join("tidak-ada"),
    };
    assert!(impor(&sinkron, &hilang)
        .await
        .unwrap_err()
        .to_string()
        .contains("SIAKAD_CSV_DIR"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Sumber lain (kelak API SIAKAD) cukup mengimplementasikan trait; `impor` tidak berubah.
struct SumberTiruan;
impl SiakadSource for SumberTiruan {
    async fn baca(&self) -> Result<Option<BacaanSiakad>, GalatImpor> {
        Ok(Some(immersion_backend::jobs::siakad::urai_csv(
            "api",
            &format!("{JUDUL}\n9,Dewi,TI,7,3.9,120,aktif\n"),
        )?))
    }
}

#[sqlx::test]
async fn sumber_lain_lewat_trait_yang_sama(pool: PgPool) {
    buat_prodi(&pool).await;
    let sinkron = pool_sinkron(&pool).await;
    let h = impor(&sinkron, &SumberTiruan).await.unwrap();
    assert_eq!((h.sumber.as_deref(), h.dibuat), (Some("api"), 1));
}

#[sqlx::test]
async fn hak_role_sinkron_dan_app_pada_cermin(pool: PgPool) {
    buat_prodi(&pool).await;
    let sinkron = pool_sinkron(&pool).await;
    let prodi: Uuid = sqlx::query_scalar("SELECT id FROM prodi LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    // Role sinkron: boleh tulis cermin, tidak boleh hapus, tidak boleh mengubah prodi.
    sqlx::query("INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif) VALUES ('7', 'X', $1, 1, 3, 0, true)")
        .bind(prodi).execute(&sinkron).await.expect("sinkron boleh INSERT");
    assert!(sqlx::query("DELETE FROM mahasiswa_siakad")
        .execute(&sinkron)
        .await
        .is_err());
    assert!(sqlx::query("UPDATE prodi SET nama = 'Z'")
        .execute(&sinkron)
        .await
        .is_err());
    assert!(sqlx::query("SELECT 1 FROM pengguna")
        .execute(&sinkron)
        .await
        .is_err());

    // Role aplikasi: tetap tidak boleh menulis cermin.
    let mut app = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE immersion_app")
        .execute(&mut *app)
        .await
        .unwrap();
    let galat = sqlx::query("UPDATE mahasiswa_siakad SET ipk = 4")
        .execute(&mut *app)
        .await
        .unwrap_err();
    assert_eq!(
        galat.as_database_error().and_then(|d| d.code()).as_deref(),
        Some("42501")
    );
}
