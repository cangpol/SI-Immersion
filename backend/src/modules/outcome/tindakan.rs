//! Tindakan perbaikan (M9). Satu pintu masuk: tindakan hanya lahir dari evaluasi PPEPP yang sudah ditetapkan (dibuat
//! LPM) atau dari instrumen survei yang sudah dibuka (dibuat Biro Layanan Immersion). Tindakan menyasar M1 (pemilik:
//! Kaprodi prodi yang disebut) atau M2 (pemilik: Biro Layanan Immersion) pada periode berikutnya. Pembuat tidak boleh
//! mengerjakan atau menolak tindakannya sendiri. Frontend hanya mengirim aksi `mulai`, `selesaikan`, atau `tolak`.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::monitoring::kasus::{catat_riwayat, CatatRiwayat},
};

use super::{
    ppepp::{Standar, PERAN_PPEPP},
    survei::{PERAN_BACA, PERAN_KELOLA},
};

const MAKS_TEKS: usize = 2000;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterTindakan {
    /// Periode asal temuan (opsional).
    pub periode_id: Option<Uuid>,
    /// `terbuka`, `dikerjakan`, `selesai`, atau `ditolak` (opsional).
    pub status: Option<String>,
    /// Hanya tindakan yang menunggu aksi Anda.
    pub menunggu_saya: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TindakanDto {
    pub id: Uuid,
    pub periode_id: Uuid,
    pub periode: String,
    /// Periode berikutnya yang dituju; kosong bila periode berikutnya belum dijadwalkan.
    pub periode_sasaran: Option<String>,
    /// `survei` atau `ppepp`.
    pub sumber: String,
    pub evaluasi_id: Option<Uuid>,
    pub standar: Option<String>,
    pub instrumen_id: Option<Uuid>,
    pub instrumen: Option<String>,
    pub temuan: String,
    /// `m1` (Kurikulum dan Kebijakan, pemilik Kaprodi) atau `m2` (Desain Program, pemilik Biro Immersion).
    pub sasaran: String,
    pub prodi_id: Option<Uuid>,
    pub prodi: Option<String>,
    pub tenggat: String,
    pub terlambat: bool,
    pub status: String,
    pub hasil: Option<String>,
    pub dibuat_pada: String,
    /// Aksi yang boleh Anda lakukan sekarang: `mulai`, `selesaikan`, `tolak`.
    pub aksi_tersedia: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SumberTindakan {
    Survei,
    Ppepp,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SasaranTindakan {
    M1,
    M2,
}

impl SasaranTindakan {
    fn sebagai_str(&self) -> &'static str {
        match self {
            Self::M1 => "m1",
            Self::M2 => "m2",
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BodyBuatTindakan {
    pub sumber: SumberTindakan,
    /// Wajib untuk sumber `ppepp`: evaluasi yang sudah ditetapkan.
    pub evaluasi_id: Option<Uuid>,
    /// Wajib untuk sumber `ppepp`: standar yang melahirkan temuan.
    pub standar: Option<Standar>,
    /// Wajib untuk sumber `survei`: instrumen yang sudah dibuka.
    pub instrumen_id: Option<Uuid>,
    pub temuan: String,
    pub sasaran: SasaranTindakan,
    /// Wajib untuk sasaran `m1`, dilarang untuk `m2`.
    pub prodi_id: Option<Uuid>,
    /// Format `2026-12-31`; harus setelah hari ini.
    pub tenggat: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiTindakan {
    Mulai,
    Selesaikan,
    Tolak,
}

impl AksiTindakan {
    fn sebagai_str(&self) -> &'static str {
        match self {
            Self::Mulai => "mulai",
            Self::Selesaikan => "selesaikan",
            Self::Tolak => "tolak",
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BodyAksiTindakan {
    pub aksi: AksiTindakan,
    /// Wajib untuk `selesaikan` (hasil yang dicapai) dan `tolak` (alasan).
    pub catatan: Option<String>,
}

/// Apakah pengguna adalah pemilik tindakan: Kaprodi prodi yang disebut (M1) atau Biro Layanan Immersion (M2).
fn pemilik(pengguna: &Pengguna, sasaran: &str, prodi_id: Option<Uuid>) -> bool {
    match sasaran {
        "m1" => pengguna.peran.iter().any(|p| {
            p.peran == Peran::Kaprodi
                && matches!((&p.cakupan, prodi_id), (Cakupan::Prodi(a), Some(b)) if *a == b)
        }),
        _ => pengguna
            .peran
            .iter()
            .any(|p| PERAN_KELOLA.contains(&p.peran)),
    }
}

fn aksi_untuk(status: &str) -> &'static [&'static str] {
    match status {
        "terbuka" => &["mulai", "tolak"],
        "dikerjakan" => &["selesaikan", "tolak"],
        _ => &[],
    }
}

async fn muat(
    db: &sqlx::PgPool,
    pengguna: &Pengguna,
    id: Option<Uuid>,
    q: &ParameterTindakan,
) -> Result<Vec<TindakanDto>, GalatApi> {
    let semua = pengguna.peran.iter().any(|p| PERAN_BACA.contains(&p.peran));
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Kaprodi)
        .filter_map(|p| match p.cakupan {
            Cakupan::Prodi(id) => Some(id),
            _ => None,
        })
        .collect();
    if !semua && prodi.is_empty() {
        return Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki izin melihat tindakan perbaikan. Hubungi Biro IT bila seharusnya Anda memilikinya.".into(),
        ));
    }
    let baris = sqlx::query!(
        r#"SELECT t.id, t.periode_id, pe.nama AS periode, ps.nama AS "periode_sasaran?",
                  t.sumber::text AS "sumber!", t.evaluasi_id, t.standar::text AS "standar?",
                  t.instrumen_id, i.judul AS "instrumen?", t.temuan, t.sasaran::text AS "sasaran!",
                  t.prodi_id, pr.nama AS "prodi?",
                  to_char(t.tenggat, 'YYYY-MM-DD') AS "tenggat!",
                  (t.tenggat < current_date AND t.status IN ('terbuka', 'dikerjakan')) AS "terlambat!",
                  t.status::text AS "status!", t.hasil,
                  to_char(t.dibuat_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuat_pada!",
                  t.dibuat_oleh
           FROM tindakan_perbaikan t
           JOIN periode pe ON pe.id = t.periode_id
           LEFT JOIN periode ps ON ps.id = t.periode_sasaran_id
           LEFT JOIN instrumen_survei i ON i.id = t.instrumen_id
           LEFT JOIN prodi pr ON pr.id = t.prodi_id
           WHERE ($1::uuid IS NULL OR t.id = $1)
             AND ($2::uuid IS NULL OR t.periode_id = $2)
             AND ($3::text IS NULL OR t.status::text = $3)
             AND ($4::boolean OR (t.sasaran = 'm1' AND t.prodi_id = ANY($5::uuid[])))
           ORDER BY (t.status IN ('selesai', 'ditolak')), t.tenggat, t.dibuat_pada"#,
        id,
        q.periode_id,
        q.status,
        semua,
        &prodi
    )
    .fetch_all(db)
    .await?;
    let hanya_saya = q.menunggu_saya.unwrap_or(false);
    Ok(baris
        .into_iter()
        .map(|b| {
            let aksi = if b.dibuat_oleh != pengguna.id && pemilik(pengguna, &b.sasaran, b.prodi_id)
            {
                aksi_untuk(&b.status)
                    .iter()
                    .map(|a| a.to_string())
                    .collect()
            } else {
                Vec::new()
            };
            TindakanDto {
                id: b.id,
                periode_id: b.periode_id,
                periode: b.periode,
                periode_sasaran: b.periode_sasaran,
                sumber: b.sumber,
                evaluasi_id: b.evaluasi_id,
                standar: b.standar,
                instrumen_id: b.instrumen_id,
                instrumen: b.instrumen,
                temuan: b.temuan,
                sasaran: b.sasaran,
                prodi_id: b.prodi_id,
                prodi: b.prodi,
                tenggat: b.tenggat,
                terlambat: b.terlambat,
                status: b.status,
                hasil: b.hasil,
                dibuat_pada: b.dibuat_pada,
                aksi_tersedia: aksi,
            }
        })
        .filter(|t| !hanya_saya || !t.aksi_tersedia.is_empty())
        .collect())
}

/// Daftar tindakan perbaikan. Kaprodi hanya melihat tindakan M1 untuk prodinya; LPM, Biro, WR Akademik, dan Rektor melihat semua.
#[utoipa::path(get, path = "/api/outcome/tindakan", operation_id = "tindakan_daftar", params(ParameterTindakan), responses(
    (status = 200, body = Vec<TindakanDto>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterTindakan>,
) -> Result<Json<Vec<TindakanDto>>, GalatApi> {
    Ok(Json(muat(&status.db, &pengguna, None, &q).await?))
}

fn teks_wajib(nilai: &str, nama: &str) -> Result<String, GalatApi> {
    let t = nilai.trim();
    if t.is_empty() || t.chars().count() > MAKS_TEKS {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} harus diisi dan paling banyak {MAKS_TEKS} karakter."
        )));
    }
    Ok(t.to_string())
}

/// Membuat tindakan perbaikan dari evaluasi PPEPP yang sudah ditetapkan (LPM) atau instrumen survei yang sudah dibuka (Biro).
#[utoipa::path(post, path = "/api/outcome/tindakan", operation_id = "tindakan_buat", request_body = BodyBuatTindakan, responses(
    (status = 201, body = TindakanDto),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang untuk sumber ini"),
    (status = 404, body = BodyGalat, description = "Sumber atau prodi tidak ada"),
    (status = 409, body = BodyGalat, description = "Sumber belum ditetapkan atau dibuka"),
    (status = 422, body = BodyGalat, description = "Isi tidak valid"),
))]
pub async fn buat(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyBuatTindakan>,
) -> Result<(StatusCode, Json<TindakanDto>), GalatApi> {
    let (peran_sah, nama_sumber) = match b.sumber {
        SumberTindakan::Ppepp => (PERAN_PPEPP, "ppepp"),
        SumberTindakan::Survei => (PERAN_KELOLA, "survei"),
    };
    wajib_peran(&pengguna, peran_sah)?;
    let temuan = teks_wajib(&b.temuan, "Temuan")?;
    match (&b.sasaran, b.prodi_id) {
        (SasaranTindakan::M1, None) => return Err(GalatApi::DataTidakValid(
            "Pilih prodi untuk tindakan yang menyasar M1; Kaprodi prodi itu yang mengerjakannya."
                .into(),
        )),
        (SasaranTindakan::M2, Some(_)) => {
            return Err(GalatApi::DataTidakValid(
                "Tindakan yang menyasar M2 dikerjakan Biro Layanan Immersion; kosongkan prodi."
                    .into(),
            ))
        }
        _ => {}
    }
    let tenggat = NaiveDate::parse_from_str(b.tenggat.trim(), "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid("Tenggat harus berformat 2026-12-31 (tahun-bulan-tanggal).".into())
    })?;
    let lewat = sqlx::query_scalar!(r#"SELECT $1::date <= current_date AS "lewat!""#, tenggat)
        .fetch_one(&status.db)
        .await?;
    if lewat {
        return Err(GalatApi::DataTidakValid(
            "Tenggat harus setelah hari ini. Pilih tanggal yang akan datang.".into(),
        ));
    }
    if let Some(prodi) = b.prodi_id {
        let ada = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM prodi WHERE id = $1) AS "ada!""#,
            prodi
        )
        .fetch_one(&status.db)
        .await?;
        if !ada {
            return Err(GalatApi::TidakDitemukan(
                "Prodi tidak ditemukan. Pilih prodi dari daftar.".into(),
            ));
        }
    }
    let mut tx = status.db.begin().await?;
    let (periode_id, evaluasi_id, instrumen_id, standar) = match b.sumber {
        SumberTindakan::Ppepp => {
            let (Some(eid), Some(standar)) = (b.evaluasi_id, b.standar) else {
                return Err(GalatApi::DataTidakValid(
                    "Tindakan dari PPEPP harus menyebut evaluasi dan standar yang melahirkan temuan."
                        .into(),
                ));
            };
            if b.instrumen_id.is_some() {
                return Err(GalatApi::DataTidakValid(
                    "Tindakan dari PPEPP tidak boleh menyebut instrumen survei.".into(),
                ));
            }
            let ev = sqlx::query!(
                r#"SELECT periode_id, status::text AS "status!" FROM evaluasi_ppepp WHERE id = $1 FOR SHARE"#,
                eid
            )
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| {
                GalatApi::TidakDitemukan("Evaluasi PPEPP tidak ditemukan. Muat ulang halaman.".into())
            })?;
            if ev.status != "ditetapkan" {
                return Err(GalatApi::UrutanTidakSah(
                    "Evaluasi PPEPP belum ditetapkan. Tetapkan evaluasi lebih dulu, lalu buat tindakan perbaikan."
                        .into(),
                ));
            }
            (ev.periode_id, Some(eid), None, Some(standar))
        }
        SumberTindakan::Survei => {
            let Some(iid) = b.instrumen_id else {
                return Err(GalatApi::DataTidakValid(
                    "Tindakan dari survei harus menyebut instrumen yang melahirkan temuan.".into(),
                ));
            };
            if b.evaluasi_id.is_some() || b.standar.is_some() {
                return Err(GalatApi::DataTidakValid(
                    "Tindakan dari survei tidak boleh menyebut evaluasi atau standar PPEPP.".into(),
                ));
            }
            let ins = sqlx::query!(
                r#"SELECT periode_id, dibuka_pada IS NOT NULL AS "dibuka!" FROM instrumen_survei WHERE id = $1"#,
                iid
            )
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| {
                GalatApi::TidakDitemukan("Instrumen survei tidak ditemukan. Muat ulang halaman.".into())
            })?;
            if !ins.dibuka {
                return Err(GalatApi::UrutanTidakSah(
                    "Instrumen survei belum dibuka, jadi belum ada hasil yang dapat ditindaklanjuti."
                        .into(),
                ));
            }
            (ins.periode_id, None, Some(iid), None)
        }
    };
    let id: Uuid = sqlx::query_scalar!(
        r#"INSERT INTO tindakan_perbaikan
               (periode_id, periode_sasaran_id, sumber, evaluasi_id, standar, instrumen_id, temuan, sasaran,
                prodi_id, tenggat, dibuat_oleh)
           VALUES ($1,
                   (SELECT id FROM periode WHERE tanggal_buka > (SELECT tanggal_buka FROM periode WHERE id = $1)
                    ORDER BY tanggal_buka LIMIT 1),
                   $2::text::sumber_tindakan, $3, $4::text::standar_ppepp, $5, $6, $7::text::sasaran_tindakan,
                   $8, $9, $10)
           RETURNING id"#,
        periode_id,
        nama_sumber,
        evaluasi_id,
        standar.map(Standar::sebagai_str),
        instrumen_id,
        temuan,
        b.sasaran.sebagai_str(),
        b.prodi_id,
        tenggat,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    let peran = peran_pemakai(&pengguna, peran_sah);
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "tindakan_perbaikan",
            id,
            dari: None,
            ke: "terbuka",
            aksi: "buat",
            pelaku: Some(pengguna.id),
            peran,
            alasan: None,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "buat_tindakan_perbaikan",
            entitas: "tindakan_perbaikan",
            entitas_id: Some(id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(json!({
                "sumber": nama_sumber, "sasaran": b.sasaran.sebagai_str(), "tenggat": b.tenggat.trim()
            })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    let mut daftar = muat(
        &status.db,
        &pengguna,
        Some(id),
        &ParameterTindakan {
            periode_id: None,
            status: None,
            menunggu_saya: None,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(daftar.remove(0))))
}

/// Mengerjakan tindakan: `mulai`, `selesaikan` (dengan hasil), atau `tolak` (dengan alasan). Hanya pemilik sasaran
/// (Kaprodi untuk M1, Biro Layanan Immersion untuk M2), dan bukan pembuat tindakan itu.
#[utoipa::path(post, path = "/api/outcome/tindakan/{id}/aksi", operation_id = "tindakan_aksi",
    params(("id" = Uuid, Path, description = "ID tindakan")), request_body = BodyAksiTindakan, responses(
    (status = 200, body = TindakanDto),
    (status = 403, body = BodyGalat, description = "Bukan pemilik tindakan, atau pembuat tindakan"),
    (status = 404, body = BodyGalat, description = "Tindakan tidak ada"),
    (status = 409, body = BodyGalat, description = "Aksi tidak sesuai status"),
    (status = 422, body = BodyGalat, description = "Catatan wajib diisi"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiTindakan>,
) -> Result<Json<TindakanDto>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let t = sqlx::query!(
        r#"SELECT status::text AS "status!", sasaran::text AS "sasaran!", prodi_id, dibuat_oleh
           FROM tindakan_perbaikan WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Tindakan tidak ditemukan. Muat ulang daftar tindakan.".into())
    })?;
    if !pemilik(&pengguna, &t.sasaran, t.prodi_id) {
        return Err(GalatApi::Dilarang(if t.sasaran == "m1" {
            "Tindakan ini menyasar M1 dan hanya dapat dikerjakan Kaprodi prodi yang disebut.".into()
        } else {
            "Tindakan ini menyasar M2 dan hanya dapat dikerjakan Biro Layanan Immersion.".into()
        }));
    }
    if t.dibuat_oleh == pengguna.id {
        return Err(GalatApi::Dilarang(
            "Anda yang membuat tindakan ini, jadi tidak dapat mengerjakan atau menolaknya sendiri. Minta pemilik sasaran melakukannya."
                .into(),
        ));
    }
    let aksi = b.aksi.sebagai_str();
    if !aksi_untuk(&t.status).contains(&aksi) {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Aksi {aksi} tidak dapat dilakukan pada tindakan berstatus {}. Muat ulang daftar tindakan.",
            t.status
        )));
    }
    let (ke, hasil) = match b.aksi {
        AksiTindakan::Mulai => ("dikerjakan", None),
        AksiTindakan::Selesaikan => (
            "selesai",
            Some(teks_wajib(
                b.catatan.as_deref().unwrap_or(""),
                "Hasil tindakan",
            )?),
        ),
        AksiTindakan::Tolak => (
            "ditolak",
            Some(teks_wajib(
                b.catatan.as_deref().unwrap_or(""),
                "Alasan penolakan",
            )?),
        ),
    };
    sqlx::query!(
        "UPDATE tindakan_perbaikan
            SET status = $2::text::status_tindakan, hasil = coalesce($3, hasil), status_sejak = now()
          WHERE id = $1",
        id,
        ke,
        hasil
    )
    .execute(&mut *tx)
    .await?;
    let peran = if t.sasaran == "m1" {
        Some(Peran::Kaprodi)
    } else {
        peran_pemakai(&pengguna, PERAN_KELOLA)
    };
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "tindakan_perbaikan",
            id,
            dari: Some(&t.status),
            ke,
            aksi,
            pelaku: Some(pengguna.id),
            peran,
            alasan: hasil.as_deref(),
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: &format!("{aksi}_tindakan_perbaikan"),
            entitas: "tindakan_perbaikan",
            entitas_id: Some(id),
            peran,
            nilai_lama: Some(json!({ "status": t.status })),
            nilai_baru: Some(json!({ "status": ke })),
            alasan: hasil.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let mut daftar = muat(
        &status.db,
        &pengguna,
        Some(id),
        &ParameterTindakan {
            periode_id: None,
            status: None,
            menunggu_saya: None,
        },
    )
    .await?;
    Ok(Json(daftar.remove(0)))
}
