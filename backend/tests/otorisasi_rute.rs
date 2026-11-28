//! Audit otorisasi seluruh rute (Prompt 16). Daftar rute dibaca dari dokumen OpenAPI, sehingga endpoint baru otomatis
//! ikut diperiksa tanpa perlu menambah tes. Dua pemeriksaan:
//! 1. Tanpa sesi, setiap rute selain yang memang publik harus menolak (401, atau 4xx dari pemeriksa bentuk permintaan),
//!    tidak pernah 2xx.
//! 2. Dengan akun yang hanya berperan Biro IT (tanpa wewenang bisnis apa pun), setiap rute harus menolak kecuali daftar
//!    kecil rute yang memang terbuka bagi semua pengguna yang sudah masuk. Setiap pengecualian wajib beralasan.
//!
//! Butuh PostgreSQL.

mod common;

use common::{http::minta, kirim, pengguna_dengan_sesi, status};
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};

/// Rute publik: masuk, keluar, dan pemeriksaan kesehatan. Semuanya tidak membaca data bisnis.
fn publik(path: &str) -> bool {
    path.starts_with("/api/auth/")
        || path == "/api/health"
        || path == "/api/ready"
        || path == "/api/docs/openapi.json"
}

/// Rute yang boleh dijawab 2xx untuk pengguna masuk mana pun. Daftar disaring di server menurut pemilik atau cakupan
/// (akun Biro IT mendapat daftar kosong); isolasinya diuji dengan data nyata di tes modulnya:
/// kasus dan kunjungan (monitoring.rs) serta tugas survei (survei.rs). Preferensi WhatsApp hanya milik sendiri.
const TERBUKA_BAGI_PENGGUNA_MASUK: &[(&str, &str)] = &[
    ("GET", "/api/saya"),
    ("GET", "/api/inbox"),
    ("GET", "/api/saya/whatsapp"),
    ("PUT", "/api/saya/whatsapp"),
    ("GET", "/api/monitoring/kasus"),
    ("GET", "/api/monitoring/kunjungan"),
    ("GET", "/api/outcome/survei/tugas"),
];

/// Layar milik Biro IT sendiri: hanya identitas dan peran (Pengguna dan Peran) serta ringkasan sinkron SIAKAD tanpa data
/// per orang. Penolakan bagi peran lain diuji di pengguna.rs.
const MILIK_BIRO_IT: &[(&str, &str)] = &[
    ("GET", "/api/pengguna"),
    ("GET", "/api/pengguna/pilihan"),
    ("GET", "/api/siakad/sinkron"),
];

async fn daftar_rute(router: &axum::Router) -> Vec<(String, String)> {
    let r = kirim(router, minta("GET", "/api/docs/openapi.json", None, None)).await;
    assert_eq!(r.status, 200);
    let doc: Value = r.json();
    let mut hasil = Vec::new();
    for (path, item) in doc["paths"].as_object().unwrap() {
        for metode in ["get", "post", "put", "patch", "delete"] {
            if item.get(metode).is_some() {
                hasil.push((metode.to_uppercase(), path.clone()));
            }
        }
    }
    hasil.sort();
    hasil
}

fn isi_param(path: &str) -> String {
    let mut s = String::new();
    let mut dalam = false;
    for c in path.chars() {
        match c {
            '{' => {
                dalam = true;
                s.push_str(&Uuid::new_v4().to_string());
            }
            '}' => dalam = false,
            _ if !dalam => s.push(c),
            _ => {}
        }
    }
    s
}

fn badan(metode: &str) -> Option<Value> {
    (metode != "GET" && metode != "DELETE").then(|| serde_json::json!({}))
}

#[sqlx::test(migrations = "./migrations")]
async fn tanpa_sesi_semua_rute_non_publik_ditolak(pool: PgPool) {
    let router = immersion_backend::app::bangun_router(status(&pool, &[]));
    let rute = daftar_rute(&router).await;
    assert!(
        rute.len() > 100,
        "daftar rute terlalu sedikit: {}",
        rute.len()
    );
    let mut pelanggaran = Vec::new();
    for (metode, path) in &rute {
        if publik(path) {
            continue;
        }
        let r = kirim(
            &router,
            minta(metode, &isi_param(path), None, badan(metode)),
        )
        .await;
        // 401 adalah jawaban yang benar. 400/404/405/415/422 berarti permintaan ditolak sebelum menyentuh data.
        if r.status.is_success() || r.status.is_redirection() || r.status == 403 {
            pelanggaran.push(format!("{metode} {path} -> {}", r.status));
        }
    }
    assert!(
        pelanggaran.is_empty(),
        "rute tanpa sesi yang tidak ditolak:\n{}",
        pelanggaran.join("\n")
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn akun_biro_it_tidak_mendapat_data_bisnis_dari_rute_mana_pun(pool: PgPool) {
    let router = immersion_backend::app::bangun_router(status(&pool, &[]));
    let rute = daftar_rute(&router).await;
    let (_, sesi) =
        pengguna_dengan_sesi(&pool, "it@uji.test", "kampus", &[("biro_it", None, None)]).await;
    let mut pelanggaran = Vec::new();
    for (metode, path) in &rute {
        let rute_ini = (metode.as_str(), path.as_str());
        if publik(path)
            || TERBUKA_BAGI_PENGGUNA_MASUK.contains(&rute_ini)
            || MILIK_BIRO_IT.contains(&rute_ini)
        {
            continue;
        }
        let r = kirim(
            &router,
            minta(metode, &isi_param(path), Some(&sesi), badan(metode)),
        )
        .await;
        if r.status.is_success() {
            pelanggaran.push(format!("{metode} {path} -> {}", r.status));
        }
    }
    assert!(
        pelanggaran.is_empty(),
        "rute yang menjawab 2xx untuk akun tanpa wewenang bisnis:\n{}",
        pelanggaran.join("\n")
    );
}
