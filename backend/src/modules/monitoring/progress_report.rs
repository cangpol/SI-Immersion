//! Progress report bulanan dari Mentor Mitra (M7): satu per penempatan per bulan kalender (WIB), berisi nilai formatif
//! 0 sampai 100, ringkasan kinerja, dan catatan perbaikan. HANYA Mentor penempatan aktif yang mengisi. Koreksi berupa
//! versi baru; versi lama tidak diubah dan tidak dihapus (dijaga trigger). Mahasiswa tidak melihat nilai formatif karena
//! nilai sementara adalah wilayah asesmen (M8). Bulan yang sudah lewat tanpa laporan diturunkan saat dibaca, bukan disalin.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use super::kasus::{kunci_unik, teks_wajib};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{cakupan::peran_boleh_lihat_berkas, muat_objek_berkas, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::pelaksanaan::logbook::sebagai_mentor,
};

pub const MAKS_TEKS: usize = 2000;
/// Status berkas yang punya progress report (penempatan berjalan sampai selesai).
const STATUS_BERKAS: &[&str] = &["berjalan", "intervensi", "selesai"];
/// Peran yang boleh membaca progress report sebuah berkas (cakupannya tetap diperiksa).
const PERAN_PEMBACA: &[Peran] = &[
    Peran::MentorMitra,
    Peran::DosenPembimbing,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

#[derive(Debug, Serialize, ToSchema)]
pub struct ProgressReportDto {
    pub id: Uuid,
    /// TTTT-BB.
    pub bulan: String,
    /// Versi terbaru bulan ini; versi sebelumnya tetap tersimpan.
    pub versi: i32,
    pub nilai_formatif: i16,
    pub ringkasan: String,
    pub catatan: Option<String>,
    pub diisi_oleh: String,
    /// UTC, ISO 8601.
    pub diisi_pada: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DaftarProgressReport {
    /// Versi terbaru tiap bulan, bulan terbaru lebih dulu.
    pub laporan: Vec<ProgressReportDto>,
    /// Bulan penempatan yang sudah lewat dan belum ada laporannya (TTTT-BB).
    pub bulan_belum_diisi: Vec<String>,
    /// Bulan berjalan menurut jam server (TTTT-BB); boleh dilaporkan lebih awal. Klien tidak menghitung waktunya sendiri.
    pub bulan_berjalan: String,
    /// Anda Mentor penempatan ini dan berkasnya masih dalam pelaksanaan.
    pub boleh_mengisi: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyProgressReport {
    /// TTTT-BB: bulan dalam masa penempatan, sampai bulan berjalan.
    pub bulan: String,
    /// 0 sampai 100.
    pub nilai_formatif: i32,
    pub ringkasan: String,
    pub catatan: Option<String>,
}

fn label_bulan(b: NaiveDate) -> String {
    format!("{:04}-{:02}", b.year(), b.month())
}

async fn status_berkas(
    koneksi: &mut sqlx::PgConnection,
    berkas_id: Uuid,
) -> Result<String, GalatApi> {
    Ok(sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(koneksi)
    .await?)
}

/// Mentor mengisi progress report sebuah bulan. Mengisi bulan yang sudah ada membuat versi baru (koreksi).
#[utoipa::path(post, path = "/api/monitoring/berkas/{id}/progress-report", operation_id = "monitoring_isi_progress_report",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyProgressReport, responses(
    (status = 201, body = ProgressReportDto),
    (status = 403, body = BodyGalat, description = "Bukan Mentor penempatan aktif berkas ini"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas tidak dalam pelaksanaan atau tidak ada penempatan aktif"),
    (status = 422, body = BodyGalat, description = "Bulan atau isian tidak sah"),
))]
pub async fn isi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyProgressReport>,
) -> Result<(StatusCode, Json<ProgressReportDto>), GalatApi> {
    let mut tx = status.db.begin().await?;
    let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;
    if !sebagai_mentor(&pengguna, &objek) {
        return Err(GalatApi::Dilarang(
            "Hanya Mentor Mitra pada penempatan mahasiswa ini yang dapat mengisi progress report. Peran lain, termasuk Dosen Pembimbing dan Biro Immersion, tidak dapat mengisinya atas nama Mentor.".into(),
        ));
    }
    let bulan =
        NaiveDate::parse_from_str(&format!("{}-01", b.bulan.trim()), "%Y-%m-%d").map_err(|_| {
            GalatApi::DataTidakValid("Bulan harus berformat TTTT-BB, misalnya 2026-11.".into())
        })?;
    if !(0..=100).contains(&b.nilai_formatif) {
        return Err(GalatApi::DataTidakValid(
            "Nilai formatif harus berupa angka 0 sampai 100.".into(),
        ));
    }
    let ringkasan = teks_wajib(&b.ringkasan, "Ringkasan kinerja", MAKS_TEKS)?;
    let catatan = match b
        .catatan
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) if c.chars().count() > MAKS_TEKS => {
            return Err(GalatApi::DataTidakValid(format!(
                "Catatan perbaikan paling banyak {MAKS_TEKS} karakter. Ringkas lalu simpan lagi."
            )))
        }
        c => c.map(str::to_string),
    };
    if !STATUS_BERKAS.contains(&status_berkas(&mut tx, berkas_id).await?.as_str()) {
        return Err(GalatApi::UrutanTidakSah(
            "Progress report hanya bisa diisi selama berkas dalam pelaksanaan.".into(),
        ));
    }
    let pe = sqlx::query!(
        "SELECT id, tanggal_mulai FROM penempatan WHERE berkas_id = $1 AND status = 'aktif' FOR UPDATE",
        berkas_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::UrutanTidakSah(
            "Berkas ini tidak punya penempatan aktif. Muat ulang halaman berkasnya.".into(),
        )
    })?;
    let bulan_ini = sqlx::query_scalar!(
        r#"SELECT date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta')::date AS "b!""#
    )
    .fetch_one(&mut *tx)
    .await?;
    let bulan_mulai = pe.tanggal_mulai.with_day(1).unwrap_or(pe.tanggal_mulai);
    if bulan < bulan_mulai || bulan > bulan_ini {
        return Err(GalatApi::DataTidakValid(format!(
            "Bulan {} di luar masa penempatan atau belum tiba. Pilih bulan antara {} dan {}.",
            label_bulan(bulan),
            label_bulan(bulan_mulai),
            label_bulan(bulan_ini)
        )));
    }
    let versi = sqlx::query_scalar!(
        r#"SELECT COALESCE(max(versi), 0) + 1 AS "v!" FROM progress_report WHERE penempatan_id = $1 AND bulan = $2"#,
        pe.id,
        bulan
    )
    .fetch_one(&mut *tx)
    .await?;
    let nilai = i16::try_from(b.nilai_formatif).unwrap_or(0);
    let id = match sqlx::query_scalar!(
        "INSERT INTO progress_report (berkas_id, penempatan_id, bulan, versi, nilai_formatif, ringkasan, catatan, diisi_oleh)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        berkas_id,
        pe.id,
        bulan,
        versi,
        nilai,
        ringkasan,
        catatan,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(e) if kunci_unik(&e) => {
            return Err(GalatApi::Konflik(
                "Progress report bulan ini baru saja diisi dari perangkat lain. Muat ulang lalu isi ulang bila perlu.".into(),
            ))
        }
        Err(e) => return Err(e.into()),
    };
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "isi_progress_report",
            entitas: "progress_report",
            entitas_id: Some(id),
            peran: Some(Peran::MentorMitra),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "berkas_id": berkas_id, "bulan": label_bulan(bulan), "versi": versi, "nilai_formatif": nilai
            })),
            alasan: None,
        },
    )
    .await?;
    let r = sqlx::query!(
        r#"SELECT to_char(diisi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diisi_pada!" FROM progress_report WHERE id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(ProgressReportDto {
            id,
            bulan: label_bulan(bulan),
            versi,
            nilai_formatif: nilai,
            ringkasan,
            catatan,
            diisi_oleh: pengguna.nama.clone(),
            diisi_pada: r.diisi_pada,
        }),
    ))
}

