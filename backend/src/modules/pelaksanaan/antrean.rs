//! Antrean pemeriksa logbook, laporan, absen di luar titik, dan izin presensi: SATU antrean untuk Mentor dan Dosen
//! (absen dan izin hanya untuk Mentor, dengan tenggat 3 hari kerja). DITURUNKAN saat dibaca dari status,
//! penempatan aktif (Mentor), dan dosen berkas, bukan disalin ke tabel antrean: bila PIC mengganti Mentor di modul
//! Mitra, antreannya ikut pindah tanpa kode tambahan, dan begitu status berpindah tugasnya hilang sendiri. Tahap
//! eskalasi hari ke-10 dan ke-14 hanya ditampilkan di sini; yang bertindak adalah pembangkit di `jobs/pengingat.rs`
//! (pemberitahuan ke PIC Mitra atau Kaprodi, lalu kasus otomatis). Tugas `progress_report` (bulan yang sudah lewat tanpa
//! laporan) ikut diturunkan di sini.

use axum::{extract::State, Json};
use serde::Serialize;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::GalatApi,
    modules::presensi::{jadwal::hari_kerja_sesudah, keputusan::TENGGAT_HARI_KERJA},
};

/// Tenggat pemeriksa (hari). Lewat ini tugas ditandai; hari 10 dan 14 adalah ambang eskalasi.
pub const TENGGAT_HARI: i32 = 7;
pub const ESKALASI_PIC_HARI: i32 = 10;
pub const KASUS_BIRO_HARI: i32 = 14;
const BATAS_BARIS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TahapTenggat {
    /// Masih dalam tenggat 7 hari.
    Normal,
    /// Lewat 7 hari.
    LewatTenggat,
    /// Hari ke-10 atau lebih: pemberitahuan eskalasi dikirim pembangkit (PIC Mitra bila giliran Mentor, Kaprodi bila
    /// giliran Dosen Pembimbing).
    EskalasiPic,
    /// Hari ke-14 atau lebih: kasus otomatis dibuka untuk Staf Biro (jenis `mitra` untuk giliran Mentor, `akademik` untuk
    /// giliran Dosen).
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
pub struct TugasPemeriksa {
    /// `logbook`, `laporan`, `presensi`, `izin`, atau `progress_report`. Aksinya lewat `/api/pelaksanaan/logbook/{id}/aksi`,
    /// `/api/pelaksanaan/laporan/{id}/aksi`, `/api/presensi/{id}/aksi`, atau `/api/presensi/izin/{id}/aksi`
    /// sesuai jenis ini; `progress_report` diisi lewat `/api/monitoring/berkas/{berkas_id}/progress-report`.
    pub jenis: &'static str,
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    /// "Logbook", nama jenis laporan menurut Aturan Skema, "Absen masuk di luar titik" (atau "tanpa kode", ": cek foto acak"), atau jenis izin.
    pub judul: String,
    /// Nomor slot laporan; kosong untuk logbook.
    pub nomor: Option<i32>,
    /// Awal periode (Senin untuk logbook; tanggal kejadian untuk absen dan izin), TTTT-BB-HH.
    pub periode_mulai: String,
    pub periode_selesai: Option<String>,
    /// Peran Anda pada tugas ini: `mentor_mitra` (konfirmasi atau periksa) atau `dosen_pembimbing` (validasi atau terima).
    pub sebagai: &'static str,
    pub status_label: &'static str,
    /// Waktu tugas masuk status ini (UTC, ISO 8601).
    pub status_sejak: String,
    /// Hari penuh sejak masuk status ini.
    pub umur_hari: i32,
    pub tahap: TahapTenggat,
    /// Pengajuan pertama sudah lewat tenggat mahasiswa (hanya penanda).
    pub terlambat: bool,
}

#[derive(Serialize, ToSchema)]
pub struct AntreanPemeriksa {
    /// Jumlah seluruh tugas Anda (daftar dibatasi 100 baris).
    pub total: usize,
    pub tenggat_hari: i32,
    /// Tenggat Mentor untuk absen di luar titik dan izin, dalam hari kerja (Senin sampai Jumat).
    pub tenggat_presensi_hari_kerja: i32,
    /// Terlama lebih dulu.
    pub tugas: Vec<TugasPemeriksa>,
}

/// Logbook dan laporan yang menunggu Anda. Mentor melihat logbook yang diajukan dan laporan yang diunggah pada
/// penempatan aktifnya; Dosen Pembimbing melihat logbook yang sudah dikonfirmasi dan laporan yang sudah diperiksa
/// Mentor pada berkas bimbingannya. Orang yang memegang kedua peran melihat keduanya.
#[utoipa::path(get, path = "/api/pelaksanaan/antrean", operation_id = "pelaksanaan_antrean", responses(
    (status = 200, body = AntreanPemeriksa),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Mentor Mitra dan Dosen Pembimbing"),
))]
pub async fn antrean(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<AntreanPemeriksa>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::MentorMitra, Peran::DosenPembimbing])?;
    let mentor = pengguna.punya_peran(Peran::MentorMitra);
    let dosen = pengguna.punya_peran(Peran::DosenPembimbing);

    let baris = sqlx::query!(
        r#"SELECT jenis AS "jenis!", id AS "id!", berkas_id AS "berkas_id!", judul AS "judul!", nomor,
                  periode_mulai AS "periode_mulai!", periode_selesai,
                  mahasiswa AS "mahasiswa!", nim AS "nim!", giliran_mentor AS "giliran_mentor!",
                  to_char(status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  FLOOR(EXTRACT(EPOCH FROM (now() - status_sejak)) / 86400)::int AS "umur_hari!",
                  terlambat AS "terlambat!",
                  (status_sejak AT TIME ZONE 'Asia/Jakarta')::date AS "sejak_wib!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!"
           FROM (
               SELECT 'logbook'::text AS jenis, l.id, l.berkas_id, 'Logbook'::text AS judul, NULL::int AS nomor,
                      l.minggu_mulai AS periode_mulai, (l.minggu_mulai + 6) AS periode_selesai,
                      m.nama AS mahasiswa, m.nim, (l.status = 'diajukan') AS giliran_mentor, l.status_sejak,
                      (COALESCE(l.pertama_diajukan_pada, now())
                           > ((l.minggu_mulai + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second')) AS terlambat
               FROM logbook l
               JOIN berkas_immersion b ON b.id = l.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
               LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
               WHERE ($2 AND l.status = 'diajukan' AND pe.mentor_id = $1)
                  OR ($3 AND l.status = 'dikonfirmasi_mentor' AND d.pengguna_id = $1)
               UNION ALL
               SELECT 'laporan'::text, r.id, r.berkas_id, r.jenis, r.nomor, r.periode_mulai, r.periode_selesai,
                      m.nama, m.nim, (r.status = 'diunggah'), r.status_sejak,
                      COALESCE(r.pertama_diunggah_pada
                           > ((date_trunc('week', r.periode_selesai::timestamp) + interval '8 days')
                              AT TIME ZONE 'Asia/Jakarta' - interval '1 second'), false)
               FROM laporan r
               JOIN berkas_immersion b ON b.id = r.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
               LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
               WHERE ($2 AND r.status = 'diunggah' AND pe.mentor_id = $1)
                  OR ($3 AND r.status = 'diperiksa_mentor' AND d.pengguna_id = $1)
               UNION ALL
               SELECT 'presensi'::text, p.id, p.berkas_id, ('Absen ' || p.jenis::text || CASE WHEN p.hasil = 'di_luar_titik' THEN ' di luar titik'
                           WHEN p.kode_sah IS FALSE THEN ' tanpa kode' ELSE ': cek foto acak' END)::text,
                      NULL::int, p.tanggal, NULL::date, m.nama, m.nim, true, p.waktu, false
               FROM presensi p
               JOIN berkas_immersion b ON b.id = p.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
               WHERE $2 AND p.konfirmasi = 'menunggu' AND pe.mentor_id = $1
               UNION ALL
               SELECT 'izin'::text, i.id, i.berkas_id,
                      (CASE i.jenis::text WHEN 'lokasi_lain' THEN 'Izin lokasi lain' WHEN 'sakit' THEN 'Izin sakit'
                                          ELSE 'Izin' END)::text,
                      NULL::int, i.tanggal, NULL::date, m.nama, m.nim, true, i.diajukan_pada, false
               FROM izin_presensi i
               JOIN berkas_immersion b ON b.id = i.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
               WHERE $2 AND i.status = 'diajukan' AND pe.mentor_id = $1
               UNION ALL
               SELECT 'progress_report'::text, md5(pe.id::text || g.bulan::text)::uuid, b.id,
                      ('Progress report ' || to_char(g.bulan, 'YYYY-MM'))::text, NULL::int, g.bulan::date,
                      (g.bulan::date + interval '1 month' - interval '1 day')::date, m.nama, m.nim, true,
                      ((g.bulan + interval '1 month') AT TIME ZONE 'Asia/Jakarta'), false
               FROM penempatan pe
               JOIN berkas_immersion b ON b.id = pe.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               CROSS JOIN LATERAL generate_series(
                    date_trunc('month', pe.tanggal_mulai)::date,
                    (date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta') - interval '1 month')::date,
                    interval '1 month') AS g(bulan)
               WHERE $2 AND pe.status = 'aktif' AND pe.mentor_id = $1 AND b.status IN ('berjalan', 'intervensi')
                 AND NOT EXISTS (SELECT 1 FROM progress_report r
                                  WHERE r.penempatan_id = pe.id AND r.bulan = g.bulan::date)
           ) t
           ORDER BY status_sejak ASC, id"#,
        pengguna.id,
        mentor,
        dosen
    )
    .fetch_all(&status.db)
    .await?;

    let total = baris.len();
    let tugas = baris
        .into_iter()
        .take(BATAS_BARIS)
        .map(|b| TugasPemeriksa {
            jenis: match b.jenis.as_str() {
                "laporan" => "laporan",
                "presensi" => "presensi",
                "izin" => "izin",
                "progress_report" => "progress_report",
                _ => "logbook",
            },
            id: b.id,
            berkas_id: b.berkas_id,
            mahasiswa: b.mahasiswa,
            nim: b.nim,
            judul: b.judul,
            nomor: b.nomor,
            periode_mulai: b.periode_mulai.to_string(),
            periode_selesai: b.periode_selesai.map(|d| d.to_string()),
            sebagai: if b.giliran_mentor {
                "mentor_mitra"
            } else {
                "dosen_pembimbing"
            },
            status_label: match (b.jenis.as_str(), b.giliran_mentor) {
                ("presensi", _) => "Menunggu konfirmasi Mentor",
                ("izin", _) => "Menunggu keputusan Mentor",
                ("progress_report", _) => "Menunggu progress report dari Mentor",
                (_, true) => "Menunggu Mentor",
                (_, false) => "Menunggu Dosen",
            },
            status_sejak: b.status_sejak,
            umur_hari: b.umur_hari,
            tahap: if b.jenis == "progress_report" {
                // Hanya penanda lewat tenggat; eskalasi hari ke-10 dan ke-14 khusus tugas pemeriksa.
                if b.umur_hari > TENGGAT_HARI {
                    TahapTenggat::LewatTenggat
                } else {
                    TahapTenggat::Normal
                }
            } else if matches!(b.jenis.as_str(), "presensi" | "izin") {
                if hari_kerja_sesudah(b.sejak_wib, b.hari_ini) > TENGGAT_HARI_KERJA {
                    TahapTenggat::LewatTenggat
                } else {
                    TahapTenggat::Normal
                }
            } else {
                TahapTenggat::dari_hari(b.umur_hari)
            },
            terlambat: b.terlambat,
        })
        .collect();
    Ok(Json(AntreanPemeriksa {
        total,
        tenggat_hari: TENGGAT_HARI,
        tenggat_presensi_hari_kerja: TENGGAT_HARI_KERJA,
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
