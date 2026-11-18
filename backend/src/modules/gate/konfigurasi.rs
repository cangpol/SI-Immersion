//! Penetap gate yang dapat dikonfigurasi. Delegasi belum diputuskan (spesifikasi, "Pertanyaan terbuka"): Rektor
//! menetapkan semua gate, atau mendelegasikan Eligibility dan Placement kepada WR Akademik. Hanya Rektor yang
//! mengubahnya, dan setiap perubahan tercatat di jejak audit. Paket yang sudah diajukan memakai penetap yang
//! dibekukan saat itu, jadi perubahan di sini hanya berlaku untuk paket yang diajukan sesudahnya.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use super::{paket::PERAN_LIHAT, JenisGate};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PenetapGate {
    Rektor,
    WrAkademik,
}

impl PenetapGate {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Rektor => "rektor",
            Self::WrAkademik => "wr_akademik",
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct KonfigurasiGate {
    pub jenis: JenisGate,
    pub peran_penetap: String,
    pub diubah_pada: String,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarKonfigurasiGate {
    pub konfigurasi: Vec<KonfigurasiGate>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyKonfigurasiGate {
    pub peran_penetap: PenetapGate,
}

async fn muat(db: &sqlx::PgPool) -> Result<Vec<KonfigurasiGate>, GalatApi> {
    Ok(sqlx::query!(
        r#"SELECT jenis_gate::text AS "jenis!", peran_penetap::text AS "peran_penetap!",
                  to_char(diubah_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diubah_pada!"
           FROM konfigurasi_gate ORDER BY jenis_gate"#
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .filter_map(|r| {
        Some(KonfigurasiGate {
            jenis: JenisGate::dari_str(&r.jenis)?,
            peran_penetap: r.peran_penetap,
            diubah_pada: r.diubah_pada,
        })
    })
    .collect())
}

/// Siapa penetap tiap gate saat ini. Peran yang terlibat di gate (Biro, Dekan, WR Akademik, Rektor).
#[utoipa::path(get, path = "/api/gate/konfigurasi", operation_id = "gate_konfigurasi",
    responses(
    (status = 200, body = DaftarKonfigurasiGate),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<DaftarKonfigurasiGate>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    Ok(Json(DaftarKonfigurasiGate {
        konfigurasi: muat(&status.db).await?,
    }))
}

/// Mengubah penetap sebuah gate. Hanya Rektor. Berlaku untuk paket yang diajukan sesudahnya.
#[utoipa::path(put, path = "/api/gate/konfigurasi/{jenis}", operation_id = "gate_ubah_konfigurasi",
    params(("jenis" = JenisGate, Path, description = "Jenis gate")), request_body = BodyKonfigurasiGate, responses(
    (status = 200, body = DaftarKonfigurasiGate),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Rektor"),
    (status = 422, body = crate::error::BodyGalat, description = "Penetap tidak dikenal"),
))]
pub async fn ubah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(jenis): Path<JenisGate>,
    JsonAman(b): JsonAman<BodyKonfigurasiGate>,
) -> Result<Json<DaftarKonfigurasiGate>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Rektor]).map_err(|_| {
        GalatApi::Dilarang(
            "Hanya Rektor yang dapat mengubah penetap gate. Wewenang menetapkan tidak dapat diberikan oleh pihak lain.".into(),
        )
    })?;
    let mut tx = status.db.begin().await?;
    let lama: String = sqlx::query_scalar!(
        r#"SELECT peran_penetap::text AS "p!" FROM konfigurasi_gate WHERE jenis_gate::text = $1 FOR UPDATE"#,
        jenis.sebagai_str()
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE konfigurasi_gate SET peran_penetap = $2::text::peran, diubah_oleh = $3, diubah_pada = now()
         WHERE jenis_gate::text = $1",
        jenis.sebagai_str(),
        b.peran_penetap.sebagai_str(),
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_konfigurasi_gate",
            entitas: "konfigurasi_gate",
            entitas_id: None,
            peran: Some(Peran::Rektor),
            nilai_lama: Some(json!({ "jenis": jenis.sebagai_str(), "peran_penetap": lama })),
            nilai_baru: Some(json!({ "jenis": jenis.sebagai_str(), "peran_penetap": b.peran_penetap.sebagai_str() })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(DaftarKonfigurasiGate {
        konfigurasi: muat(&status.db).await?,
    }))
}
