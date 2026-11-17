use std::str::FromStr;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Nama aksi yang dikenal sistem. Enum ini HANYA memvalidasi nama; status tujuan dan pemilik aksi
/// berasal dari tabel `transisi_berkas` (satu sumber, tidak ada pemetaan kedua di kode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Aksi {
    Ajukan,
    Verifikasi,
    Kembalikan,
    SetujuiEligibilitas,
    Tolak,
    TetapkanGate,
    CoretGate,
    TerimaKandidat,
    TetapkanPenempatan,
    TandatanganiLa,
    BukaIntervensi,
    TutupIntervensi,
    Selesaikan,
    Rekognisi,
    Tutup,
    PindahTempat,
    Mundur,
    Batalkan,
    Kedaluwarsa,
}

impl Aksi {
    pub const SEMUA: [Aksi; 19] = [
        Self::Ajukan,
        Self::Verifikasi,
        Self::Kembalikan,
        Self::SetujuiEligibilitas,
        Self::Tolak,
        Self::TetapkanGate,
        Self::CoretGate,
        Self::TerimaKandidat,
        Self::TetapkanPenempatan,
        Self::TandatanganiLa,
        Self::BukaIntervensi,
        Self::TutupIntervensi,
        Self::Selesaikan,
        Self::Rekognisi,
        Self::Tutup,
        Self::PindahTempat,
        Self::Mundur,
        Self::Batalkan,
        Self::Kedaluwarsa,
    ];

    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Ajukan => "ajukan",
            Self::Verifikasi => "verifikasi",
            Self::Kembalikan => "kembalikan",
            Self::SetujuiEligibilitas => "setujui_eligibilitas",
            Self::Tolak => "tolak",
            Self::TetapkanGate => "tetapkan_gate",
            Self::CoretGate => "coret_gate",
            Self::TerimaKandidat => "terima_kandidat",
            Self::TetapkanPenempatan => "tetapkan_penempatan",
            Self::TandatanganiLa => "tandatangani_la",
            Self::BukaIntervensi => "buka_intervensi",
            Self::TutupIntervensi => "tutup_intervensi",
            Self::Selesaikan => "selesaikan",
            Self::Rekognisi => "rekognisi",
            Self::Tutup => "tutup",
            Self::PindahTempat => "pindah_tempat",
            Self::Mundur => "mundur",
            Self::Batalkan => "batalkan",
            Self::Kedaluwarsa => "kedaluwarsa",
        }
    }
}

impl FromStr for Aksi {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        Self::SEMUA
            .into_iter()
            .find(|a| a.sebagai_str() == s)
            .ok_or(())
    }
}
