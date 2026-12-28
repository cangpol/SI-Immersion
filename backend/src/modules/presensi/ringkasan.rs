//! Persentase kehadiran per program bagi Biro Immersion (spesifikasi M6, baris "Tampilan"). Hanya membaca;
//! perhitungannya sama dengan peringatan dini kehadiran (`monitoring::peringatan`).

use axum::{extract::State, Json};
use serde::Serialize;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
    modules::monitoring::peringatan::kehadiran_per_program,
};

#[derive(Serialize, ToSchema)]
pub struct KehadiranProgramDto {
    pub program_id: Uuid,
    pub skema: String,
    pub periode: String,
    /// Mahasiswa yang sedang menjalani pelaksanaan.
    pub peserta: i64,
    pub hari_hadir: i32,
    pub hari_wajib: i32,
    /// Kosong bila belum ada hari kerja wajib.
    pub persen_hadir: Option<f64>,
}

/// Kehadiran tervalidasi per program yang sedang berjalan, semua prodi.
#[utoipa::path(get, path = "/api/presensi/ringkasan", operation_id = "presensi_ringkasan", responses(
    (status = 200, body = Vec<KehadiranProgramDto>),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Hanya Biro Immersion"),
))]
pub async fn ringkasan(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<KehadiranProgramDto>>, GalatApi> {
    wajib_peran(
        &pengguna,
        &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion],
    )?;
    let hadir = kehadiran_per_program(&status.db).await?;
    let ids: Vec<Uuid> = hadir.keys().copied().collect();
    let baris = sqlx::query!(
        "SELECT pg.id, s.nama AS skema, p.nama AS periode
         FROM program pg JOIN skema s ON s.id = pg.skema_id JOIN periode p ON p.id = pg.periode_id
         WHERE pg.id = ANY($1) ORDER BY p.tanggal_buka DESC, s.nama",
        &ids
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .filter_map(|r| {
                let k = hadir.get(&r.id)?;
                Some(KehadiranProgramDto {
                    program_id: r.id,
                    skema: r.skema,
                    periode: r.periode,
                    peserta: k.peserta,
                    hari_hadir: k.hadir,
                    hari_wajib: k.wajib,
                    persen_hadir: (k.wajib > 0)
                        .then(|| (f64::from(k.hadir) * 1000.0 / f64::from(k.wajib)).round() / 10.0),
                })
            })
            .collect(),
    ))
}
