//! Login SSO kampus via OpenID Connect (authorization code + PKCE + state + nonce).
//! State, nonce, dan PKCE verifier disimpan di `login_oidc` (sekali pakai, 10 menit).

use std::sync::OnceLock;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use openidconnect::{
    core::{CoreClient, CoreProviderMetadata, CoreResponseType},
    reqwest, AuthenticationFlow, AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl,
    Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{types::Uuid, PgPool};
use tokio::sync::OnceCell;

use super::{
    login::{agen_pengguna, mulai_sesi},
    sesi::{hash_token, pasang_cookie_login},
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
pub async fn masuk(State(status): State<Status>) -> Result<Redirect, GalatApi> {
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

    Ok(Redirect::to(url.as_str()))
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
    match proses_callback(&status, &konteks, &headers, p).await {
        Ok(res) => res,
        Err(kode) => {
            Redirect::to(&alamat_frontend(&status, &format!("/masuk?galat={kode}"))).into_response()
        }
    }
}

async fn proses_callback(
    status: &Status,
    konteks: &KonteksPermintaan,
    headers: &HeaderMap,
    p: ParamCallback,
) -> Result<Response, &'static str> {
    if let Some(e) = p.error {
        tracing::warn!(error = %e, "IdP menolak login");
        return Err("sso_ditolak");
    }
    let (Some(code), Some(state)) = (p.code, p.state) else {
        return Err("sso_tidak_lengkap");
    };
    let cfg = status.konfig.oidc.as_ref().ok_or("sso_tidak_tersedia")?;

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
    let claims = id_token
        .claims(&client.id_token_verifier(), &Nonce::new(tersimpan.nonce))
        .map_err(|e| {
            tracing::error!(error = %e, "verifikasi ID token gagal");
            "sso_gagal"
        })?;

    let subjek = claims.subject().as_str().to_string();
    let email = claims.email().map(|e| e.as_str().to_string());
    let terverifikasi = claims.email_verified().unwrap_or(false);

    let pengguna_id = cari_atau_tautkan(
        &status.db,
        konteks,
        &subjek,
        email.as_deref(),
        terverifikasi,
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

/// Urutannya: (a) cocok dengan `sso_subjek`; (b) bila belum tertaut, cocok dengan email yang dinyatakan
/// terverifikasi oleh IdP, lalu menautkannya; selain itu ditolak.
/// oleh IdP, lalu menautkannya; selain itu ditolak.
pub async fn cari_atau_tautkan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    subjek: &str,
    email: Option<&str>,
    email_terverifikasi: bool,
) -> Result<Uuid, GalatApi> {
    let tak_terdaftar = || {
        GalatApi::Dilarang(
            "Akun SSO Anda belum terdaftar di portal ini. Hubungi Biro IT untuk didaftarkan."
                .into(),
        )
    };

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

    let email = match (email, email_terverifikasi) {
        (Some(e), true) => e,
        _ => return Err(tak_terdaftar()),
    };

    let akun = sqlx::query!(
        "SELECT id, sso_subjek FROM pengguna
         WHERE lower(email) = lower($1) AND tipe = 'kampus' AND aktif
         FOR UPDATE",
        email
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(tak_terdaftar)?;

    if akun.sso_subjek.is_some() {
        // Email ini sudah tertaut ke identitas SSO lain: jangan ambil alih.
        return Err(tak_terdaftar());
    }

    sqlx::query!(
        "UPDATE pengguna SET sso_subjek = $2 WHERE id = $1",
        akun.id,
        subjek
    )
    .execute(&mut *tx)
    .await?;
    let konteks = KonteksPermintaan {
        pelaku: Some(Pelaku {
            pengguna_id: akun.id,
        }),
        ..konteks.clone()
    };
    audit::catat(
        &mut tx,
        &konteks,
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
