//! Keputusan Mentor atas absen yang menunggu: di luar titik, tanpa kode, atau terpilih acak untuk dicek fotonya. Satu pintu: `POST /api/presensi/{id}/aksi`. Hanya Mentor pada penempatan
//! aktif berkas itu (dibaca dari penempatan, jadi ikut pindah bila PIC mengganti Mentor), hanya dari `menunggu`. Absen
//! yang lolos otomatis tidak punya aksi apa pun. Tenggat 3 hari kerja hanya penanda di antrean: tidak ada keputusan
//! otomatis dan tidak ada keputusan atas nama Mentor.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use super::absen::wajib_baca;
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, ObjekBerkas, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::pelaksanaan::logbook::sebagai_mentor,
};

/// Tenggat Mentor memutuskan, dalam hari kerja (Senin sampai Jumat) sejak diajukan.
pub const TENGGAT_HARI_KERJA: i32 = 3;
pub const MAKS_ALASAN: usize = 500;

/// Menolak 403 bila pengguna bukan Mentor penempatan aktif berkas ini.
pub(super) fn wajib_mentor(
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
    kerja: &str,
) -> Result<(), GalatApi> {
    if sebagai_mentor(pengguna, objek) {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(format!(
            "Hanya Mentor Mitra pada penempatan mahasiswa ini yang dapat {kerja}. Peran lain, termasuk Dosen Pembimbing dan Biro Immersion, tidak dapat memutuskan atas nama Mentor."
        )))
    }
}

/// Alasan wajib dan tidak kosong untuk penolakan.
pub(super) fn alasan_wajib(alasan: &Option<String>) -> Result<String, GalatApi> {
    let a = alasan.as_deref().map(str::trim).unwrap_or_default();
    if a.is_empty() || a.chars().count() > MAKS_ALASAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Penolakan wajib disertai alasan (maksimal {MAKS_ALASAN} karakter) agar mahasiswa tahu cara memperbaikinya."
        )));
    }
    Ok(a.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPresensi {
    /// Mentor membenarkan bahwa mahasiswa memang hadir bekerja.
    Konfirmasi,
    /// Mentor menolak; alasan wajib.
    Tolak,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiPresensi {
    pub aksi: AksiPresensi,
    /// Wajib untuk `tolak`; diabaikan untuk `konfirmasi`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilKeputusanPresensi {
    pub id: Uuid,
    /// `dikonfirmasi` atau `ditolak`.
    pub konfirmasi: String,
    pub alasan: Option<String>,
}

/// Mentor mengonfirmasi atau menolak absen yang menunggu. Absen yang ditolak tidak dihitung hadir dan tidak ada absen
/// susulan; mahasiswa melihat alasannya di kalender kehadiran.
#[utoipa::path(post, path = "/api/presensi/{id}/aksi", operation_id = "presensi_aksi",
    params(("id" = Uuid, Path, description = "ID presensi")), request_body = BodyAksiPresensi, responses(
    (status = 200, body = HasilKeputusanPresensi),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan Mentor penempatan ini atau di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Presensi tidak ada"),
    (status = 409, body = BodyGalat, description = "Absen tidak sedang menunggu konfirmasi"),
    (status = 422, body = BodyGalat, description = "Alasan penolakan belum diisi"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiPresensi>,
) -> Result<Json<HasilKeputusanPresensi>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let p = sqlx::query!(
        r#"SELECT berkas_id, konfirmasi::text AS "konfirmasi!" FROM presensi WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Presensi tidak ditemukan. Muat ulang antrean Anda.".into()))?;
    let objek = muat_objek_berkas(&mut *tx, p.berkas_id).await?;
    // Cakupan dulu: orang di luar cakupan menerima 403 apa pun aksinya.
    wajib_baca(&pengguna, &objek)?;
    wajib_mentor(&pengguna, &objek, "memutuskan absen")?;
    match p.konfirmasi.as_str() {
        "menunggu" => {}
        "tidak_perlu" => {
            return Err(GalatApi::UrutanTidakSah(
                "Absen ini sesuai titik dan sudah sah otomatis, jadi tidak perlu dikonfirmasi. Mentor hanya memutuskan absen yang menunggu.".into(),
            ))
        }
        _ => {
            return Err(GalatApi::UrutanTidakSah(
                "Absen ini sudah diputuskan dan keputusannya tidak dapat diubah. Muat ulang antrean Anda.".into(),
            ))
        }
    }
    let (ke, aksi, alasan) = match b.aksi {
        AksiPresensi::Konfirmasi => ("dikonfirmasi", "konfirmasi", None),
        AksiPresensi::Tolak => ("ditolak", "tolak", Some(alasan_wajib(&b.alasan)?)),
    };
    sqlx::query!(
        "UPDATE presensi SET konfirmasi = $2::text::konfirmasi_presensi, dikonfirmasi_oleh = $3,
                dikonfirmasi_pada = now(), alasan = $4 WHERE id = $1",
        id,
        ke,
        pengguna.id,
        alasan
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('presensi', $1, 'menunggu', $2, $3, $4, $5::text::peran, $6)",
        id,
        ke,
        aksi,
        pengguna.id,
        Peran::MentorMitra.sebagai_str(),
        alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: &format!("{aksi}_presensi"),
            entitas: "presensi",
            entitas_id: Some(id),
            peran: Some(Peran::MentorMitra),
            nilai_lama: Some(json!({ "konfirmasi": "menunggu" })),
            nilai_baru: Some(json!({ "konfirmasi": ke })),
            alasan: alasan.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(HasilKeputusanPresensi {
        id,
        konfirmasi: ke.into(),
        alasan,
    }))
}
