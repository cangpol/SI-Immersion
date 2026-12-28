//! Antrean matching dan rekomendasi kecocokan untuk Staf Biro Immersion (dan Kepala Biro). Rekomendasi hanya
//! masukan: tidak mengubah apa pun. Shortlist ke mitra adalah langkah terpisah dan dilakukan Staf Biro.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use super::{
    kandidat::mitra_pic,
    kecocokan::{self, Lowongan, Mahasiswa},
};
use crate::{
    app::Status,
    auth::{wajib_peran, Cakupan, Pengguna, Peran},
    error::GalatApi,
    modules::{berkas::detail::isian_dari_json, inbox::pola_cari},
};

const PERAN: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
const UKURAN_BAWAAN: i64 = 20;
const UKURAN_MAKS: i64 = 100;

/// Tahap antrean Matching. Aksi M5 bersifat `hanya_modul` dan tidak muncul di Inbox, jadi tiap pihak menemukan
/// pekerjaannya di sini, disaring cakupan: Kaprodi prodinya, PIC mitra tempat penempatannya.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TahapMatching {
    /// Berkas Matching yang menunggu shortlist (Staf, Kepala).
    #[default]
    Shortlist,
    /// Berkas Diterima Mitra yang menunggu catatan CPL dan penetapan (Staf, Kepala, Kaprodi).
    Penetapan,
    /// Berkas Ditempatkan atau dengan amandemen LA berjalan, menunggu tanda tangan (Staf, Kepala, Kaprodi, PIC).
    La,
}

