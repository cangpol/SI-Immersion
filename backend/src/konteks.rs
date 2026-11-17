use std::net::IpAddr;

use axum::{extract::FromRequestParts, http::request::Parts};
use sqlx::types::Uuid;

use crate::error::GalatApi;

/// Pengguna yang sedang bertindak. Diisi oleh middleware autentikasi (belum ada; sementara selalu `None`,
/// sehingga catatan audit memakai pelaku NULL = sistem).
#[derive(Debug, Clone)]
pub struct Pelaku {
    pub pengguna_id: Uuid,
    pub peran: String,
}

/// Data per-permintaan yang dipakai handler, audit, dan log.
#[derive(Debug, Clone)]
pub struct KonteksPermintaan {
    pub id_permintaan: String,
    pub ip: Option<IpAddr>,
    pub pelaku: Option<Pelaku>,
}

impl<S: Send + Sync> FromRequestParts<S> for KonteksPermintaan {
    type Rejection = GalatApi;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<KonteksPermintaan>()
            .cloned()
            .ok_or_else(|| {
                tracing::error!(
                    "KonteksPermintaan tidak ada: middleware konteks_permintaan belum terpasang"
                );
                GalatApi::Internal
            })
    }
}
