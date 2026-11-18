//! Antrean pemeriksa logbook. DITURUNKAN saat dibaca dari status logbook, penempatan aktif (Mentor), dan dosen berkas,
//! bukan disalin ke tabel antrean: bila PIC mengganti Mentor di modul Mitra, antreannya ikut pindah tanpa kode tambahan,
//! dan begitu status berpindah tugasnya hilang sendiri. Eskalasi hari ke-10 dan ke-14 hanya ditampilkan di sini; pekerja
//! yang bertindak (PIC Mitra dan kasus otomatis ke Staf Biro) dikerjakan di Prompt 13.

use axum::{extract::State, Json};
use serde::Serialize;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use super::logbook::StatusLogbook;
use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::GalatApi,
};

/// Tenggat pemeriksa (hari). Lewat ini tugas ditandai; hari 10 dan 14 adalah ambang eskalasi.
pub const TENGGAT_HARI: i32 = 7;
pub const ESKALASI_PIC_HARI: i32 = 10;
pub const KASUS_BIRO_HARI: i32 = 14;
const BATAS_BARIS: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TahapTenggat {
    /// Masih dalam tenggat 7 hari.
    Normal,
    /// Lewat 7 hari.
    LewatTenggat,
    /// Hari ke-10 atau lebih: PIC Mitra akan diberi tahu (pekerjanya menyusul).
    EskalasiPic,
    /// Hari ke-14 atau lebih: kasus otomatis ke Staf Biro (pekerjanya menyusul).
    KasusBiro,
}

impl TahapTenggat {
    fn dari_hari(hari: i32) -> Self {
        if hari >= KASUS_BIRO_HARI {
            Self::KasusBiro
        } else if hari >= ESKALASI_PIC_HARI {
            Self::EskalasiPic
        } else if hari > TENGGAT_HARI {
            Self::LewatTenggat
        } else {
            Self::Normal
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct TugasLogbook {
    pub logbook_id: Uuid,
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    /// Tanggal Senin, TTTT-BB-HH.
    pub minggu_mulai: String,
    pub minggu_selesai: String,
    pub status: StatusLogbook,
    pub status_label: &'static str,
    /// Peran Anda pada tugas ini: `mentor_mitra` (konfirmasi) atau `dosen_pembimbing` (validasi).
    pub sebagai: &'static str,
    /// Waktu logbook masuk status ini (UTC, ISO 8601).
    pub status_sejak: String,
    /// Hari penuh sejak masuk status ini.
    pub umur_hari: i32,
    pub tahap: TahapTenggat,
    /// Pengajuan pertama sudah lewat tenggat mahasiswa (hanya penanda).
    pub terlambat: bool,
}

#[derive(Serialize, ToSchema)]
pub struct AntreanLogbook {
    /// Jumlah seluruh tugas Anda (daftar dibatasi 100 baris).
    pub total: i64,
    pub tenggat_hari: i32,
    /// Terlama lebih dulu.
    pub tugas: Vec<TugasLogbook>,
}

/// Logbook yang menunggu Anda: Mentor melihat yang berstatus diajukan pada penempatan aktifnya, Dosen Pembimbing melihat
/// yang sudah dikonfirmasi Mentor pada berkas bimbingannya. Orang yang memegang kedua peran melihat keduanya.
#[utoipa::path(get, path = "/api/pelaksanaan/logbook/antrean", operation_id = "logbook_antrean", responses(
    (status = 200, body = AntreanLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Mentor Mitra dan Dosen Pembimbing"),
))]
pub async fn antrean(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<AntreanLogbook>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::MentorMitra, Peran::DosenPembimbing])?;
    let mentor = pengguna.punya_peran(Peran::MentorMitra);
    let dosen = pengguna.punya_peran(Peran::DosenPembimbing);

    let baris = sqlx::query!(
        r#"SELECT l.id AS logbook_id, l.berkas_id, l.minggu_mulai, l.status::text AS "status!",
                  m.nama AS mahasiswa, m.nim,
                  to_char(l.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  FLOOR(EXTRACT(EPOCH FROM (now() - l.status_sejak)) / 86400)::int AS "umur_hari!",
                  (COALESCE(l.pertama_diajukan_pada, now())
                       > ((l.minggu_mulai + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second')) AS "terlambat!",
                  (l.status = 'diajukan') AS "giliran_mentor!"
           FROM logbook l
           JOIN berkas_immersion b ON b.id = l.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id
           WHERE ($2 AND l.status = 'diajukan' AND pe.mentor_id = $1)
              OR ($3 AND l.status = 'dikonfirmasi_mentor' AND d.pengguna_id = $1)
           ORDER BY l.status_sejak ASC, l.id
           LIMIT $4"#,
        pengguna.id,
        mentor,
        dosen,
        BATAS_BARIS
    )
    .fetch_all(&status.db)
    .await?;
    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!"
           FROM logbook l
           JOIN berkas_immersion b ON b.id = l.berkas_id
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id
           WHERE ($2 AND l.status = 'diajukan' AND pe.mentor_id = $1)
              OR ($3 AND l.status = 'dikonfirmasi_mentor' AND d.pengguna_id = $1)"#,
        pengguna.id,
        mentor,
        dosen
    )
    .fetch_one(&status.db)
    .await?;

    let tugas = baris
        .into_iter()
        .filter_map(|b| {
            let st = StatusLogbook::dari_str(&b.status)?;
            Some(TugasLogbook {
                logbook_id: b.logbook_id,
                berkas_id: b.berkas_id,
                mahasiswa: b.mahasiswa,
                nim: b.nim,
                minggu_mulai: b.minggu_mulai.to_string(),
                minggu_selesai: (b.minggu_mulai + chrono::Duration::days(6)).to_string(),
                status: st,
                status_label: st.label(),
                sebagai: if b.giliran_mentor {
                    "mentor_mitra"
                } else {
                    "dosen_pembimbing"
                },
                status_sejak: b.status_sejak,
                umur_hari: b.umur_hari,
                tahap: TahapTenggat::dari_hari(b.umur_hari),
                terlambat: b.terlambat,
            })
        })
        .collect();
    Ok(Json(AntreanLogbook {
        total,
        tenggat_hari: TENGGAT_HARI,
        tugas,
    }))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn tahap_mengikuti_ambang_tujuh_sepuluh_dan_empat_belas_hari() {
        assert_eq!(TahapTenggat::dari_hari(0), TahapTenggat::Normal);
        assert_eq!(TahapTenggat::dari_hari(7), TahapTenggat::Normal);
        assert_eq!(TahapTenggat::dari_hari(8), TahapTenggat::LewatTenggat);
        assert_eq!(TahapTenggat::dari_hari(10), TahapTenggat::EskalasiPic);
        assert_eq!(TahapTenggat::dari_hari(13), TahapTenggat::EskalasiPic);
        assert_eq!(TahapTenggat::dari_hari(14), TahapTenggat::KasusBiro);
    }
}