impl TahapMatching {
    fn peran(self) -> &'static [Peran] {
        match self {
            Self::Shortlist => PERAN,
            Self::Penetapan => &[
                Peran::StafBiroImmersion,
                Peran::KepalaBiroImmersion,
                Peran::Kaprodi,
            ],
            Self::La => &[
                Peran::StafBiroImmersion,
                Peran::KepalaBiroImmersion,
                Peran::Kaprodi,
                Peran::PicMitra,
            ],
        }
    }

    fn status(self) -> Vec<String> {
        match self {
            Self::Shortlist => vec!["matching".into()],
            Self::Penetapan => vec!["diterima_mitra".into()],
            Self::La => vec!["ditempatkan".into(), "la_lengkap".into()],
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterMatching {
    pub halaman: Option<i64>,
    pub ukuran: Option<i64>,
    /// Cari nama atau NIM mahasiswa.
    pub cari: Option<String>,
    /// Tahap antrean; bawaan `shortlist`.
    pub tahap: Option<TahapMatching>,
}

#[derive(Serialize, ToSchema)]
pub struct BerkasMatching {
    pub id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub skema: Option<String>,
    /// Jumlah preferensi lowongan yang dipilih mahasiswa (0 sampai 3).
    pub jumlah_preferensi: i64,
    /// Waktu berkas masuk status sekarang (UTC, ISO 8601); yang paling lama menunggu tampil lebih dulu.
    pub status_sejak: String,
    /// Lowongan kandidat yang diterima atau tempat penempatan aktif (tahap penetapan dan LA).
    pub lowongan: Option<String>,
    pub mitra: Option<String>,
    /// Hasil catatan CPL Kaprodi: benar = sesuai, salah = tidak sesuai, kosong = belum dicatat (tahap penetapan).
    pub catatan_cpl: Option<bool>,
    /// Status LA terbaru (tahap LA).
    pub la_status: Option<String>,
    /// Peran yang berikutnya menandatangani LA: mahasiswa, pic_mitra, atau kaprodi (tahap LA).
    pub la_giliran: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanMatching {
    pub berkas: Vec<BerkasMatching>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

fn giliran_la(status: &str) -> Option<&'static str> {
    match status {
        "draf" => Some("mahasiswa"),
        "ttd_mahasiswa" => Some("pic_mitra"),
        "ttd_mitra" => Some("kaprodi"),
        _ => None,
    }
}

/// Antrean Matching per tahap (`?tahap=shortlist|penetapan|la`, bawaan shortlist), disaring cakupan peran:
/// Staf dan Kepala Biro melihat semua; Kaprodi hanya prodinya; PIC Mitra hanya penempatan di mitranya.
#[utoipa::path(get, path = "/api/matching/berkas", operation_id = "matching_daftar", params(ParameterMatching), responses(
    (status = 200, body = HalamanMatching),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak untuk tahap ini"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterMatching>,
) -> Result<Json<HalamanMatching>, GalatApi> {
    let tahap = q.tahap.unwrap_or_default();
    wajib_peran(&pengguna, tahap.peran())?;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let pola = pola_cari(q.cari.as_deref());
    let statuses = tahap.status();
    let hanya_la_berjalan = tahap == TahapMatching::La;

    // Staf dan Kepala melihat semua; selain itu hanya prodi Kaprodi atau mitra PIC pengguna.
    let semua = wajib_peran(&pengguna, PERAN).is_ok();
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::Kaprodi, Cakupan::Prodi(id)) => Some(*id),
            _ => None,
        })
        .collect();
    let mitra = mitra_pic(&pengguna);

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN kandidat kd ON kd.berkas_id = b.id AND kd.status = 'diterima'
           LEFT JOIN penempatan pn ON pn.berkas_id = b.id AND pn.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = COALESCE(pn.lowongan_id, kd.lowongan_id)
           LEFT JOIN LATERAL (SELECT la.status FROM learning_agreement la WHERE la.penempatan_id = pn.id
                              ORDER BY la.versi DESC LIMIT 1) la ON true
           WHERE b.status::text = ANY($1)
             AND ($2::text IS NULL OR m.nama ILIKE $2 OR m.nim ILIKE $2)
             AND ($3 OR m.prodi_id = ANY($4) OR l.mitra_id = ANY($5))
             AND (NOT $6 OR b.status = 'ditempatkan' OR la.status IN ('draf', 'ttd_mahasiswa', 'ttd_mitra'))"#,
        &statuses,
        pola,
        semua,
        &prodi,
        &mitra,
        hanya_la_berjalan
    )
    .fetch_one(&status.db)
    .await?;
    let baris = sqlx::query!(
        r#"SELECT b.id, m.nama AS mahasiswa, m.nim, pr.nama AS prodi, sk.nama AS "skema?",
                  (SELECT count(*) FROM preferensi p WHERE p.berkas_id = b.id) AS "jumlah_preferensi!",
                  to_char(b.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  l.judul AS "lowongan?", mt.nama AS "mitra?", cc.sesuai AS "catatan_cpl?", la.status::text AS "la_status?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN program pg ON pg.id = b.program_id
           LEFT JOIN skema sk ON sk.id = pg.skema_id
           LEFT JOIN kandidat kd ON kd.berkas_id = b.id AND kd.status = 'diterima'
           LEFT JOIN penempatan pn ON pn.berkas_id = b.id AND pn.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = COALESCE(pn.lowongan_id, kd.lowongan_id)
           LEFT JOIN mitra mt ON mt.id = l.mitra_id
           LEFT JOIN catatan_cpl cc ON cc.berkas_id = b.id AND cc.kandidat_id = kd.id
           LEFT JOIN LATERAL (SELECT la.status FROM learning_agreement la WHERE la.penempatan_id = pn.id
                              ORDER BY la.versi DESC LIMIT 1) la ON true
           WHERE b.status::text = ANY($1)
             AND ($2::text IS NULL OR m.nama ILIKE $2 OR m.nim ILIKE $2)
             AND ($3 OR m.prodi_id = ANY($4) OR l.mitra_id = ANY($5))
             AND (NOT $6 OR b.status = 'ditempatkan' OR la.status IN ('draf', 'ttd_mahasiswa', 'ttd_mitra'))
           ORDER BY b.status_sejak, b.id LIMIT $7 OFFSET $8"#,
        &statuses,
        pola,
        semua,
        &prodi,
        &mitra,
        hanya_la_berjalan,
        ukuran,
        (halaman - 1) * ukuran
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(HalamanMatching {
        berkas: baris
            .into_iter()
            .map(|r| BerkasMatching {
                id: r.id,
                mahasiswa: r.mahasiswa,
                nim: r.nim,
                prodi: r.prodi,
                skema: r.skema,
                jumlah_preferensi: r.jumlah_preferensi,
                status_sejak: r.status_sejak,
                lowongan: r.lowongan,
                mitra: r.mitra,
                catatan_cpl: r.catatan_cpl,
                la_giliran: r
                    .la_status
                    .as_deref()
                    .and_then(giliran_la)
                    .map(str::to_string),
                la_status: r.la_status,
            })
            .collect(),
        total,
        halaman,
        ukuran,
    }))
}

/// Bahan kecocokan seorang mahasiswa: isian minat dan motivasi berkasnya, dan CPL prodinya.
pub(super) struct Profil {
    minat: String,
    motivasi: String,
    cpl: Vec<String>,
}

impl Profil {
    pub(super) fn sebagai_mahasiswa(&self) -> Mahasiswa<'_> {
        Mahasiswa {
            minat: &self.minat,
            motivasi: &self.motivasi,
            cpl: &self.cpl,
        }
    }

    pub(super) fn minat_terisi(&self) -> bool {
        !(self.minat.trim().is_empty() && self.motivasi.trim().is_empty())
    }
}

