//! Tes integrasi fondasi backend: format galat, middleware, dan pencatatan audit.
//! Butuh PostgreSQL (lihat tests/basis_data.rs untuk cara menjalankan).

mod common;

use axum::{
    body::Body,
    extract::{Path, State},
    http::Request,
    routing::{post, put},
    Json, Router,
};
use common::{get, kirim, kirim_json, status, tangkap_log};
use immersion_backend::{
    app::{rakit, Status},
    audit::{self, Entri},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgPool};

// ------------------------------------------------------------ rute uji
// Rute ini hanya ada di kode tes; produksi memakai `bangun_router` tanpa rute tambahan.

#[derive(Deserialize)]
struct UbahNama {
    nama: String,
}

#[derive(Deserialize)]
struct BuatProdi {
    kode: String,
}

/// Contoh pola yang benar: baca nilai lama, ubah, catat audit, commit: semuanya satu transaksi.
async fn ubah_prodi(
    State(s): State<Status>,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<UbahNama>,
) -> Result<Json<Value>, GalatApi> {
    let mut tx = s.db.begin().await?;
    let lama: Value =
        sqlx::query_scalar("SELECT to_jsonb(p) FROM prodi p WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    let baru: Value =
        sqlx::query_scalar("UPDATE prodi SET nama = $2 WHERE id = $1 RETURNING to_jsonb(prodi)")
            .bind(id)
            .bind(&b.nama)
            .fetch_one(&mut *tx)
            .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_nama",
            entitas: "prodi",
            entitas_id: Some(id),
            peran: None,
            nilai_lama: Some(lama),
            nilai_baru: Some(baru),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

/// Mengubah dan mencatat audit, lalu gagal sebelum commit: keduanya harus batal.
async fn ubah_lalu_gagal(
    State(s): State<Status>,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, GalatApi> {
    let mut tx = s.db.begin().await?;
    sqlx::query("UPDATE prodi SET nama = 'TIDAK BOLEH TERSIMPAN' WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_nama",
            entitas: "prodi",
            entitas_id: Some(id),
            peran: None,
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    Err(GalatApi::Internal) // tx dilepas tanpa commit -> rollback
}

/// Pelanggaran pola: mengubah data tanpa memanggil audit::catat.
async fn ubah_tanpa_audit(
    State(s): State<Status>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, GalatApi> {
    sqlx::query("UPDATE prodi SET nama = 'diam-diam' WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn buat_prodi(
    State(s): State<Status>,
    JsonAman(b): JsonAman<BuatProdi>,
) -> Result<Json<Value>, GalatApi> {
    sqlx::query(
        "INSERT INTO prodi (kode, nama, fakultas) VALUES ($1, 'Prodi Uji', 'Fakultas Uji')",
    )
    .bind(&b.kode)
    .execute(&s.db)
    .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn panik() -> Json<Value> {
    panic!("rahasia internal: jangan sampai bocor ke klien");
}

fn rute_uji() -> Router<Status> {
    Router::new()
        .route("/api/uji/prodi", post(buat_prodi))
        .route("/api/uji/prodi/{id}", put(ubah_prodi))
        .route("/api/uji/prodi/{id}/gagal", put(ubah_lalu_gagal))
        .route("/api/uji/prodi/{id}/diam", put(ubah_tanpa_audit))
        .route("/api/uji/panik", axum::routing::get(panik))
}

fn router(pool: &PgPool, ubah: &[(&str, &str)]) -> Router {
    rakit(status(pool, ubah), rute_uji())
}

async fn prodi_baru(pool: &PgPool, nama: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO prodi (kode, nama, fakultas) VALUES (gen_random_uuid()::text, $1, 'F') RETURNING id")
        .bind(nama)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn kunci_json(v: &Value) -> Vec<&str> {
    let mut k: Vec<&str> = v
        .as_object()
        .expect("objek JSON")
        .keys()
        .map(String::as_str)
        .collect();
    k.sort();
    k
}

// ----------------------------------------------------------- format galat

#[sqlx::test]
async fn galat_404_berformat_kode_dan_pesan(pool: PgPool) {
    let r = kirim(&router(&pool, &[]), get("/api/tidak-ada")).await;
    assert_eq!(r.status, 404);
    assert!(r
        .header("content-type")
        .unwrap()
        .starts_with("application/json"));
    let j = r.json();
    assert_eq!(kunci_json(&j), ["kode", "pesan"]);
    assert_eq!(j["kode"], "tidak_ditemukan");
    assert!(!j["pesan"].as_str().unwrap().is_empty());
}

#[sqlx::test]
async fn galat_405_mempertahankan_header_allow(pool: PgPool) {
    let r = kirim(
        &router(&pool, &[]),
        Request::delete("/api/health").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(r.status, 405);
    assert_eq!(r.json()["kode"], "metode_tidak_diizinkan");
    assert!(r.header("allow").unwrap().contains("GET"));
}

#[sqlx::test]
async fn json_rusak_400_json_salah_tipe_422_tanpa_content_type_415(pool: PgPool) {
    let r = router(&pool, &[]);
    let id = Uuid::new_v4();
    let uri = format!("/api/uji/prodi/{id}");

    let rusak = kirim(&r, kirim_json("PUT", &uri, "{bukan json")).await;
    assert_eq!(rusak.status, 400);
    assert_eq!(rusak.json()["kode"], "permintaan_tidak_valid");

    let salah_tipe = kirim(&r, kirim_json("PUT", &uri, r#"{"nama": 5}"#)).await;
    assert_eq!(salah_tipe.status, 422);
    assert_eq!(salah_tipe.json()["kode"], "data_tidak_valid");
    assert_eq!(kunci_json(&salah_tipe.json()), ["kode", "pesan"]);

    let tanpa_tipe = kirim(
        &r,
        Request::put(&uri)
            .body(Body::from(r#"{"nama":"x"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(tanpa_tipe.status, 415);
    assert_eq!(tanpa_tipe.json()["kode"], "jenis_isi_tidak_didukung");
}

#[sqlx::test]
async fn body_melebihi_batas_413(pool: PgPool) {
    let r = router(&pool, &[("MAX_BODY_BYTES", "1024")]);
    let besar = format!(r#"{{"kode":"{}"}}"#, "x".repeat(5000));

    // Tanpa Content-Length: batas ditegakkan saat body dibaca
    let a = kirim(&r, kirim_json("POST", "/api/uji/prodi", &besar)).await;
    assert_eq!(a.status, 413);
    assert_eq!(a.json()["kode"], "isi_terlalu_besar");
    assert_eq!(kunci_json(&a.json()), ["kode", "pesan"]);

    // Dengan Content-Length: ditolak sebelum body dibaca
    let b = kirim(
        &r,
        Request::post("/api/uji/prodi")
            .header("content-type", "application/json")
            .header("content-length", besar.len().to_string())
            .body(Body::from(besar))
            .unwrap(),
    )
    .await;
    assert_eq!(b.status, 413);
    assert_eq!(b.json()["kode"], "isi_terlalu_besar");
}

#[sqlx::test]
async fn pembatas_laju_429_dengan_retry_after(pool: PgPool) {
    let r = router(&pool, &[("RATE_LIMIT_PER_MENIT", "3")]);
    for _ in 0..3 {
        assert_eq!(kirim(&r, get("/api/health")).await.status, 200);
    }
    let ditolak = kirim(&r, get("/api/health")).await;
    assert_eq!(ditolak.status, 429);
    assert_eq!(ditolak.json()["kode"], "terlalu_banyak_permintaan");
    assert_eq!(kunci_json(&ditolak.json()), ["kode", "pesan"]);
    let tunggu: u64 = ditolak
        .header("retry-after")
        .expect("Retry-After")
        .parse()
        .unwrap();
    assert!(tunggu >= 1);
}

#[sqlx::test]
async fn pembatas_laju_per_ip_klien_di_belakang_proxy(pool: PgPool) {
    let r = router(
        &pool,
        &[("RATE_LIMIT_PER_MENIT", "1"), ("TRUST_PROXY", "true")],
    );
    let dari = |ip: &str| {
        Request::get("/api/health")
            .header("x-forwarded-for", ip)
            .body(Body::empty())
            .unwrap()
    };

    assert_eq!(kirim(&r, dari("203.0.113.1")).await.status, 200);
    assert_eq!(kirim(&r, dari("203.0.113.1")).await.status, 429);
    // IP lain punya ember sendiri
    assert_eq!(kirim(&r, dari("203.0.113.2")).await.status, 200);
    // Klien tidak bisa menghindar dengan memalsukan entri awal X-Forwarded-For: yang dipakai entri terakhir (tulisan proxy)
    assert_eq!(kirim(&r, dari("1.2.3.4, 203.0.113.1")).await.status, 429);
}

#[sqlx::test]
async fn x_forwarded_for_diabaikan_bila_proxy_tidak_dipercaya(pool: PgPool) {
    let r = router(&pool, &[("RATE_LIMIT_PER_MENIT", "1")]);
    let dari = |ip: &str| {
        Request::get("/api/health")
            .header("x-forwarded-for", ip)
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(kirim(&r, dari("203.0.113.1")).await.status, 200);
    // Header palsu tidak memberi ember baru
    assert_eq!(kirim(&r, dari("203.0.113.99")).await.status, 429);
}

#[sqlx::test]
async fn pelanggaran_unique_menjadi_409_tanpa_membocorkan_detail_sql(pool: PgPool) {
    let r = router(&pool, &[]);
    let body = r#"{"kode":"DUP"}"#;
    assert_eq!(
        kirim(&r, kirim_json("POST", "/api/uji/prodi", body))
            .await
            .status,
        200
    );
    let kedua = kirim(&r, kirim_json("POST", "/api/uji/prodi", body)).await;
    assert_eq!(kedua.status, 409);
    assert_eq!(kedua.json()["kode"], "konflik");
    let teks = String::from_utf8_lossy(&kedua.body).to_lowercase();
    for bocor in [
        "prodi_kode_key",
        "duplicate",
        "violates",
        "sqlx",
        "constraint",
    ] {
        assert!(
            !teks.contains(bocor),
            "respons membocorkan '{bocor}': {teks}"
        );
    }
}

#[sqlx::test]
async fn panic_di_handler_menjadi_500_tanpa_membocorkan_pesan(pool: PgPool) {
    let r = kirim(&router(&pool, &[]), get("/api/uji/panik")).await;
    assert_eq!(r.status, 500);
    assert_eq!(r.json()["kode"], "kesalahan_server");
    assert!(!String::from_utf8_lossy(&r.body).contains("rahasia internal"));
}

// -------------------------------------------------------------- middleware

#[sqlx::test]
async fn request_id_dibuat_dipakai_ulang_atau_diganti(pool: PgPool) {
    let r = router(&pool, &[]);

    let otomatis = kirim(&r, get("/api/health")).await;
    Uuid::parse_str(otomatis.header("x-request-id").expect("X-Request-Id")).expect("UUID");

    let dari_klien = kirim(
        &r,
        Request::get("/api/health")
            .header("x-request-id", "abc-123_x.9")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(dari_klien.header("x-request-id"), Some("abc-123_x.9"));

    for buruk in ["ada spasi", &"x".repeat(65), "<script>"] {
        let res = kirim(
            &r,
            Request::get("/api/health")
                .header("x-request-id", buruk)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let id = res.header("x-request-id").unwrap();
        assert_ne!(id, buruk);
        Uuid::parse_str(id).expect("diganti UUID baru");
    }

    // Juga ada pada respons galat
    assert!(kirim(&r, get("/api/tidak-ada"))
        .await
        .header("x-request-id")
        .is_some());
}

#[sqlx::test]
async fn header_keamanan_ada_di_semua_respons_termasuk_galat(pool: PgPool) {
    let r = router(&pool, &[("RATE_LIMIT_PER_MENIT", "2")]);
    let ok = kirim(&r, get("/api/health")).await;
    let galat = kirim(&r, get("/api/tidak-ada")).await;
    let dibatasi = kirim(&r, get("/api/health")).await;
    assert_eq!(dibatasi.status, 429);

    for res in [&ok, &galat, &dibatasi] {
        assert_eq!(res.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(res.header("referrer-policy"), Some("no-referrer"));
        assert!(res
            .header("content-security-policy")
            .unwrap()
            .contains("frame-ancestors 'none'"));
        assert!(res
            .header("strict-transport-security")
            .unwrap()
            .contains("max-age="));
    }
}

#[sqlx::test]
async fn hsts_bisa_dimatikan(pool: PgPool) {
    let r = kirim(
        &router(&pool, &[("HSTS_AKTIF", "false")]),
        get("/api/health"),
    )
    .await;
    assert!(r.header("strict-transport-security").is_none());
    assert_eq!(r.header("x-content-type-options"), Some("nosniff"));
}

#[sqlx::test]
async fn cors_hanya_untuk_origin_frontend(pool: PgPool) {
    let r = router(&pool, &[]);
    let preflight = |origin: &str| {
        Request::options("/api/uji/prodi")
            .header("origin", origin)
            .header("access-control-request-method", "POST")
            .header(
                "access-control-request-headers",
                "content-type,x-csrf-token",
            )
            .body(Body::empty())
            .unwrap()
    };

    let sah = kirim(&r, preflight("http://localhost:5173")).await;
    assert_eq!(
        sah.header("access-control-allow-origin"),
        Some("http://localhost:5173")
    );
    assert_eq!(sah.header("access-control-allow-credentials"), Some("true"));
    assert!(sah
        .header("access-control-allow-headers")
        .unwrap()
        .contains("x-csrf-token"));

    let asing = kirim(&r, preflight("https://jahat.example")).await;
    assert!(asing.header("access-control-allow-origin").is_none());

    let get_asing = kirim(
        &r,
        Request::get("/api/health")
            .header("origin", "https://jahat.example")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(get_asing.header("access-control-allow-origin").is_none());
}

#[sqlx::test]
async fn openapi_di_alamat_baru(pool: PgPool) {
    let r = router(&pool, &[]);
    let j = kirim(&r, get("/api/docs/openapi.json")).await;
    assert_eq!(j.status, 200);
    let dok = j.json();
    assert!(dok["paths"]["/api/health"].is_object());
    assert!(dok["paths"]["/api/ready"].is_object());
    assert_eq!(
        kunci_json(&dok["components"]["schemas"]["BodyGalat"]["properties"]),
        ["kode", "pesan"]
    );
    assert_eq!(
        kirim(&r, get("/api/openapi.json")).await.status,
        404,
        "alamat lama tidak boleh ada (satu pintu)"
    );
}

// ------------------------------------------------------------------- audit

#[sqlx::test]
async fn audit_mencatat_pelaku_waktu_aksi_entitas_nilai_lama_dan_baru(pool: PgPool) {
    let id = prodi_baru(&pool, "Nama Lama").await;
    let r = router(&pool, &[("TRUST_PROXY", "true")]);

    let req = Request::put(format!("/api/uji/prodi/{id}"))
        .header("content-type", "application/json")
        .header("x-request-id", "audit-uji-1")
        .header("x-forwarded-for", "198.51.100.7, 203.0.113.9")
        .body(Body::from(r#"{"nama":"Nama Baru"}"#))
        .unwrap();
    let res = kirim(&r, req).await;
    assert_eq!(res.status, 200);

    type Baris = (
        String,
        String,
        Option<Uuid>,
        Value,
        Value,
        Option<Uuid>,
        Option<String>,
        Option<String>,
        bool,
    );
    let baris: Vec<Baris> =
        sqlx::query_as(
            "SELECT aksi, entitas, entitas_id, nilai_lama, nilai_baru, pelaku_id, id_permintaan, host(ip),
                    (waktu <= now() AND waktu > now() - interval '1 minute')
             FROM jejak_audit",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(baris.len(), 1, "tepat satu catatan audit");
    let (aksi, entitas, entitas_id, lama, baru, pelaku, id_permintaan, ip, waktu_wajar) = &baris[0];
    assert_eq!((aksi.as_str(), entitas.as_str()), ("ubah_nama", "prodi"));
    assert_eq!(*entitas_id, Some(id));
    assert_eq!(lama["nama"], "Nama Lama");
    assert_eq!(baru["nama"], "Nama Baru");
    assert!(
        pelaku.is_none(),
        "belum ada autentikasi: pelaku NULL = sistem"
    );
    assert_eq!(id_permintaan.as_deref(), Some("audit-uji-1"));
    assert_eq!(
        ip.as_deref(),
        Some("203.0.113.9"),
        "IP dari entri terakhir X-Forwarded-For"
    );
    assert!(*waktu_wajar, "waktu dari server database");

    let nama: String = sqlx::query_scalar("SELECT nama FROM prodi WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(nama, "Nama Baru");
}

#[sqlx::test]
async fn id_audit_sama_dengan_id_di_header_respons(pool: PgPool) {
    let id = prodi_baru(&pool, "A").await;
    let res = kirim(
        &router(&pool, &[]),
        kirim_json("PUT", &format!("/api/uji/prodi/{id}"), r#"{"nama":"B"}"#),
    )
    .await;
    let dari_header = res.header("x-request-id").unwrap().to_string();
    let di_audit: String = sqlx::query_scalar("SELECT id_permintaan FROM jejak_audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(dari_header, di_audit);
}

#[sqlx::test]
async fn audit_ikut_batal_bila_perubahan_dibatalkan(pool: PgPool) {
    let id = prodi_baru(&pool, "Tetap").await;
    let res = kirim(
        &router(&pool, &[]),
        kirim_json("PUT", &format!("/api/uji/prodi/{id}/gagal"), "{}"),
    )
    .await;
    assert_eq!(res.status, 500);

    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM jejak_audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        jumlah, 0,
        "tidak ada catatan audit untuk perubahan yang batal"
    );
    let nama: String = sqlx::query_scalar("SELECT nama FROM prodi WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(nama, "Tetap");
}

#[sqlx::test]
async fn jaring_pengaman_melaporkan_mutasi_tanpa_audit(pool: PgPool) {
    let (log, _guard) = tangkap_log();
    let id = prodi_baru(&pool, "A").await;
    let r = router(&pool, &[]);

    // GET tidak mengubah data: tidak dilaporkan
    kirim(&r, get("/api/health")).await;
    assert!(!log.teks().contains("tanpa catatan jejak_audit"));

    // Mutasi yang benar (dengan audit): tidak dilaporkan
    kirim(
        &r,
        kirim_json("PUT", &format!("/api/uji/prodi/{id}"), r#"{"nama":"B"}"#),
    )
    .await;
    assert!(
        !log.teks().contains("tanpa catatan jejak_audit"),
        "{}",
        log.teks()
    );

    // Mutasi tanpa audit: dilaporkan sebagai ERROR lengkap dengan id permintaan
    let res = kirim(
        &r,
        Request::put(format!("/api/uji/prodi/{id}/diam"))
            .header("x-request-id", "tanpa-audit-1")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(res.status, 200);
    let teks = log.teks();
    assert!(teks.contains("tanpa catatan jejak_audit"), "{teks}");
    assert!(teks.contains("tanpa-audit-1"), "{teks}");
}

#[sqlx::test]
async fn log_tidak_memuat_query_string(pool: PgPool) {
    let (log, _guard) = tangkap_log();
    kirim(&router(&pool, &[]), get("/api/health?token=RAHASIA123")).await;
    let teks = log.teks();
    assert!(teks.contains("/api/health"), "{teks}");
    assert!(!teks.contains("RAHASIA123"), "{teks}");
}
