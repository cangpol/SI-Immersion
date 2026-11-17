use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Cermin ENUM `status_berkas` di PostgreSQL (urutan status: lihat spesifikasi "State machine tiap entitas").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "status_berkas", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum StatusBerkas {
    Draf,
    Diajukan,
    Terverifikasi,
    Eligible,
    Matching,
    DiterimaMitra,
    Ditempatkan,
    LaLengkap,
    Berjalan,
    Intervensi,
    Selesai,
    Dinilai,
    Direkognisi,
    Ditutup,
    TidakLolos,
    Kedaluwarsa,
    MengundurkanDiri,
    Dibatalkan,
}

impl StatusBerkas {
    pub const SEMUA: [StatusBerkas; 18] = [
        Self::Draf,
        Self::Diajukan,
        Self::Terverifikasi,
        Self::Eligible,
        Self::Matching,
        Self::DiterimaMitra,
        Self::Ditempatkan,
        Self::LaLengkap,
        Self::Berjalan,
        Self::Intervensi,
        Self::Selesai,
        Self::Dinilai,
        Self::Direkognisi,
        Self::Ditutup,
        Self::TidakLolos,
        Self::Kedaluwarsa,
        Self::MengundurkanDiri,
        Self::Dibatalkan,
    ];

    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Draf => "draf",
            Self::Diajukan => "diajukan",
            Self::Terverifikasi => "terverifikasi",
            Self::Eligible => "eligible",
            Self::Matching => "matching",
            Self::DiterimaMitra => "diterima_mitra",
            Self::Ditempatkan => "ditempatkan",
            Self::LaLengkap => "la_lengkap",
            Self::Berjalan => "berjalan",
            Self::Intervensi => "intervensi",
            Self::Selesai => "selesai",
            Self::Dinilai => "dinilai",
            Self::Direkognisi => "direkognisi",
            Self::Ditutup => "ditutup",
            Self::TidakLolos => "tidak_lolos",
            Self::Kedaluwarsa => "kedaluwarsa",
            Self::MengundurkanDiri => "mengundurkan_diri",
            Self::Dibatalkan => "dibatalkan",
        }
    }

    /// Nama status untuk pesan kepada pengguna.
    pub fn label(self) -> &'static str {
        match self {
            Self::Draf => "Draf",
            Self::Diajukan => "Diajukan",
            Self::Terverifikasi => "Terverifikasi",
            Self::Eligible => "Eligible",
            Self::Matching => "Matching",
            Self::DiterimaMitra => "Diterima Mitra",
            Self::Ditempatkan => "Ditempatkan",
            Self::LaLengkap => "LA Lengkap",
            Self::Berjalan => "Berjalan",
            Self::Intervensi => "Intervensi",
            Self::Selesai => "Pelaksanaan Selesai",
            Self::Dinilai => "Dinilai",
            Self::Direkognisi => "Direkognisi",
            Self::Ditutup => "Ditutup",
            Self::TidakLolos => "Tidak Lolos",
            Self::Kedaluwarsa => "Kedaluwarsa",
            Self::MengundurkanDiri => "Mengundurkan Diri",
            Self::Dibatalkan => "Dibatalkan",
        }
    }
}