/// `berkas_id` kosong berarti mahasiswa belum mendaftar: hanya CPL prodi yang dipakai.
pub(super) async fn muat_profil(
    db: &sqlx::PgPool,
    berkas_id: Option<Uuid>,
    prodi_id: Uuid,
) -> Result<Profil, sqlx::Error> {
    let isian = sqlx::query_scalar!(
        "SELECT isi FROM isian_berkas WHERE berkas_id = $1",
        berkas_id
    )
    .fetch_optional(db)
    .await?
    .map(|v| isian_dari_json(&v))
    .unwrap_or_default();
    Ok(Profil {
        minat: isian.minat.unwrap_or_default(),
        motivasi: isian.motivasi.unwrap_or_default(),
        cpl: sqlx::query_scalar!("SELECT deskripsi FROM cpl WHERE prodi_id = $1", prodi_id)
            .fetch_all(db)
            .await?,
    })
}

#[derive(Serialize, ToSchema)]
pub struct LowonganRekomendasi {
    pub lowongan_id: Uuid,
    pub judul: String,
    pub mitra: String,
    pub lokasi: Option<String>,
    pub kuota: i32,
    /// 0 sampai 100. Hanya petunjuk; keputusan di tangan Staf Biro.
    pub skor: u8,
    /// Istilah minat atau motivasi mahasiswa yang muncul di lowongan.
    pub istilah_minat: Vec<String>,
    /// Istilah CPL prodi yang muncul di lowongan.
    pub istilah_cpl: Vec<String>,
    /// Urutan preferensi bila mahasiswa memilih lowongan ini (1 sampai 3).
    pub urutan_pilihan: Option<i16>,
}

#[derive(Serialize, ToSchema)]
pub struct RekomendasiBerkas {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub jumlah_preferensi: i64,
    /// Lowongan Dipublikasikan untuk program berkas ini, skor tertinggi lebih dulu.
    pub lowongan: Vec<LowonganRekomendasi>,
}

/// Rekomendasi kecocokan lowongan untuk satu berkas Matching (minat, kompetensi, CPL prodi, dan preferensi
/// mahasiswa). Dihitung saat diminta dan tidak disimpan.
#[utoipa::path(get, path = "/api/matching/berkas/{id}/rekomendasi", operation_id = "matching_rekomendasi",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = RekomendasiBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak berstatus Matching"),
))]
pub async fn rekomendasi(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<RekomendasiBerkas>, GalatApi> {
    wajib_peran(&pengguna, PERAN)?;
    let b = sqlx::query!(
        r#"SELECT b.status::text AS "status!", b.program_id, m.nama AS mahasiswa, m.nim, m.prodi_id, pr.nama AS prodi
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into()))?;
    if b.status != "matching" {
        return Err(GalatApi::UrutanTidakSah(
            "Rekomendasi hanya tersedia untuk berkas berstatus Matching. Muat ulang daftar untuk melihat berkas yang menunggu.".into(),
        ));
    }

    let profil = muat_profil(&status.db, Some(id), b.prodi_id).await?;
    let pilihan = sqlx::query!(
        "SELECT lowongan_id, urutan FROM preferensi WHERE berkas_id = $1",
        id
    )
    .fetch_all(&status.db)
    .await?;

    let kandidat = match b.program_id {
        Some(program) => {
            sqlx::query!(
                "SELECT l.id, l.judul, l.deskripsi, l.kompetensi, l.lokasi, l.kuota, m.nama AS mitra
                 FROM lowongan l JOIN mitra m ON m.id = l.mitra_id
                 WHERE l.program_id = $1 AND lowongan_tayang(l.id)",
                program
            )
            .fetch_all(&status.db)
            .await?
        }
        None => Vec::new(),
    };

    let mhs = profil.sebagai_mahasiswa();
    let mut lowongan: Vec<LowonganRekomendasi> = kandidat
        .into_iter()
        .map(|l| {
            let urutan = pilihan
                .iter()
                .find(|p| p.lowongan_id == l.id)
                .map(|p| p.urutan);
            let h = kecocokan::nilai(
                &mhs,
                &Lowongan {
                    judul: &l.judul,
                    deskripsi: l.deskripsi.as_deref(),
                    kompetensi: l.kompetensi.as_deref(),
                },
                urutan,
            );
            LowonganRekomendasi {
                lowongan_id: l.id,
                judul: l.judul,
                mitra: l.mitra,
                lokasi: l.lokasi,
                kuota: l.kuota,
                skor: h.skor,
                istilah_minat: h.istilah_minat,
                istilah_cpl: h.istilah_cpl,
                urutan_pilihan: urutan,
            }
        })
        .collect();
    lowongan.sort_by(|a, c| c.skor.cmp(&a.skor).then_with(|| a.judul.cmp(&c.judul)));

    Ok(Json(RekomendasiBerkas {
        berkas_id: id,
        mahasiswa: b.mahasiswa,
        nim: b.nim,
        prodi: b.prodi,
        jumlah_preferensi: pilihan.len() as i64,
        lowongan,
    }))
}
