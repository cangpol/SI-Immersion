use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::ToSchema;

/// Enam belas peran (spesifikasi: "Peran dan hak akses"). Cermin ENUM `peran` di PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "peran", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Peran {
    Mahasiswa,
    DosenPembimbing,
    Kaprodi,
    Dekan,
    PicMitra,
    MentorMitra,
    StafBiroImmersion,
    KepalaBiroImmersion,
    BiroKerjaSama,
    WrAkademik,
    Rektor,
    Baa,
    BiroKeuangan,
    BiroKemahasiswaan,
    Lpm,
    BiroIt,
}

impl Peran {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Mahasiswa => "mahasiswa",
            Self::DosenPembimbing => "dosen_pembimbing",
            Self::Kaprodi => "kaprodi",
            Self::Dekan => "dekan",
            Self::PicMitra => "pic_mitra",
            Self::MentorMitra => "mentor_mitra",
            Self::StafBiroImmersion => "staf_biro_immersion",
            Self::KepalaBiroImmersion => "kepala_biro_immersion",
            Self::BiroKerjaSama => "biro_kerja_sama",
            Self::WrAkademik => "wr_akademik",
            Self::Rektor => "rektor",
            Self::Baa => "baa",
            Self::BiroKeuangan => "biro_keuangan",
            Self::BiroKemahasiswaan => "biro_kemahasiswaan",
            Self::Lpm => "lpm",
            Self::BiroIt => "biro_it",
        }
    }
}

/// Cakupan satu peran. `Global` = tidak dibatasi prodi/fakultas/mitra (peran tingkat universitas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "jenis", content = "nilai", rename_all = "snake_case")]
pub enum Cakupan {
    Global,
    Prodi(Uuid),
    Fakultas(String),
    Mitra(Uuid),
}

/// Satu baris `peran_pengguna` yang masih berlaku.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PeranBerlaku {
    pub peran: Peran,
    pub cakupan: Cakupan,
}

impl Peran {
    /// Nama peran untuk pesan kepada pengguna.
    pub fn label(self) -> &'static str {
        match self {
            Self::Mahasiswa => "Mahasiswa",
            Self::DosenPembimbing => "Dosen Pembimbing",
            Self::Kaprodi => "Kaprodi",
            Self::Dekan => "Dekan",
            Self::PicMitra => "PIC Mitra",
            Self::MentorMitra => "Mentor Mitra",
            Self::StafBiroImmersion => "Staf Biro Layanan Immersion",
            Self::KepalaBiroImmersion => "Kepala Biro Layanan Immersion",
            Self::BiroKerjaSama => "Biro Kerja Sama",
            Self::WrAkademik => "Wakil Rektor Akademik",
            Self::Rektor => "Rektor",
            Self::Baa => "BAA",
            Self::BiroKeuangan => "Biro Keuangan",
            Self::BiroKemahasiswaan => "Biro Kemahasiswaan",
            Self::Lpm => "LPM",
            Self::BiroIt => "Biro IT",
        }
    }
}
