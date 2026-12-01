//! Login SSO kampus via OpenID Connect (authorization code + PKCE + state + nonce).
//! State, nonce, dan PKCE verifier disimpan di `login_oidc` (sekali pakai, 10 menit). State juga diikat ke browser yang
//! memulai login lewat cookie, supaya alamat callback milik orang lain tidak bisa membuat browser lain masuk ke akunnya
//! (login CSRF).

use std::sync::OnceLock;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use openidconnect::{
    core::{
        CoreClient, CoreGenderClaim, CoreIdTokenVerifier, CoreJweContentEncryptionAlgorithm,
        CoreJwsSigningAlgorithm, CoreProviderMetadata, CoreResponseType,
    },
    reqwest, AdditionalClaims, AuthenticationFlow, AuthorizationCode, ClientId, ClientSecret,
    CsrfToken, IdToken, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sqlx::{types::Uuid, PgConnection, PgPool};
use tokio::sync::OnceCell;

use super::{
    login::{agen_pengguna, mulai_sesi},
    sesi::{
        hapus_cookie_state_sso, hash_token, pasang_cookie_login, pasang_cookie_state_sso,
        state_sso_milik_browser,
    },
};
use crate::{
    app::Status,
    audit::{self, Entri},
    config::ConfigOidc,
    error::GalatApi,
    konteks::{KonteksPermintaan, Pelaku},
};

/// Menyimpan hasil discovery IdP dan klien HTTP. Discovery gagal tidak di-cache (dicoba lagi di request berikutnya).
#[derive(Default)]
pub struct OidcCache {
    metadata: OnceCell<CoreProviderMetadata>,
    http: OnceLock<reqwest::Client>,
}

impl OidcCache {
    fn http(&self) -> &reqwest::Client {
        self.http.get_or_init(|| {
            reqwest::Client::builder()
                // Mengikuti redirect membuka celah SSRF.
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("klien HTTP OIDC")
        })
    }

    async fn metadata(&self, cfg: &ConfigOidc) -> Result<CoreProviderMetadata, GalatApi> {
        let meta = self
            .metadata
            .get_or_try_init(|| async {
                let issuer = IssuerUrl::new(cfg.issuer.clone()).map_err(galat_sso)?;
                CoreProviderMetadata::discover_async(issuer, self.http())
                    .await
                    .map_err(galat_sso)
            })
            .await?;
        Ok(meta.clone())
    }
}

/// Detail teknis hanya ke log; klien menerima pesan umum.
fn galat_sso(e: impl std::error::Error) -> GalatApi {
    tracing::error!(error = %e, "galat SSO/OIDC");
    GalatApi::LayananTidakTersedia
}

fn alamat_frontend(status: &Status, jalur: &str) -> String {
    let origin = status.konfig.frontend_origin.to_str().unwrap_or_default();
    format!("{origin}{jalur}")
}

/// Mulai login SSO: arahkan browser ke halaman login IdP kampus.
#[utoipa::path(get, path = "/api/auth/oidc/masuk", responses(
    (status = 303, description = "Pengalihan ke IdP"),
    (status = 503, body = crate::error::BodyGalat, description = "SSO belum dikonfigurasi atau IdP tidak terjangkau"),
))]
pub async fn masuk(State(status): State<Status>) -> Result<Response, GalatApi> {
    let cfg = status
        .konfig
        .oidc
        .as_ref()
        .ok_or(GalatApi::LayananTidakTersedia)?;
    let meta = status.oidc.metadata(cfg).await?;
    let redirect = RedirectUrl::new(cfg.redirect_url.clone()).map_err(galat_sso)?;
    let client = CoreClient::from_provider_metadata(
        meta,
        ClientId::new(cfg.client_id.clone()),
        Some(ClientSecret::new(cfg.client_secret.clone())),
    )
    .set_redirect_uri(redirect);

    let (tantangan, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state, nonce) = client
        .authorize_url(
            AuthenticationFlow::<CoreResponseType>::AuthorizationCode,
            CsrfToken::new_random,
            Nonce::new_random,
        )
        .add_scope(Scope::new("email".into()))
        .add_scope(Scope::new("profile".into()))
        .set_pkce_challenge(tantangan)
        .url();

    sqlx::query!(
        "INSERT INTO login_oidc (state_hash, nonce, pkce_verifier) VALUES ($1, $2, $3)",
        &hash_token(state.secret())[..],
        nonce.secret(),
        verifier.secret()
    )
    .execute(&status.db)
    .await?;
    // Baris kedaluwarsa dibersihkan sambil lalu agar tabel tidak membengkak.
    sqlx::query!("DELETE FROM login_oidc WHERE kedaluwarsa_pada < now()")
        .execute(&status.db)
        .await?;

    let mut res = Redirect::to(url.as_str()).into_response();
    pasang_cookie_state_sso(
        res.headers_mut(),
        state.secret(),
        status.konfig.cookie_secure,
    );
    Ok(res)
}

