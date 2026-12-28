//! Daftar Berkas Immersion bagi pengelola dan pemeriksa: satu daftar baca untuk menu Berkas, Pelaksanaan, dan Presensi.
//! Tidak ada aksi di sini; keputusan tetap lewat Inbox dan halaman berkasnya. Cakupan memakai aturan yang sama dengan
//! detail berkas (`peran_boleh_lihat_berkas`), dan angka kehadiran memakai perhitungan peringatan dini, jadi tidak ada
//! aturan yang ditulis dua kali.

use std::collections::HashMap;

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{
        cakupan::{peran_boleh_lihat_berkas, ObjekBerkas},
        wajib_peran, Pengguna, Peran,
    },
    error::GalatApi,
    modules::{
        inbox::pola_cari, monitoring::peringatan::kehadiran_berkas,
        pelaksanaan::logbook::PERAN_PEMBACA,
    },
    workflow::StatusBerkas,
};

/// Peran yang menunya memuat daftar berkas, pelaksanaan, atau presensi. Mahasiswa memakai "Berkas Saya".
const PERAN_DAFTAR: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Kaprodi,
    Peran::DosenPembimbing,
    Peran::MentorMitra,
    Peran::PicMitra,
    Peran::Baa,
    Peran::BiroKemahasiswaan,
];

const UKURAN_BAWAAN: usize = 20;
const UKURAN_MAKS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KelompokBerkas {
    /// Draf sampai Eligible.
    Pendaftaran,
    /// Matching sampai LA Lengkap.
    Penempatan,
    /// Berjalan dan Intervensi.
    Pelaksanaan,
    /// Selesai pelaksanaan sampai Ditutup.
    Asesmen,
    /// Tidak lolos, kedaluwarsa, mengundurkan diri, dan dibatalkan.
    Berhenti,
}

