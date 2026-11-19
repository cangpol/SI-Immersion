//! Evaluasi PPEPP (M9). LPM memegang A: hanya LPM yang mengisi dan menetapkan. Satu evaluasi per periode dengan lima
//! standar (Penetapan, Pelaksanaan, Evaluasi, Pengendalian, Peningkatan). Setelah ditetapkan, evaluasi terkunci dan
//! baru dapat menjadi sumber tindakan perbaikan. Frontend hanya mengirim isi butir dan aksi `tetapkan`.

use std::collections::BTreeSet;

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::monitoring::kasus::{catat_riwayat, CatatRiwayat},
};

use super::survei::PERAN_BACA;

/// Hanya LPM yang mengisi dan menetapkan evaluasi PPEPP (RACI baris 8).
pub const PERAN_PPEPP: &[Peran] = &[Peran::Lpm];

const MAKS_CATATAN: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Standar {
    Penetapan,
    Pelaksanaan,
    Evaluasi,
    Pengendalian,
    Peningkatan,
}

impl Standar {
    pub const SEMUA: [Standar; 5] = [
        Self::Penetapan,
        Self::Pelaksanaan,
        Self::Evaluasi,
        Self::Pengendalian,
        Self::Peningkatan,
    ];

    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Penetapan => "penetapan",
            Self::Pelaksanaan => "pelaksanaan",
            Self::Evaluasi => "evaluasi",
            Self::Pengendalian => "pengendalian",
            Self::Peningkatan => "peningkatan",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Penetapan => "Penetapan",
            Self::Pelaksanaan => "Pelaksanaan",
            Self::Evaluasi => "Evaluasi",
            Self::Pengendalian => "Pengendalian",
            Self::Peningkatan => "Peningkatan",
        }
    }

    pub fn dari_str(s: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|x| x.sebagai_str() == s)
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ButirDto {
    pub standar: Standar,
    pub label: &'static str,
    /// 1 kurang, 2 cukup, 3 baik, 4 sangat baik. Kosong bila belum diisi.
    pub penilaian: Option<i16>,
    pub catatan: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EvaluasiDto {
    /// Kosong bila evaluasi periode ini belum pernah disimpan.
    pub id: Option<Uuid>,
    pub periode_id: Uuid,
    pub periode: String,
    /// `belum_ada`, `draf`, atau `ditetapkan`.
    pub status: String,
    pub ditetapkan_pada: Option<String>,
    /// Selalu lima butir, urut sesuai standar.
    pub butir: Vec<ButirDto>,
    /// `simpan` dan `tetapkan`, hanya untuk LPM selama belum ditetapkan.
    pub aksi_tersedia: Vec<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPpepp {
    pub periode_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct IsiButir {
    pub standar: Standar,
    /// 1 sampai 4.
    pub penilaian: i16,
    pub catatan: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BodySimpanPpepp {
    pub butir: Vec<IsiButir>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPpepp {
    Tetapkan,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BodyAksiPpepp {
    pub aksi: AksiPpepp,
}

pub(crate) async fn muat_evaluasi(
    db: &sqlx::PgPool,
    pengguna: &Pengguna,
    periode_id: Uuid,
) -> Result<EvaluasiDto, GalatApi> {
    let periode = sqlx::query_scalar!("SELECT nama FROM periode WHERE id = $1", periode_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
        })?;
    let ev = sqlx::query!(
        r#"SELECT id, status::text AS "status!",
                  to_char(ditetapkan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "ditetapkan_pada?"
           FROM evaluasi_ppepp WHERE periode_id = $1"#,
        periode_id
    )
    .fetch_optional(db)
    .await?;
    let isi = match &ev {
        Some(e) => {
            sqlx::query!(
                r#"SELECT standar::text AS "standar!", penilaian, catatan
                   FROM butir_ppepp WHERE evaluasi_id = $1"#,
                e.id
            )
            .fetch_all(db)
            .await?
        }
        None => Vec::new(),
    };
    let butir: Vec<ButirDto> = Standar::SEMUA
        .into_iter()
        .map(|s| {
            let b = isi.iter().find(|b| b.standar == s.sebagai_str());
            ButirDto {
                standar: s,
                label: s.label(),
                penilaian: b.map(|b| b.penilaian),
                catatan: b.map(|b| b.catatan.clone()),
            }
        })
        .collect();
    let status = ev
        .as_ref()
        .map_or("belum_ada".to_string(), |e| e.status.clone());
    let lpm = pengguna
        .peran
        .iter()
        .any(|p| PERAN_PPEPP.contains(&p.peran));
    let mut aksi = Vec::new();
    if lpm && status != "ditetapkan" {
        aksi.push("simpan".to_string());
        if status == "draf" && butir.iter().all(|b| b.penilaian.is_some()) {
            aksi.push("tetapkan".to_string());
        }
    }
    Ok(EvaluasiDto {
        id: ev.as_ref().map(|e| e.id),
        periode_id,
        periode,
        status,
        ditetapkan_pada: ev.and_then(|e| e.ditetapkan_pada),
        butir,
        aksi_tersedia: aksi,
    })
}

/// Evaluasi PPEPP satu periode, selalu dengan lima standar.
#[utoipa::path(get, path = "/api/outcome/ppepp", operation_id = "ppepp_baca", params(ParameterPpepp), responses(
    (status = 200, body = EvaluasiDto),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn baca(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPpepp>,
) -> Result<Json<EvaluasiDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    Ok(Json(
        muat_evaluasi(&status.db, &pengguna, q.periode_id).await?,
    ))
}

/// Menyimpan isi evaluasi (draf). Boleh sebagian; penetapan butuh kelima standar terisi.
#[utoipa::path(put, path = "/api/outcome/ppepp/{periode_id}", operation_id = "ppepp_simpan",
    params(("periode_id" = Uuid, Path, description = "ID periode")), request_body = BodySimpanPpepp, responses(
    (status = 200, body = EvaluasiDto),
    (status = 403, body = BodyGalat, description = "Hanya LPM"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
    (status = 409, body = BodyGalat, description = "Evaluasi sudah ditetapkan"),
    (status = 422, body = BodyGalat, description = "Isi tidak valid"),
))]
pub async fn simpan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(periode_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodySimpanPpepp>,
) -> Result<Json<EvaluasiDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_PPEPP)?;
    if b.butir.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Isi paling sedikit satu standar sebelum menyimpan.".into(),
        ));
    }
    let mut dipakai = BTreeSet::new();
    for x in &b.butir {
        if !dipakai.insert(x.standar) {
            return Err(GalatApi::DataTidakValid(format!(
                "Standar {} tertulis dua kali. Kirim satu isian per standar.",
                x.standar.label()
            )));
        }
        if !(1..=4).contains(&x.penilaian) {
            return Err(GalatApi::DataTidakValid(format!(
                "Penilaian standar {} harus antara 1 (kurang) dan 4 (sangat baik).",
                x.standar.label()
            )));
        }
        let panjang = x.catatan.trim().chars().count();
        if panjang == 0 || panjang > MAKS_CATATAN {
            return Err(GalatApi::DataTidakValid(format!(
                "Catatan standar {} harus diisi dan paling banyak {MAKS_CATATAN} karakter.",
                x.standar.label()
            )));
        }
    }
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM periode WHERE id = $1) AS "ada!""#,
        periode_id
    )
    .fetch_one(&status.db)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan(
            "Periode tidak ditemukan. Pilih periode dari daftar.".into(),
        ));
    }
    let peran = peran_pemakai(&pengguna, PERAN_PPEPP);
    let mut tx = status.db.begin().await?;
    sqlx::query!(
        "INSERT INTO evaluasi_ppepp (periode_id, dibuat_oleh) VALUES ($1, $2)
         ON CONFLICT (periode_id) DO NOTHING",
        periode_id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    let ev = sqlx::query!(
        r#"SELECT id, status::text AS "status!"
           FROM evaluasi_ppepp WHERE periode_id = $1 FOR UPDATE"#,
        periode_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if ev.status == "ditetapkan" {
        return Err(GalatApi::UrutanTidakSah(
            "Evaluasi periode ini sudah ditetapkan dan terkunci. Muat ulang halaman.".into(),
        ));
    }
    // Riwayat awal dicatat sekali, pada simpan pertama.
    let sudah = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM riwayat_status WHERE entitas = 'evaluasi_ppepp' AND entitas_id = $1) AS "ada!""#,
        ev.id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !sudah {
        catat_riwayat(
            &mut tx,
            CatatRiwayat {
                entitas: "evaluasi_ppepp",
                id: ev.id,
                dari: None,
                ke: "draf",
                aksi: "simpan",
                pelaku: Some(pengguna.id),
                peran,
                alasan: None,
            },
        )
        .await?;
    }
    for x in &b.butir {
        sqlx::query!(
            "INSERT INTO butir_ppepp (evaluasi_id, standar, penilaian, catatan)
             VALUES ($1, $2::text::standar_ppepp, $3, btrim($4))
             ON CONFLICT (evaluasi_id, standar) DO UPDATE SET penilaian = $3, catatan = btrim($4)",
            ev.id,
            x.standar.sebagai_str(),
            x.penilaian,
            x.catatan
        )
        .execute(&mut *tx)
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "simpan_evaluasi_ppepp",
            entitas: "evaluasi_ppepp",
            entitas_id: Some(ev.id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(json!({
                "butir": b.butir.iter().map(|x| json!({
                    "standar": x.standar.sebagai_str(), "penilaian": x.penilaian
                })).collect::<Vec<_>>()
            })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        muat_evaluasi(&status.db, &pengguna, periode_id).await?,
    ))
}

/// Menetapkan evaluasi: sejak itu terkunci dan dapat menjadi sumber tindakan perbaikan.
#[utoipa::path(post, path = "/api/outcome/ppepp/{periode_id}/aksi", operation_id = "ppepp_aksi",
    params(("periode_id" = Uuid, Path, description = "ID periode")), request_body = BodyAksiPpepp, responses(
    (status = 200, body = EvaluasiDto),
    (status = 403, body = BodyGalat, description = "Hanya LPM"),
    (status = 404, body = BodyGalat, description = "Evaluasi belum disimpan"),
    (status = 409, body = BodyGalat, description = "Sudah ditetapkan"),
    (status = 422, body = BodyGalat, description = "Standar belum lengkap"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(periode_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiPpepp>,
) -> Result<Json<EvaluasiDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_PPEPP)?;
    let AksiPpepp::Tetapkan = b.aksi;
    let peran = peran_pemakai(&pengguna, PERAN_PPEPP);
    let mut tx = status.db.begin().await?;
    let ev = sqlx::query!(
        r#"SELECT id, status::text AS "status!"
           FROM evaluasi_ppepp WHERE periode_id = $1 FOR UPDATE"#,
        periode_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Evaluasi periode ini belum disimpan. Isi dan simpan kelima standar lebih dulu.".into(),
        )
    })?;
    if ev.status == "ditetapkan" {
        return Err(GalatApi::UrutanTidakSah(
            "Evaluasi ini sudah ditetapkan. Muat ulang halaman.".into(),
        ));
    }
    let terisi: BTreeSet<String> = sqlx::query_scalar!(
        r#"SELECT standar::text AS "standar!" FROM butir_ppepp WHERE evaluasi_id = $1"#,
        ev.id
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let kurang: Vec<String> = Standar::SEMUA
        .into_iter()
        .filter(|s| !terisi.contains(s.sebagai_str()))
        .map(|s| format!("Isi penilaian dan catatan standar {}.", s.label()))
        .collect();
    if !kurang.is_empty() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(kurang));
    }
    sqlx::query!(
        "UPDATE evaluasi_ppepp SET status = 'ditetapkan', ditetapkan_oleh = $2, ditetapkan_pada = now() WHERE id = $1",
        ev.id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "evaluasi_ppepp",
            id: ev.id,
            dari: Some("draf"),
            ke: "ditetapkan",
            aksi: "tetapkan",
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
            aksi: "tetapkan_evaluasi_ppepp",
            entitas: "evaluasi_ppepp",
            entitas_id: Some(ev.id),
            peran,
            nilai_lama: Some(json!({ "status": "draf" })),
            nilai_baru: Some(json!({ "status": "ditetapkan" })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        muat_evaluasi(&status.db, &pengguna, periode_id).await?,
    ))
}