#[derive(Deserialize)]
pub struct ParamCallback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// Callback dari IdP: tukar kode, verifikasi ID token, tautkan ke akun, buat sesi, lalu kembali ke frontend.
#[utoipa::path(get, path = "/api/auth/oidc/callback", responses(
    (status = 303, description = "Kembali ke frontend; gagal: /masuk?galat=<kode>"),
))]
pub async fn callback(
    State(status): State<Status>,
    konteks: KonteksPermintaan,
    headers: HeaderMap,
    Query(p): Query<ParamCallback>,
) -> Response {
    let milik_browser = p
        .state
        .as_deref()
        .is_some_and(|s| state_sso_milik_browser(&headers, s));
    let mut res = match proses_callback(&status, &konteks, &headers, p, milik_browser).await {
        Ok(res) => res,
        Err(kode) => {
            Redirect::to(&alamat_frontend(&status, &format!("/masuk?galat={kode}"))).into_response()
        }
    };
    // Dihapus hanya bila cocok: callback asing tidak boleh membatalkan login yang sedang berjalan di browser ini.
    if milik_browser {
        hapus_cookie_state_sso(res.headers_mut(), status.konfig.cookie_secure);
    }
    res
}

async fn proses_callback(
    status: &Status,
    konteks: &KonteksPermintaan,
    headers: &HeaderMap,
    p: ParamCallback,
    milik_browser: bool,
) -> Result<Response, &'static str> {
    if let Some(e) = p.error {
        tracing::warn!(error = %e, "IdP menolak login");
        return Err("sso_ditolak");
    }
    let (Some(code), Some(state)) = (p.code, p.state) else {
        return Err("sso_tidak_lengkap");
    };
    let cfg = status.konfig.oidc.as_ref().ok_or("sso_tidak_tersedia")?;

    // Diperiksa sebelum state dipakai, supaya browser lain tidak bisa menghanguskan state milik pemiliknya.
    if !milik_browser {
        tracing::warn!("callback SSO bukan dari browser yang memulai login");
        return Err("sso_state_tidak_valid");
    }

    // State sekali pakai: dihapus saat dibaca.
    let tersimpan = sqlx::query!(
        "DELETE FROM login_oidc WHERE state_hash = $1 AND kedaluwarsa_pada > now()
         RETURNING nonce, pkce_verifier",
        &hash_token(&state)[..]
    )
    .fetch_optional(&status.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "gagal membaca state OIDC");
        "sso_gagal"
    })?
    .ok_or("sso_state_tidak_valid")?;

    let meta = status
        .oidc
        .metadata(cfg)
        .await
        .map_err(|_| "sso_tidak_tersedia")?;
    let redirect = RedirectUrl::new(cfg.redirect_url.clone()).map_err(|_| "sso_tidak_tersedia")?;
    let client = CoreClient::from_provider_metadata(
        meta,
        ClientId::new(cfg.client_id.clone()),
        Some(ClientSecret::new(cfg.client_secret.clone())),
    )
    .set_redirect_uri(redirect);

    let token = client
        .exchange_code(AuthorizationCode::new(code))
        .map_err(|e| {
            tracing::error!(error = %e, "konfigurasi OIDC tidak bisa menukar kode");
            "sso_gagal"
        })?
        .set_pkce_verifier(PkceCodeVerifier::new(tersimpan.pkce_verifier))
        .request_async(status.oidc.http())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "penukaran kode OIDC gagal");
            "sso_gagal"
        })?;

    let id_token = token.id_token().ok_or("sso_gagal")?;
    let nonce = Nonce::new(tersimpan.nonce);
    let claims = id_token
        .claims(&client.id_token_verifier(), &nonce)
        .map_err(|e| {
            tracing::error!(error = %e, "verifikasi ID token gagal");
            "sso_gagal"
        })?;

    let subjek = claims.subject().as_str().to_string();
    let email = claims.email().map(|e| e.as_str().to_string());
    let terverifikasi = claims.email_verified().unwrap_or(false);
    // Klaim tambahan dibaca dari ID token yang sama, setelah diverifikasi ulang dengan verifier yang sama.
    let nim = cfg.klaim_nim.as_deref().and_then(|nama| {
        nim_dari_token(
            &id_token.to_string(),
            &client.id_token_verifier(),
            &nonce,
            nama,
        )
    });

    let pengguna_id = cari_atau_tautkan(
        &status.db,
        konteks,
        &subjek,
        email.as_deref(),
        terverifikasi,
        nim.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::warn!(galat = %e.kode(), "akun SSO tidak dapat dipetakan");
        "akun_belum_terdaftar"
    })?;

    let mut tx = status.db.begin().await.map_err(|_| "sso_gagal")?;
    let baru = mulai_sesi(&mut tx, konteks, pengguna_id, "sso", agen_pengguna(headers))
        .await
        .map_err(|_| "sso_gagal")?;
    tx.commit().await.map_err(|_| "sso_gagal")?;

    let mut res = Redirect::to(&alamat_frontend(status, "/")).into_response();
    pasang_cookie_login(res.headers_mut(), &baru, status.konfig.cookie_secure);
    Ok(res)
}

