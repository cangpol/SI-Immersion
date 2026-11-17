//! Langkah penutup yang sama untuk semua jalur login (SSO, mitra, pengembangan): buat sesi,
//! catat audit, pasang cookie.

use axum::{
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgConnection};

use super::sesi::{self, SesiBaru};
use crate::{
    audit::{self, Entri},
    konteks::{KonteksPermintaan, Pelaku},
};

pub fn agen_pengguna(headers: &HeaderMap) -> Option<&str> {
    headers.get("user-agent").and_then(|v| v.to_str().ok())
}

/// Membuat sesi dan mencatat audit `masuk` di transaksi milik pemanggil.
pub async fn mulai_sesi(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna_id: Uuid,
    metode: &str,
    agen: Option<&str>,
) -> Result<SesiBaru, sqlx::Error> {
    let baru = sesi::buat(tx, pengguna_id, konteks.ip, agen).await?;
    // Saat login, middleware belum melihat sesi: pelaku diisi di sini agar audit mencatat siapa yang masuk.
    let konteks = KonteksPermintaan {
        pelaku: Some(Pelaku { pengguna_id }),
        ..konteks.clone()
    };
    audit::catat(
        tx,
        &konteks,
        Entri {
            aksi: "masuk",
            entitas: "sesi",
            entitas_id: Some(baru.sesi_id),
            peran: None,
            nilai_lama: None,
            nilai_baru: Some(json!({ "metode": metode })),
            alasan: None,
        },
    )
    .await?;
    Ok(baru)
}

/// Catatan audit untuk peristiwa login yang gagal: pelakunya belum terbukti, jadi pelaku NULL
/// dan akun yang dituju dicatat sebagai entitas.
pub async fn catat_peristiwa_akun(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    aksi: &str,
    pengguna_id: Uuid,
    rincian: Value,
) -> Result<(), sqlx::Error> {
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi,
            entitas: "pengguna",
            entitas_id: Some(pengguna_id),
            peran: None,
            nilai_lama: None,
            nilai_baru: Some(rincian),
            alasan: None,
        },
    )
    .await
}

/// Respons JSON dengan cookie sesi + CSRF terpasang.
pub fn respons_login(baru: &SesiBaru, secure: bool, isi: Value) -> Response {
    let mut res = Json(isi).into_response();
    sesi::pasang_cookie_login(res.headers_mut(), baru, secure);
    res
}

/// Respons JSON yang membersihkan cookie sesi dan CSRF (logout).
pub fn respons_login_kosong(secure: bool, isi: Value) -> Response {
    let mut res = Json(isi).into_response();
    sesi::hapus_cookie(res.headers_mut(), secure);
    res
}
