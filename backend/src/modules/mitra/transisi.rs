//! Tabel transisi status Mitra dan PKS. Seperti `transisi_berkas` untuk Berkas, perpindahan status hanya
//! lewat baris di sini: aksi di luar tabel ditolak 409, dan peran pemiliknya dibaca dari baris yang sama.
//! Pelaku `None` berarti dijalankan sistem (job terjadwal), bukan pengguna.

use serde_json::json;
use sqlx::{types::Uuid, PgConnection};

use crate::{
    audit::{self, Entri},
    auth::Peran,
    konteks::KonteksPermintaan,
};

pub struct Transisi {
    pub dari: &'static [&'static str],
    pub aksi: &'static str,
    pub ke: &'static str,
    pub peran: Option<Peran>,
}

/// Mitra: Diundang → Mengisi Profil → Diverifikasi BKS → Aktif; Nonaktif bila PKS kedaluwarsa (otomatis).
pub const MITRA: &[Transisi] = &[
    Transisi {
        dari: &["diundang"],
        aksi: "isi_profil",
        ke: "mengisi_profil",
        peran: Some(Peran::PicMitra),
    },
    Transisi {
        dari: &["mengisi_profil"],
        aksi: "verifikasi",
        ke: "diverifikasi_bks",
        peran: Some(Peran::BiroKerjaSama),
    },
    Transisi {
        dari: &["diverifikasi_bks", "nonaktif"],
        aksi: "aktifkan",
        ke: "aktif",
        peran: Some(Peran::BiroKerjaSama),
    },
    Transisi {
        dari: &["aktif"],
        aksi: "nonaktifkan",
        ke: "nonaktif",
        peran: None,
    },
];

/// PKS: Draf → Ditandatangani → Berlaku → Kedaluwarsa (otomatis). Perpanjangan = PKS baru versi berikutnya.
pub const PKS: &[Transisi] = &[
    Transisi {
        dari: &["draf"],
        aksi: "tandatangani",
        ke: "ditandatangani",
        peran: Some(Peran::BiroKerjaSama),
    },
    Transisi {
        dari: &["ditandatangani"],
        aksi: "berlakukan",
        ke: "berlaku",
        peran: Some(Peran::BiroKerjaSama),
    },
    Transisi {
        dari: &["berlaku"],
        aksi: "kedaluwarsakan",
        ke: "kedaluwarsa",
        peran: None,
    },
];

/// Lowongan: Draf → Diajukan (PIC) → Dipublikasikan (Staf Biro) → Ditutup (PIC). Dikembalikan ke Draf oleh Staf Biro.
/// "Penuh" diatur modul Matching saat kuota terisi; PIC hanya dapat menutup dari Dipublikasikan atau Penuh.
pub const LOWONGAN: &[Transisi] = &[
    Transisi {
        dari: &["draf"],
        aksi: "ajukan",
        ke: "diajukan",
        peran: Some(Peran::PicMitra),
    },
    Transisi {
        dari: &["diajukan"],
        aksi: "publikasikan",
        ke: "dipublikasikan",
        peran: Some(Peran::StafBiroImmersion),
    },
    Transisi {
        dari: &["diajukan"],
        aksi: "kembalikan",
        ke: "draf",
        peran: Some(Peran::StafBiroImmersion),
    },
    // Slot terlepas karena penempatan ditutup (pindah tempat); dijalankan modul Matching.
    Transisi {
        dari: &["penuh"],
        aksi: "buka_kembali",
        ke: "dipublikasikan",
        peran: None,
    },
    // Dijalankan modul Matching saat penempatan aktif mengisi seluruh kuota; bukan aksi yang bisa diminta pengguna.
    Transisi {
        dari: &["dipublikasikan"],
        aksi: "penuhi",
        ke: "penuh",
        peran: None,
    },
    Transisi {
        dari: &["dipublikasikan", "penuh"],
        aksi: "tutup",
        ke: "ditutup",
        peran: Some(Peran::PicMitra),
    },
];

/// Kandidat (M5): Diajukan (shortlist Staf Biro) → Diterima | Ditolak (PIC Mitra pemilik lowongan).
/// "Ditarik" dilakukan sistem saat kandidat lain pada berkas yang sama diterima.
pub const KANDIDAT: &[Transisi] = &[
    Transisi {
        dari: &["diajukan"],
        aksi: "terima",
        ke: "diterima",
        peran: Some(Peran::PicMitra),
    },
    Transisi {
        dari: &["diajukan"],
        aksi: "tolak",
        ke: "ditolak",
        peran: Some(Peran::PicMitra),
    },
    Transisi {
        dari: &["diajukan"],
        aksi: "tarik",
        ke: "ditarik",
        peran: None,
    },
    // Penempatan kandidat itu ditutup (pindah tempat): berkas boleh diterima di tempat lain.
    Transisi {
        dari: &["diterima"],
        aksi: "batalkan",
        ke: "dibatalkan",
        peran: None,
    },
];

