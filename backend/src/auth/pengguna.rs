use axum::{extract::FromRequestParts, http::request::Parts};
use serde::Serialize;
use sqlx::types::Uuid;

use super::peran::{Peran, PeranBerlaku};
use crate::error::GalatApi;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[sqlx(type_name = "tipe_akun", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum TipeAkun {
    Kampus,
    Mitra,
}

/// Pengguna yang sedang masuk, lengkap dengan peran dan cakupan yang MASIH berlaku saat request ini.
/// Diisi middleware `autentikasi`; handler yang memintanya otomatis menolak request tanpa sesi (401).
#[derive(Debug, Clone)]
pub struct Pengguna {
    pub id: Uuid,
    pub nama: String,
    pub email: String,
    pub tipe: TipeAkun,
    pub sesi_id: Uuid,
    pub peran: Vec<PeranBerlaku>,
}

impl Pengguna {
    pub fn punya_peran(&self, peran: Peran) -> bool {
        self.peran.iter().any(|p| p.peran == peran)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Pengguna {
    type Rejection = GalatApi;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Pengguna>()
            .cloned()
            .ok_or(GalatApi::BelumMasuk)
    }
}

/// Wajib memegang salah satu peran. Ini baru pemeriksaan peran; cakupan (prodi/fakultas/mitra)
/// diperiksa terpisah oleh `wajib_dalam_cakupan`.
pub fn wajib_peran(pengguna: &Pengguna, diizinkan: &[Peran]) -> Result<(), GalatApi> {
    if pengguna.peran.iter().any(|p| diizinkan.contains(&p.peran)) {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki izin untuk aksi ini. Hubungi Biro IT bila seharusnya Anda memilikinya.".into(),
        ))
    }
}

/// Peran (dari `diizinkan`) yang dipakai pelaku untuk sebuah aksi; dicatat di jejak audit.
pub fn peran_pemakai(pengguna: &Pengguna, diizinkan: &[Peran]) -> Option<Peran> {
    pengguna
        .peran
        .iter()
        .map(|p| p.peran)
        .find(|p| diizinkan.contains(p))
}
