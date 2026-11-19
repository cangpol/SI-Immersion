//! Ketercapaian CPL (M9). Dihitung dari data yang sudah ada, tanpa tabel baru: nilai akhir rekognisi terbaru per mata
//! kuliah -> pemetaan SKS yang sudah disahkan (versi terbaru per prodi dan skema) -> CPL yang dipetakan. Nilai sebuah CPL
//! untuk satu mahasiswa adalah rata-rata nilai mata kuliah yang memetakannya; CPL tercapai bila nilai itu mencapai
//! `periode.ambang_cpl`.

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
};

/// Peran yang boleh membaca ketercapaian CPL. Kaprodi dibatasi prodinya dan Dekan fakultasnya; sisanya seluruh prodi.
const PERAN_SEMUA: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Lpm,
    Peran::WrAkademik,
    Peran::Rektor,
];

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterCpl {
    /// Periode yang dilaporkan.
    pub periode_id: Uuid,
    /// Saring satu prodi (opsional).
    pub prodi_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BarisCpl {
    pub cpl_id: Uuid,
    pub kode: String,
    pub deskripsi: String,
    pub prodi_id: Uuid,
    pub prodi: String,
    /// Mahasiswa direkognisi yang mata kuliahnya memetakan CPL ini.
    pub peserta: i64,
    pub tercapai: i64,
    /// Kosong bila belum ada peserta (bukan 0%).
    pub persen: Option<f64>,
    pub rata_nilai: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KetercapaianCpl {
    pub periode_id: Uuid,
    pub periode: String,
    /// Nilai akhir minimal agar CPL tercapai; diatur per periode.
    pub ambang: f64,
    pub baris: Vec<BarisCpl>,
}

/// Ketercapaian CPL per prodi untuk satu periode, dari nilai yang sudah diposting ke SIAKAD.
#[utoipa::path(get, path = "/api/outcome/cpl", operation_id = "outcome_ketercapaian_cpl", params(ParameterCpl), responses(
    (status = 200, body = KetercapaianCpl),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn ketercapaian(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterCpl>,
) -> Result<Json<KetercapaianCpl>, GalatApi> {
    let semua = pengguna
        .peran
        .iter()
        .any(|p| PERAN_SEMUA.contains(&p.peran));
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Kaprodi)
        .filter_map(|p| match p.cakupan {
            Cakupan::Prodi(id) => Some(id),
            _ => None,
        })
        .collect();
    let fakultas: Vec<String> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Dekan)
        .filter_map(|p| match &p.cakupan {
            Cakupan::Fakultas(f) => Some(f.clone()),
            _ => None,
        })
        .collect();
    if !semua && prodi.is_empty() && fakultas.is_empty() {
        return Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki izin melihat ketercapaian CPL. Hubungi Biro IT bila seharusnya Anda memilikinya.".into(),
        ));
    }
    let periode = sqlx::query!(
        r#"SELECT nama, ambang_cpl::float8 AS "ambang!" FROM periode WHERE id = $1"#,
        q.periode_id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
    })?;
    let baris = sqlx::query!(
        r#"WITH nilai AS (
             SELECT DISTINCT ON (r.berkas_id, r.kode_mk)
                    r.berkas_id, r.kode_mk, r.nilai_angka, ms.prodi_id, b.program_id
             FROM rekognisi r
             JOIN berkas_immersion b ON b.id = r.berkas_id
             JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
             WHERE b.periode_id = $1
             ORDER BY r.berkas_id, r.kode_mk, r.versi DESC
           ), peta AS (
             SELECT DISTINCT ON (prodi_id, skema_id, kode_mk) id, prodi_id, skema_id, kode_mk
             FROM pemetaan_sks WHERE disahkan_pada IS NOT NULL
             ORDER BY prodi_id, skema_id, kode_mk, versi DESC
           ), per_berkas AS (
             SELECT n.berkas_id, pc.cpl_id, avg(n.nilai_angka) AS rata
             FROM nilai n
             JOIN program pr ON pr.id = n.program_id
             JOIN peta ON peta.prodi_id = n.prodi_id AND peta.skema_id = pr.skema_id AND peta.kode_mk = n.kode_mk
             JOIN pemetaan_sks_cpl pc ON pc.pemetaan_sks_id = peta.id
             GROUP BY n.berkas_id, pc.cpl_id
           )
           SELECT c.id AS cpl_id, c.kode, c.deskripsi, pd.id AS prodi_id, pd.nama AS prodi,
                  count(pb.berkas_id) AS "peserta!",
                  count(*) FILTER (WHERE pb.rata >= $2::float8::numeric) AS "tercapai!",
                  avg(pb.rata)::float8 AS rata_nilai
           FROM cpl c
           JOIN prodi pd ON pd.id = c.prodi_id
           LEFT JOIN per_berkas pb ON pb.cpl_id = c.id
           WHERE ($3::uuid IS NULL OR pd.id = $3)
             AND ($4 OR pd.id = ANY($5) OR pd.fakultas = ANY($6))
           GROUP BY c.id, c.kode, c.deskripsi, pd.id, pd.nama
           ORDER BY pd.nama, c.kode"#,
        q.periode_id,
        periode.ambang,
        q.prodi_id,
        semua,
        &prodi,
        &fakultas
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(KetercapaianCpl {
        periode_id: q.periode_id,
        periode: periode.nama,
        ambang: periode.ambang,
        baris: baris
            .into_iter()
            .map(|b| BarisCpl {
                persen: (b.peserta > 0)
                    .then(|| (b.tercapai as f64 * 1000.0 / b.peserta as f64).round() / 10.0),
                cpl_id: b.cpl_id,
                kode: b.kode,
                deskripsi: b.deskripsi,
                prodi_id: b.prodi_id,
                prodi: b.prodi,
                peserta: b.peserta,
                tercapai: b.tercapai,
                rata_nilai: b.rata_nilai.map(|r| (r * 100.0).round() / 100.0),
            })
            .collect(),
    }))
}
