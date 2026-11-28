//! Mengantre notifikasi dalam transaksi perubahan status. Pengiriman dan tampilan di Inbox dikerjakan modul lain.

use sqlx::{types::Uuid, PgConnection};

use super::{aksi::Aksi, status::StatusBerkas};

pub struct PerubahanStatus<'a> {
    pub berkas_id: Uuid,
    pub mahasiswa_pengguna_id: Option<Uuid>,
    pub pelaku_id: Option<Uuid>,
    pub aksi: Aksi,
    pub ke: StatusBerkas,
    pub alasan: Option<&'a str>,
}

pub async fn antre(koneksi: &mut PgConnection, p: PerubahanStatus<'_>) -> Result<(), sqlx::Error> {
    // 1) Mahasiswa pemilik berkas, kecuali ia sendiri pelakunya.
    if let Some(mhs) = p.mahasiswa_pengguna_id.filter(|m| Some(*m) != p.pelaku_id) {
        let (jenis, pesan) = match (p.aksi, p.alasan) {
            (Aksi::Kembalikan, alasan) => (
                "dikembalikan",
                format!(
                    "Berkas Anda dikembalikan untuk revisi. Alasan: {}. Perbaiki lalu ajukan kembali.",
                    alasan.unwrap_or("-")
                ),
            ),
            // Jenis tetap `status_berubah`: kanal kirimnya tidak berubah, hanya isinya memuat alasan.
            (Aksi::Tolak, alasan) => (
                "status_berubah",
                format!(
                    "Berkas Anda ditolak dan berstatus {} untuk periode ini. Alasan: {}. Anda bisa mendaftar lagi pada periode berikutnya.",
                    p.ke.label(),
                    alasan.unwrap_or("-").trim_end_matches('.')
                ),
            ),
            (Aksi::Kedaluwarsa, alasan) => (
                "kedaluwarsa",
                format!(
                    "Berkas Anda kedaluwarsa. {} Anda bisa mendaftar lagi pada periode berikutnya.",
                    alasan.unwrap_or("Tenggat pendaftaran terlewat.")
                ),
            ),
            _ => ("status_berubah", format!("Status berkas Anda sekarang: {}.", p.ke.label())),
        };
        sqlx::query!(
            "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan) VALUES ($1, $2, $3, $4)",
            jenis,
            p.berkas_id,
            mhs,
            pesan
        )
        .execute(&mut *koneksi)
        .await?;
    }

    // 2) Peran yang berikutnya diminta bertindak (satu baris per peran). Aksi mundur/batalkan/kedaluwarsa
    //    bukan "tugas berikutnya"; mahasiswa diberi tahu langsung di atas, bukan per peran.
    sqlx::query!(
        r#"INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan)
           SELECT DISTINCT 'menunggu_tindakan', $1::uuid, peran,
                  'Ada berkas berstatus ' || $3 || ' yang menunggu tindakan Anda.'
           FROM transisi_berkas
           WHERE dari_status = $2::text::status_berkas
             AND peran IS NOT NULL AND peran <> 'mahasiswa'
             AND aksi NOT IN ('mundur', 'batalkan', 'kedaluwarsa')"#,
        p.berkas_id,
        p.ke.sebagai_str(),
        p.ke.label()
    )
    .execute(&mut *koneksi)
    .await?;
    Ok(())
}
