//! Tenggat alur pendaftaran, dalam hari kerja (Senin sampai Jumat; hari libur nasional tidak dikenali). Sumber:
//! spesifikasi "Approval pendaftaran (syarat 80 SKS)". Tenggat pemeriksa hanya ditampilkan; yang bertindak sendiri
//! hanyalah tenggat revisi (job `jobs::pendaftaran`).

use chrono::NaiveDate;

use super::StatusBerkas;
use crate::modules::presensi::jadwal::tambah_hari_kerja;

/// Staf Biro Immersion memverifikasi kelengkapan.
pub const HARI_KERJA_VERIFIKASI: i32 = 3;
/// Kaprodi memvalidasi akademik.
pub const HARI_KERJA_VALIDASI: i32 = 2;
/// Mahasiswa mengajukan ulang berkas yang dikembalikan.
pub const HARI_KERJA_REVISI: i32 = 5;

/// Tanggal terakhir pemeriksa bertindak atas berkas yang masuk status ini pada `sejak` (WIB). Kosong untuk status
/// tanpa tenggat pemeriksa di Tahap 3.
pub fn tenggat_pemeriksa(status: StatusBerkas, sejak: NaiveDate) -> Option<NaiveDate> {
    let hari = match status {
        StatusBerkas::Diajukan => HARI_KERJA_VERIFIKASI,
        StatusBerkas::Terverifikasi => HARI_KERJA_VALIDASI,
        _ => return None,
    };
    Some(tambah_hari_kerja(sejak, hari))
}

/// Tanggal terakhir (sampai pukul 23.59 WIB) mengajukan ulang berkas yang dikembalikan pada `dikembalikan` (WIB).
pub fn tenggat_revisi(dikembalikan: NaiveDate) -> NaiveDate {
    tambah_hari_kerja(dikembalikan, HARI_KERJA_REVISI)
}
