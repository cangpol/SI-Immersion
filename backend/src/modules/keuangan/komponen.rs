//! Komponen biaya per program (M11). Hanya Biro Keuangan yang menetapkan; peran pengelola lain hanya membaca.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

pub(super) const PERAN_BACA: &[Peran] = &[
    Peran::BiroKeuangan,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Baa,
];

/// Batas jumlah: numeric(14,2) dengan rupiah penuh.
const MAKS_JUMLAH: i64 = 99_999_999_999_999;

#[derive(Debug, Serialize, ToSchema)]
pub struct KomponenBiayaDto {
    pub id: Uuid,
    pub nama: String,
    /// Rupiah penuh.
    pub jumlah: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyKomponen {
    /// 1 sampai 100 karakter, unik per program.
    pub nama: String,
    /// Rupiah penuh, lebih dari 0.
    pub jumlah: i64,
}

async fn wajib_program(db: &sqlx::PgPool, id: Uuid) -> Result<(), GalatApi> {
    let ada: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM program WHERE id = $1) AS "ada!""#,
        id
    )
    .fetch_one(db)
    .await?;
    if ada {
        Ok(())
    } else {
        Err(GalatApi::TidakDitemukan(
            "Program tidak ditemukan. Pilih program dari daftar program periode.".into(),
        ))
    }
}

/// Biro Keuangan menambah satu komponen biaya pada program. Komponen yang sudah ditagihkan tidak dapat diubah.
#[utoipa::path(post, path = "/api/keuangan/program/{id}/komponen", operation_id = "keuangan_tambah_komponen",
    params(("id" = Uuid, Path, description = "ID program")), request_body = BodyKomponen, responses(
    (status = 201, body = KomponenBiayaDto),
    (status = 403, body = BodyGalat, description = "Hanya Biro Keuangan"),
    (status = 404, body = BodyGalat, description = "Program tidak ada"),
    (status = 409, body = BodyGalat, description = "Nama komponen sudah ada pada program"),
    (status = 422, body = BodyGalat, description = "Nama atau jumlah tidak sah"),
))]
pub async fn tambah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(program_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyKomponen>,
) -> Result<(StatusCode, Json<KomponenBiayaDto>), GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroKeuangan])?;
    let nama = b.nama.trim().to_string();
    if nama.is_empty() || nama.chars().count() > 100 {
        return Err(GalatApi::DataTidakValid(
            "Nama komponen wajib diisi, maksimal 100 karakter. Contoh: \"Biaya asuransi\".".into(),
        ));
    }
    if b.jumlah <= 0 || b.jumlah > MAKS_JUMLAH {
        return Err(GalatApi::DataTidakValid(
            "Jumlah biaya harus berupa rupiah penuh lebih dari 0. Tulis angkanya tanpa titik atau koma.".into(),
        ));
    }
    wajib_program(&status.db, program_id).await?;
    let mut tx = status.db.begin().await?;
    let id: Option<Uuid> = sqlx::query_scalar!(
        "INSERT INTO komponen_biaya (program_id, nama, jumlah, dibuat_oleh)
         VALUES ($1, $2, $3::bigint::numeric, $4)
         ON CONFLICT (program_id, nama) DO NOTHING RETURNING id",
        program_id,
        nama,
        b.jumlah,
        pengguna.id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        return Err(GalatApi::Konflik(format!(
            "Komponen \"{nama}\" sudah ada pada program ini. Gunakan nama lain."
        )));
    };
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "tambah_komponen_biaya",
            entitas: "komponen_biaya",
            entitas_id: Some(id),
            peran: Some(Peran::BiroKeuangan),
            nilai_lama: None,
            nilai_baru: Some(json!({ "program_id": program_id, "nama": nama, "jumlah": b.jumlah })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(KomponenBiayaDto {
            id,
            nama,
            jumlah: b.jumlah,
        }),
    ))
}

/// Komponen biaya sebuah program.
#[utoipa::path(get, path = "/api/keuangan/program/{id}/komponen", operation_id = "keuangan_daftar_komponen",
    params(("id" = Uuid, Path, description = "ID program")), responses(
    (status = 200, body = Vec<KomponenBiayaDto>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = BodyGalat, description = "Program tidak ada"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(program_id): Path<Uuid>,
) -> Result<Json<Vec<KomponenBiayaDto>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    wajib_program(&status.db, program_id).await?;
    let baris = sqlx::query!(
        r#"SELECT id, nama, jumlah::bigint AS "jumlah!" FROM komponen_biaya
           WHERE program_id = $1 ORDER BY dibuat_pada, nama"#,
        program_id
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| KomponenBiayaDto {
                id: r.id,
                nama: r.nama,
                jumlah: r.jumlah,
            })
            .collect(),
    ))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProgramKeuangan {
    pub id: Uuid,
    pub periode: String,
    pub skema: String,
    pub status: String,
    pub komponen: i64,
    pub tagihan_belum_lunas: i64,
    pub tagihan_lunas: i64,
}

/// Program beserta ringkasan biaya dan tagihannya. Jalur baca khusus keuangan, supaya Biro Keuangan dan BAA tidak perlu
/// akses ke Aturan Skema hanya untuk memilih program.
#[utoipa::path(get, path = "/api/keuangan/program", operation_id = "keuangan_daftar_program",
    responses(
    (status = 200, body = Vec<ProgramKeuangan>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
))]
pub async fn daftar_program(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<ProgramKeuangan>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    let baris = sqlx::query!(
        r#"SELECT p.id, pe.nama AS periode, s.nama AS skema, p.status::text AS "status!",
                  (SELECT count(*) FROM komponen_biaya k WHERE k.program_id = p.id) AS "komponen!",
                  (SELECT count(*) FROM tagihan t JOIN komponen_biaya k ON k.id = t.komponen_id
                    WHERE k.program_id = p.id AND t.status = 'belum_lunas') AS "belum!",
                  (SELECT count(*) FROM tagihan t JOIN komponen_biaya k ON k.id = t.komponen_id
                    WHERE k.program_id = p.id AND t.status = 'lunas') AS "lunas!"
           FROM program p JOIN periode pe ON pe.id = p.periode_id JOIN skema s ON s.id = p.skema_id
           ORDER BY pe.tanggal_buka DESC, s.nama"#
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| ProgramKeuangan {
                id: r.id,
                periode: r.periode,
                skema: r.skema,
                status: r.status,
                komponen: r.komponen,
                tagihan_belum_lunas: r.belum,
                tagihan_lunas: r.lunas,
            })
            .collect(),
    ))
}
