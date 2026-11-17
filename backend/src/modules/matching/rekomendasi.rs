//! Antrean matching dan rekomendasi kecocokan untuk Staf Biro Immersion (dan Kepala Biro). Rekomendasi hanya
//! masukan: tidak mengubah apa pun. Shortlist ke mitra adalah langkah terpisah dan dilakukan Staf Biro.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use super::kecocokan::{self, Lowongan, Mahasiswa};
use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::GalatApi,
    modules::{berkas::detail::isian_dari_json, inbox::pola_cari},
};

const PERAN: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
const UKURAN_BAWAAN: i64 = 20;
const UKURAN_MAKS: i64 = 100;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterMatching {
    pub halaman: Option<i64>,
    pub ukuran: Option<i64>,
    /// Cari nama atau NIM mahasiswa.
    pub cari: Option<String>,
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
    /// Waktu berkas masuk status Matching (UTC, ISO 8601); yang paling lama menunggu tampil lebih dulu.
    pub status_sejak: String,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanMatching {
    pub berkas: Vec<BerkasMatching>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

/// Berkas berstatus Matching yang menunggu shortlist. Hanya Staf Biro dan Kepala Biro Immersion.
#[utoipa::path(get, path = "/api/matching/berkas", operation_id = "matching_daftar", params(ParameterMatching), responses(
    (status = 200, body = HalamanMatching),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterMatching>,
) -> Result<Json<HalamanMatching>, GalatApi> {
    wajib_peran(&pengguna, PERAN)?;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let pola = pola_cari(q.cari.as_deref());

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "total!" FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.status = 'matching' AND ($1::text IS NULL OR m.nama ILIKE $1 OR m.nim ILIKE $1)"#,
        pola
    )
    .fetch_one(&status.db)
    .await?;
    let baris = sqlx::query!(
        r#"SELECT b.id, m.nama AS mahasiswa, m.nim, pr.nama AS prodi, sk.nama AS "skema?",
                  (SELECT count(*) FROM preferensi p WHERE p.berkas_id = b.id) AS "jumlah_preferensi!",
                  to_char(b.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN program pg ON pg.id = b.program_id
           LEFT JOIN skema sk ON sk.id = pg.skema_id
           WHERE b.status = 'matching' AND ($1::text IS NULL OR m.nama ILIKE $1 OR m.nim ILIKE $1)
           ORDER BY b.status_sejak, b.id LIMIT $2 OFFSET $3"#,
        pola,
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
            })
            .collect(),
        total,
        halaman,
        ukuran,
    }))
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

    let isian = sqlx::query_scalar!("SELECT isi FROM isian_berkas WHERE berkas_id = $1", id)
        .fetch_optional(&status.db)
        .await?
        .map(|v| isian_dari_json(&v))
        .unwrap_or_default();
    let cpl: Vec<String> =
        sqlx::query_scalar!("SELECT deskripsi FROM cpl WHERE prodi_id = $1", b.prodi_id)
            .fetch_all(&status.db)
            .await?;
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
                 WHERE l.program_id = $1 AND l.status = 'dipublikasikan' AND m.status = 'aktif'",
                program
            )
            .fetch_all(&status.db)
            .await?
        }
        None => Vec::new(),
    };

    let mhs = Mahasiswa {
        minat: isian.minat.as_deref().unwrap_or(""),
        motivasi: isian.motivasi.as_deref().unwrap_or(""),
        cpl: &cpl,
    };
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