impl KelompokBerkas {
    fn dari(status: StatusBerkas) -> Self {
        use StatusBerkas::*;
        match status {
            Draf | Diajukan | Terverifikasi | Eligible => Self::Pendaftaran,
            Matching | DiterimaMitra | Ditempatkan | LaLengkap => Self::Penempatan,
            Berjalan | Intervensi => Self::Pelaksanaan,
            Selesai | Dinilai | Direkognisi | Ditutup => Self::Asesmen,
            TidakLolos | Kedaluwarsa | MengundurkanDiri | Dibatalkan => Self::Berhenti,
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterDaftarBerkas {
    /// Mulai dari 1.
    pub halaman: Option<usize>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<usize>,
    /// Cari nama mahasiswa, NIM, nama prodi, atau nama mitra.
    pub cari: Option<String>,
    /// Kosong = semua tahap.
    pub kelompok: Option<KelompokBerkas>,
}

#[derive(Serialize, ToSchema)]
pub struct RingkasanPelaksanaan {
    pub logbook_menunggu_mentor: i64,
    pub logbook_menunggu_dosen: i64,
    pub logbook_divalidasi: i64,
    /// Absen di luar titik dan izin yang belum diputuskan Mentor.
    pub presensi_menunggu: i64,
    /// Hari hadir tervalidasi dan hari kerja wajib sejak penempatan sampai kemarin.
    pub hari_hadir: i32,
    pub hari_wajib: i32,
    /// Kosong bila belum ada hari kerja wajib atau jadwal kerja di LA.
    pub persen_hadir: Option<f64>,
}

#[derive(Serialize, ToSchema)]
pub struct BarisBerkas {
    pub id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub periode: String,
    /// Kosong selama mahasiswa belum memilih program.
    pub skema: Option<String>,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    /// Mitra pada penempatan aktif.
    pub mitra: Option<String>,
    /// Dosen Pembimbing yang masih aktif.
    pub pembimbing: Option<String>,
    /// Hanya untuk berkas Berjalan atau Intervensi, bagi pembaca pelaksanaan dan PIC Mitra.
    pub pelaksanaan: Option<RingkasanPelaksanaan>,
    /// Anda boleh membuka isi logbook, laporan, dan kehadirannya (PIC Mitra hanya melihat jumlahnya).
    pub boleh_buka_pelaksanaan: bool,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanDaftarBerkas {
    pub berkas: Vec<BarisBerkas>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

/// Berkas di dalam cakupan Anda, urut nama. Hanya membaca.
#[utoipa::path(get, path = "/api/berkas", operation_id = "berkas_daftar", params(ParameterDaftarBerkas), responses(
    (status = 200, body = HalamanDaftarBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran Anda tidak mengelola berkas mahasiswa"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterDaftarBerkas>,
) -> Result<Json<HalamanDaftarBerkas>, GalatApi> {
    wajib_peran(&pengguna, PERAN_DAFTAR)?;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let statuses: Vec<String> = StatusBerkas::SEMUA
        .iter()
        .filter(|s| q.kelompok.is_none_or(|k| KelompokBerkas::dari(**s) == k))
        .map(|s| s.sebagai_str().to_string())
        .collect();

    let mencakup = |peran: &[Peran], objek: &ObjekBerkas| {
        pengguna
            .peran
            .iter()
            .any(|p| peran.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, objek))
    };

    let semua: Vec<(BarisBerkas, bool)> = sqlx::query!(
        r#"SELECT b.id, b.status AS "status: StatusBerkas", m.nama AS mahasiswa, m.nim, m.prodi_id,
                  m.pengguna_id AS mahasiswa_pengguna_id, pr.nama AS prodi, pr.fakultas, p.nama AS periode,
                  s.nama AS "skema?", mi.nama AS "mitra?", l.mitra_id AS "mitra_id?", pe.mentor_id AS "mentor_id?",
                  d.nama AS "pembimbing?", d.pengguna_id AS "dosen_pengguna_id?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           JOIN periode p ON p.id = b.periode_id
           LEFT JOIN program pg ON pg.id = b.program_id
           LEFT JOIN skema s ON s.id = pg.skema_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = pe.lowongan_id
           LEFT JOIN mitra mi ON mi.id = l.mitra_id
           WHERE b.status::text = ANY($1)
             AND ($2::text IS NULL OR m.nama ILIKE $2 OR m.nim ILIKE $2 OR pr.nama ILIKE $2 OR mi.nama ILIKE $2)
           ORDER BY m.nama, p.tanggal_buka DESC, b.id"#,
        &statuses,
        pola_cari(q.cari.as_deref())
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .filter_map(|r| {
        let objek = ObjekBerkas {
            berkas_id: r.id,
            mahasiswa_pengguna_id: r.mahasiswa_pengguna_id,
            prodi_id: r.prodi_id,
            fakultas: r.fakultas,
            dosen_pembimbing_pengguna_id: r.dosen_pengguna_id,
            mitra_id: r.mitra_id,
            mentor_pengguna_id: r.mentor_id,
        };
        if !mencakup(PERAN_DAFTAR, &objek) {
            return None;
        }
        let berjalan = KelompokBerkas::dari(r.status) == KelompokBerkas::Pelaksanaan;
        let boleh_buka = berjalan && mencakup(PERAN_PEMBACA, &objek);
        let lihat_jumlah = boleh_buka || (berjalan && mencakup(&[Peran::PicMitra], &objek));
        Some((
            BarisBerkas {
                id: r.id,
                mahasiswa: r.mahasiswa,
                nim: r.nim,
                prodi: r.prodi,
                periode: r.periode,
                skema: r.skema,
                status: r.status,
                status_label: r.status.label(),
                mitra: r.mitra,
                pembimbing: r.pembimbing,
                pelaksanaan: None,
                boleh_buka_pelaksanaan: boleh_buka,
            },
            lihat_jumlah,
        ))
    })
    .collect();

    let total = semua.len() as i64;
    let mut baris: Vec<(BarisBerkas, bool)> = semua
        .into_iter()
        .skip((halaman - 1).saturating_mul(ukuran))
        .take(ukuran)
        .collect();
    let ids: Vec<Uuid> = baris.iter().filter(|b| b.1).map(|b| b.0.id).collect();
    let mut ringkasan = muat_pelaksanaan(&status.db, &ids).await?;
    for (b, _) in &mut baris {
        b.pelaksanaan = ringkasan.remove(&b.id);
    }

    Ok(Json(HalamanDaftarBerkas {
        berkas: baris.into_iter().map(|b| b.0).collect(),
        total,
        halaman: halaman as i64,
        ukuran: ukuran as i64,
    }))
}

async fn muat_pelaksanaan(
    db: &sqlx::PgPool,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, RingkasanPelaksanaan>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let hadir = kehadiran_berkas(db, ids).await?;
    Ok(sqlx::query!(
        r#"SELECT b.id AS "id!",
                  (SELECT count(*) FROM logbook WHERE berkas_id = b.id AND status = 'diajukan') AS "mentor!",
                  (SELECT count(*) FROM logbook WHERE berkas_id = b.id AND status = 'dikonfirmasi_mentor') AS "dosen!",
                  (SELECT count(*) FROM logbook WHERE berkas_id = b.id AND status = 'divalidasi_pembimbing') AS "valid!",
                  (SELECT count(*) FROM presensi WHERE berkas_id = b.id AND konfirmasi = 'menunggu')
                + (SELECT count(*) FROM izin_presensi WHERE berkas_id = b.id AND status = 'diajukan') AS "presensi!"
           FROM unnest($1::uuid[]) AS b(id)"#,
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| {
        let k = hadir.get(&r.id);
        (
            r.id,
            RingkasanPelaksanaan {
                logbook_menunggu_mentor: r.mentor,
                logbook_menunggu_dosen: r.dosen,
                logbook_divalidasi: r.valid,
                presensi_menunggu: r.presensi,
                hari_hadir: k.map_or(0, |k| k.hadir),
                hari_wajib: k.map_or(0, |k| k.wajib),
                persen_hadir: k.and_then(|k| k.persen()).map(|p| (p * 10.0).round() / 10.0),
            },
        )
    })
    .collect())
}