/// Progress report sebuah berkas: versi terbaru tiap bulan dan bulan yang belum diisi. Hanya Mentor berkas itu, Dosen
/// Pembimbing, Kaprodi prodi mahasiswa, Staf, dan Kepala Biro.
#[utoipa::path(get, path = "/api/monitoring/berkas/{id}/progress-report", operation_id = "monitoring_daftar_progress_report",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DaftarProgressReport),
    (status = 403, body = BodyGalat, description = "Peran atau cakupan tidak sesuai"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DaftarProgressReport>, GalatApi> {
    let mut koneksi = status.db.acquire().await?;
    let objek = muat_objek_berkas(&mut *koneksi, berkas_id).await?;
    wajib_peran(&pengguna, PERAN_PEMBACA)?;
    if !pengguna.peran.iter().any(|p| {
        PERAN_PEMBACA.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, &objek)
    }) {
        return Err(GalatApi::Dilarang(
            "Progress report ini di luar cakupan Anda. Hanya Mentor, Dosen Pembimbing, Kaprodi, dan Biro Immersion yang dapat membacanya.".into(),
        ));
    }
    let laporan = sqlx::query!(
        r#"SELECT DISTINCT ON (r.bulan) r.id, r.bulan, r.versi, r.nilai_formatif, r.ringkasan, r.catatan,
                  u.nama AS diisi_oleh,
                  to_char(r.diisi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diisi_pada!"
           FROM progress_report r JOIN pengguna u ON u.id = r.diisi_oleh
           WHERE r.berkas_id = $1
           ORDER BY r.bulan DESC, r.versi DESC"#,
        berkas_id
    )
    .fetch_all(&mut *koneksi)
    .await?
    .into_iter()
    .map(|r| ProgressReportDto {
        id: r.id,
        bulan: label_bulan(r.bulan),
        versi: r.versi,
        nilai_formatif: r.nilai_formatif,
        ringkasan: r.ringkasan,
        catatan: r.catatan,
        diisi_oleh: r.diisi_oleh,
        diisi_pada: r.diisi_pada,
    })
    .collect();
    let belum = sqlx::query_scalar!(
        r#"SELECT to_char(g.bulan, 'YYYY-MM') AS "bulan!"
           FROM penempatan pe
           CROSS JOIN LATERAL generate_series(
                date_trunc('month', pe.tanggal_mulai)::date,
                (date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta') - interval '1 month')::date,
                interval '1 month') AS g(bulan)
           WHERE pe.berkas_id = $1 AND pe.status = 'aktif'
             AND NOT EXISTS (SELECT 1 FROM progress_report r
                              WHERE r.penempatan_id = pe.id AND r.bulan = g.bulan::date)
           ORDER BY g.bulan"#,
        berkas_id
    )
    .fetch_all(&mut *koneksi)
    .await?;
    let bulan_berjalan = sqlx::query_scalar!(
        r#"SELECT to_char(date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta'), 'YYYY-MM') AS "b!""#
    )
    .fetch_one(&mut *koneksi)
    .await?;
    let boleh_mengisi = sebagai_mentor(&pengguna, &objek)
        && STATUS_BERKAS.contains(&status_berkas(&mut koneksi, berkas_id).await?.as_str());
    Ok(Json(DaftarProgressReport {
        laporan,
        bulan_belum_diisi: belum,
        bulan_berjalan,
        boleh_mengisi,
    }))
}