/// Semua klaim ID token di luar klaim standar; dipakai hanya untuk membaca NIM.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct KlaimTambahan {
    #[serde(flatten)]
    lain: Map<String, Value>,
}

impl AdditionalClaims for KlaimTambahan {}

type TokenBerklaim = IdToken<
    KlaimTambahan,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJwsSigningAlgorithm,
>;

/// NIM dari klaim bernama `nama_klaim` pada ID token. Tanda tangan, penerbit, audiens, masa berlaku, dan nonce
/// diperiksa lagi sebelum klaim dibaca. `None` bila token tidak lolos, atau klaimnya tidak ada atau kosong.
fn nim_dari_token(
    token: &str,
    verifier: &CoreIdTokenVerifier,
    nonce: &Nonce,
    nama_klaim: &str,
) -> Option<String> {
    let token: TokenBerklaim = token.parse().ok()?;
    let klaim = token.claims(verifier, nonce).ok()?;
    match klaim.additional_claims().lain.get(nama_klaim)? {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Memetakan identitas SSO ke akun, dengan urutan: (a) `sso_subjek` yang sudah tertaut; (b) akun kampus dengan email
/// yang diverifikasi IdP, lalu ditautkan; (c) mahasiswa aktif di cermin SIAKAD yang cocok lewat NIM atau email, akunnya
/// dibuat otomatis. Selain itu ditolak dengan pesan yang sama; sebabnya hanya dicatat di log, tanpa data pribadi.
pub async fn cari_atau_tautkan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    subjek: &str,
    email: Option<&str>,
    email_terverifikasi: bool,
    nim: Option<&str>,
) -> Result<Uuid, GalatApi> {
    let mut tx = db.begin().await?;
    if let Some(id) = sqlx::query_scalar!(
        "SELECT id FROM pengguna WHERE sso_subjek = $1 AND tipe = 'kampus' AND aktif",
        subjek
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        return Ok(id);
    }

    // Email wajib ada dan terverifikasi, juga untuk membuat akun lewat NIM: akun memerlukan email.
    let email = match (email.map(str::trim), email_terverifikasi) {
        (Some(e), true) if !e.is_empty() => e,
        _ => {
            return Err(tak_terdaftar(
                "email SSO tidak ada atau belum terverifikasi",
            ))
        }
    };

    let akun = sqlx::query!(
        r#"SELECT id, sso_subjek, (tipe = 'kampus' AND aktif) AS "bisa_sso!" FROM pengguna
           WHERE lower(email) = lower($1)
           FOR UPDATE"#,
        email
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(akun) = akun else {
        let id = daftarkan_mahasiswa(&mut tx, konteks, subjek, email, nim).await?;
        tx.commit().await?;
        return Ok(id);
    };
    if !akun.bisa_sso {
        return Err(tak_terdaftar("email dipakai akun mitra atau akun nonaktif"));
    }
    if akun.sso_subjek.is_some() {
        // Email ini sudah tertaut ke identitas SSO lain: jangan ambil alih.
        return Err(tak_terdaftar("email sudah tertaut ke identitas SSO lain"));
    }

    // Akun yang sudah ada hanya ditautkan; perannya tidak ditambah otomatis.
    sqlx::query!(
        "UPDATE pengguna SET sso_subjek = $2 WHERE id = $1",
        akun.id,
        subjek
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &sebagai(konteks, akun.id),
        Entri {
            aksi: "tautkan_sso",
            entitas: "pengguna",
            entitas_id: Some(akun.id),
            peran: None,
            nilai_lama: None,
            nilai_baru: Some(json!({ "sso_subjek": subjek })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(akun.id)
}

fn tak_terdaftar(sebab: &'static str) -> GalatApi {
    tracing::warn!(sebab, "login SSO tidak dapat dipetakan");
    GalatApi::Dilarang(
        "Akun SSO Anda belum terdaftar di portal ini. Hubungi Biro IT untuk didaftarkan.".into(),
    )
}

fn sebagai(konteks: &KonteksPermintaan, pengguna_id: Uuid) -> KonteksPermintaan {
    KonteksPermintaan {
        pelaku: Some(Pelaku { pengguna_id }),
        ..konteks.clone()
    }
}

/// Login SSO pertama seorang mahasiswa: buat akun, beri peran `mahasiswa`, dan tautkan ke baris SIAKAD-nya. Hanya bila
/// NIM dan email menunjuk paling banyak SATU mahasiswa yang sama, aktif, dan belum punya akun.
async fn daftarkan_mahasiswa(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    subjek: &str,
    email: &str,
    nim: Option<&str>,
) -> Result<Uuid, GalatApi> {
    let calon = sqlx::query!(
        "SELECT id, nim, nama, status_aktif, pengguna_id, lower(email) AS email
         FROM mahasiswa_siakad
         WHERE lower(email) = lower($1) OR lower(nim) = lower($2)
         ORDER BY id
         FOR UPDATE",
        email,
        nim
    )
    .fetch_all(&mut *tx)
    .await?;
    let m = match calon.as_slice() {
        [m] => m,
        [] => return Err(tak_terdaftar("tidak ada mahasiswa yang cocok")),
        _ => {
            return Err(tak_terdaftar(
                "NIM dan email menunjuk lebih dari satu mahasiswa",
            ))
        }
    };
    // NIM dari SSO yang berbeda dengan NIM baris yang cocok lewat email berarti keduanya bukan orang yang sama.
    if nim.is_some_and(|n| !n.eq_ignore_ascii_case(&m.nim)) {
        return Err(tak_terdaftar("NIM dari SSO tidak cocok dengan data email"));
    }
    if !m.status_aktif {
        return Err(tak_terdaftar("mahasiswa tidak berstatus aktif"));
    }
    if m.pengguna_id.is_some() {
        return Err(tak_terdaftar("mahasiswa sudah punya akun"));
    }

    let id = sqlx::query_scalar!(
        "INSERT INTO pengguna (tipe, nama, email, sso_subjek, email_terverifikasi_pada)
         VALUES ('kampus', $1, lower($2), $3, now())
         RETURNING id",
        m.nama,
        email,
        subjek
    )
    .fetch_one(&mut *tx)
    .await?;
    let peran_id = sqlx::query_scalar!(
        "INSERT INTO peran_pengguna (pengguna_id, peran) VALUES ($1, 'mahasiswa') RETURNING id",
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE mahasiswa_siakad SET pengguna_id = $2 WHERE id = $1",
        m.id,
        id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi)
         VALUES ('peran_pengguna', $1, 'tidak_ada', 'berlaku', 'daftar_otomatis_sso')",
        peran_id
    )
    .execute(&mut *tx)
    .await?;
    let cocok = match (nim.is_some(), m.email.as_deref()) {
        (true, Some(e)) if e.eq_ignore_ascii_case(email) => "nim_dan_email",
        (true, _) => "nim",
        _ => "email",
    };
    audit::catat(
        tx,
        &sebagai(konteks, id),
        Entri {
            aksi: "daftar_otomatis_sso",
            entitas: "pengguna",
            entitas_id: Some(id),
            peran: None,
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "peran": "mahasiswa", "mahasiswa_siakad_id": m.id, "cocok": cocok }),
            ),
            alasan: None,
        },
    )
    .await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use openidconnect::{
        core::{CoreHmacKey, CoreJsonWebKeySet},
        Audience, IdTokenClaims, StandardClaims, SubjectIdentifier,
    };

    use super::*;

    const KUNCI_UJI: &str = "kunci-uji-yang-cukup-panjang-untuk-hs256";

    fn penerbit() -> IssuerUrl {
        IssuerUrl::new("https://sso.contoh.test".into()).unwrap()
    }

    fn verifier() -> CoreIdTokenVerifier<'static> {
        CoreIdTokenVerifier::new_confidential_client(
            ClientId::new("portal".into()),
            ClientSecret::new(KUNCI_UJI.into()),
            penerbit(),
            CoreJsonWebKeySet::new(vec![]),
        )
        .set_allowed_algs(vec![CoreJwsSigningAlgorithm::HmacSha256])
    }

    fn token(klaim: Value, nonce: &str, kunci: &str) -> String {
        let klaim = IdTokenClaims::new(
            penerbit(),
            vec![Audience::new("portal".into())],
            chrono::DateTime::from_timestamp(i32::MAX.into(), 0).unwrap(),
            chrono::DateTime::from_timestamp(0, 0).unwrap(),
            StandardClaims::new(SubjectIdentifier::new("sub-1".into())),
            KlaimTambahan {
                lain: klaim.as_object().unwrap().clone(),
            },
        )
        .set_nonce(Some(Nonce::new(nonce.into())));
        TokenBerklaim::new(
            klaim,
            &CoreHmacKey::new(kunci.as_bytes().to_vec()),
            CoreJwsSigningAlgorithm::HmacSha256,
            None,
            None,
        )
        .unwrap()
        .to_string()
    }

    #[test]
    fn nim_dibaca_dari_klaim_yang_dikonfigurasi() {
        let n = Nonce::new("n-1".into());
        let baca = |klaim: Value, nama: &str| {
            nim_dari_token(&token(klaim, "n-1", KUNCI_UJI), &verifier(), &n, nama)
        };
        assert_eq!(
            baca(json!({ "nim": " 2201 " }), "nim").as_deref(),
            Some("2201")
        );
        assert_eq!(
            baca(json!({ "nomor_induk": 2202 }), "nomor_induk").as_deref(),
            Some("2202")
        );
        // Nama klaim harus persis: tidak ada tebakan dari klaim lain.
        assert_eq!(baca(json!({ "preferred_username": "2201" }), "nim"), None);
        assert_eq!(baca(json!({ "nim": "" }), "nim"), None);
        assert_eq!(baca(json!({ "nim": ["2201"] }), "nim"), None);
    }

    #[test]
    fn nim_tidak_dibaca_dari_token_yang_tidak_lolos_verifikasi() {
        let klaim = json!({ "nim": "2201" });
        let palsu = token(
            klaim.clone(),
            "n-1",
            "kunci-lain-yang-juga-cukup-panjang-hs256",
        );
        assert_eq!(
            nim_dari_token(&palsu, &verifier(), &Nonce::new("n-1".into()), "nim"),
            None
        );
        let sah = token(klaim, "n-1", KUNCI_UJI);
        assert_eq!(
            nim_dari_token(&sah, &verifier(), &Nonce::new("n-lain".into()), "nim"),
            None
        );
    }
}
