//! Sesi server-side. Cookie hanya membawa token acak; database menyimpan hash-nya (SHA-256),
//! sehingga kebocoran tabel `sesi` tidak membocorkan sesi yang aktif.

use std::net::IpAddr;

use axum::http::{header, HeaderMap, HeaderValue};
use rand::Rng;
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgConnection};

pub const COOKIE_SESI: &str = "sesi";
/// Cookie kedua yang BOLEH dibaca JavaScript: nilainya dikirim balik sebagai header X-CSRF-Token.
pub const COOKIE_CSRF: &str = "csrf";
pub const MASA_SESI_DETIK: u32 = 8 * 60 * 60;
/// Pengikat login SSO ke browser yang memulainya; hanya dikirim ke rute SSO.
pub const COOKIE_STATE_SSO: &str = "sso_state";
const JALUR_SSO: &str = "/api/auth/oidc";
/// Sama dengan masa berlaku baris `login_oidc` (bawaan kolom `kedaluwarsa_pada`).
const MASA_STATE_SSO_DETIK: u32 = 10 * 60;

pub fn token_acak() -> String {
    let mut b = [0u8; 32];
    rand::rng().fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// Perbandingan waktu-tetap untuk hash yang sama panjang.
pub fn sama_waktu_tetap(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub struct SesiBaru {
    pub sesi_id: Uuid,
    pub token: String,
    pub csrf: String,
}

/// Membuat sesi baru. Token selalu dibuat server (tidak pernah dari klien) sehingga session fixation tidak mungkin.
pub async fn buat(
    koneksi: &mut PgConnection,
    pengguna_id: Uuid,
    ip: Option<IpAddr>,
    agen: Option<&str>,
) -> Result<SesiBaru, sqlx::Error> {
    let token = token_acak();
    let csrf = token_acak();
    let token_hash = hash_token(&token);
    let csrf_hash = hash_token(&csrf);
    let ip = ip.map(|i| i.to_string());
    let agen = agen.map(|a| a.chars().take(300).collect::<String>());

    let sesi_id = sqlx::query_scalar!(
        "INSERT INTO sesi (pengguna_id, token_hash, csrf_hash, ip, agen_pengguna)
         VALUES ($1, $2, $3, $4::text::inet, $5)
         RETURNING id",
        pengguna_id,
        &token_hash[..],
        &csrf_hash[..],
        ip,
        agen,
    )
    .fetch_one(koneksi)
    .await?;
    Ok(SesiBaru {
        sesi_id,
        token,
        csrf,
    })
}

/// Nilai cookie dari header `Cookie`.
pub fn baca_cookie(headers: &HeaderMap, nama: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|bagian| bagian.trim().split_once('='))
        .find(|(k, _)| *k == nama)
        .map(|(_, v)| v.to_string())
}

fn cookie(
    nama: &str,
    nilai: &str,
    jalur: &str,
    http_only: bool,
    secure: bool,
    max_age: u32,
) -> HeaderValue {
    let mut s = format!("{nama}={nilai}; Path={jalur}; SameSite=Lax; Max-Age={max_age}");
    if http_only {
        s.push_str("; HttpOnly");
    }
    if secure {
        s.push_str("; Secure");
    }
    HeaderValue::from_str(&s).expect("cookie hanya berisi karakter aman")
}

/// Memasang cookie sesi (HttpOnly) dan cookie CSRF (terbaca JS) pada respons login.
pub fn pasang_cookie_login(headers: &mut HeaderMap, baru: &SesiBaru, secure: bool) {
    headers.append(
        header::SET_COOKIE,
        cookie(COOKIE_SESI, &baru.token, "/", true, secure, MASA_SESI_DETIK),
    );
    headers.append(
        header::SET_COOKIE,
        cookie(COOKIE_CSRF, &baru.csrf, "/", false, secure, MASA_SESI_DETIK),
    );
}

pub fn hapus_cookie(headers: &mut HeaderMap, secure: bool) {
    headers.append(
        header::SET_COOKIE,
        cookie(COOKIE_SESI, "", "/", true, secure, 0),
    );
    headers.append(
        header::SET_COOKIE,
        cookie(COOKIE_CSRF, "", "/", false, secure, 0),
    );
}

fn cookie_state_sso(state: &str, secure: bool, max_age: u32) -> HeaderValue {
    cookie(COOKIE_STATE_SSO, state, JALUR_SSO, true, secure, max_age)
}

/// Mengikat `state` SSO ke browser yang memulai login. `SameSite=Lax` tetap mengirimnya pada pengalihan GET dari IdP.
pub fn pasang_cookie_state_sso(headers: &mut HeaderMap, state: &str, secure: bool) {
    headers.append(
        header::SET_COOKIE,
        cookie_state_sso(state, secure, MASA_STATE_SSO_DETIK),
    );
}

pub fn hapus_cookie_state_sso(headers: &mut HeaderMap, secure: bool) {
    headers.append(header::SET_COOKIE, cookie_state_sso("", secure, 0));
}

/// `true` hanya bila browser ini membawa cookie yang dipasang saat `state` tersebut dibuat.
pub fn state_sso_milik_browser(headers: &HeaderMap, state: &str) -> bool {
    baca_cookie(headers, COOKIE_STATE_SSO)
        .is_some_and(|c| sama_waktu_tetap(&hash_token(&c), &hash_token(state)))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn cookie_state_sso_tidak_terbaca_js_terbatas_pada_rute_sso_dan_secure_di_https() {
        let mut h = HeaderMap::new();
        pasang_cookie_state_sso(&mut h, "abc-_123", true);
        assert_eq!(
            h[header::SET_COOKIE],
            "sso_state=abc-_123; Path=/api/auth/oidc; SameSite=Lax; Max-Age=600; HttpOnly; Secure"
        );
        let mut h = HeaderMap::new();
        hapus_cookie_state_sso(&mut h, false);
        assert_eq!(
            h[header::SET_COOKIE],
            "sso_state=; Path=/api/auth/oidc; SameSite=Lax; Max-Age=0; HttpOnly"
        );
    }
}