/// Penempatan: Aktif → Ditutup. Hanya ditutup lewat fungsi domain pindah tempat (penanggung jawab kasus).
pub const PENEMPATAN: &[Transisi] = &[Transisi {
    dari: &["aktif"],
    aksi: "tutup",
    ke: "ditutup",
    peran: None,
}];

/// Learning Agreement: Draf → TTD Mahasiswa → TTD Mitra → Berlaku (tanda tangan terakhir: Kaprodi). Versi lama
/// diarsipkan oleh sistem saat versi amandemen Berlaku.
pub const LA: &[Transisi] = &[
    Transisi {
        dari: &["draf"],
        aksi: "tandatangani",
        ke: "ttd_mahasiswa",
        peran: Some(Peran::Mahasiswa),
    },
    Transisi {
        dari: &["ttd_mahasiswa"],
        aksi: "tandatangani",
        ke: "ttd_mitra",
        peran: Some(Peran::PicMitra),
    },
    Transisi {
        dari: &["ttd_mitra"],
        aksi: "tandatangani",
        ke: "berlaku",
        peran: Some(Peran::Kaprodi),
    },
    Transisi {
        dari: &["berlaku"],
        aksi: "arsipkan",
        ke: "diarsipkan",
        peran: None,
    },
];

pub fn cari<'a>(tabel: &'a [Transisi], dari: &str, aksi: &str) -> Option<&'a Transisi> {
    tabel
        .iter()
        .find(|t| t.aksi == aksi && t.dari.contains(&dari))
}

/// Aksi yang dapat dilakukan `peran` dari status ini (petunjuk tampilan; server memeriksa ulang).
pub fn aksi_untuk(tabel: &[Transisi], dari: &str, peran: Peran) -> Vec<&'static str> {
    tabel
        .iter()
        .filter(|t| t.dari.contains(&dari) && t.peran == Some(peran))
        .map(|t| t.aksi)
        .collect()
}

pub fn label_status(status: &str) -> String {
    let t = match status {
        "diundang" => "Diundang",
        "mengisi_profil" => "Mengisi Profil",
        "diverifikasi_bks" => "Diverifikasi BKS",
        "aktif" => "Aktif",
        "nonaktif" => "Nonaktif",
        "draf" => "Draf",
        "ditandatangani" => "Ditandatangani",
        "berlaku" => "Berlaku",
        "kedaluwarsa" => "Kedaluwarsa",
        "diajukan" => "Diajukan",
        "dipublikasikan" => "Dipublikasikan",
        "penuh" => "Penuh",
        "ditutup" => "Ditutup",
        "ttd_mahasiswa" => "Ditandatangani Mahasiswa",
        "ttd_mitra" => "Ditandatangani Mitra",
        "diarsipkan" => "Diarsipkan",
        "dibatalkan" => "Dibatalkan",
        "diterima" => "Diterima",
        "ditolak" => "Ditolak",
        "ditarik" => "Ditarik",
        lain => return lain.replace('_', " "),
    };
    t.to_string()
}

pub struct Perpindahan<'a> {
    pub entitas: &'static str,
    pub id: Uuid,
    pub dari: &'a str,
    pub ke: &'a str,
    pub aksi: &'a str,
    pub pelaku_id: Option<Uuid>,
    pub peran: Option<Peran>,
    pub alasan: Option<&'a str>,
}

/// Menulis riwayat_status dan jejak_audit untuk satu perpindahan, di transaksi yang sama dengan perubahannya.
pub async fn catat(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    p: Perpindahan<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ($1, $2, $3, $4, $5, $6, $7::text::peran, $8)",
        p.entitas,
        p.id,
        p.dari,
        p.ke,
        p.aksi,
        p.pelaku_id,
        p.peran.map(Peran::sebagai_str),
        p.alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: p.aksi,
            entitas: p.entitas,
            entitas_id: Some(p.id),
            peran: p.peran,
            nilai_lama: Some(json!({ "status": p.dari })),
            nilai_baru: Some(json!({ "status": p.ke })),
            alasan: p.alasan,
        },
    )
    .await
}
