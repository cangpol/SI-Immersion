//! PKS/MoU: dibuat dan dikelola Biro Kerja Sama. Tanggal selalu dibandingkan dengan "hari ini" menurut waktu
//! server di WIB, tidak pernah tanggal dari klien. Kedaluwarsa dijalankan sistem (lihat `jobs`).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{
    types::{chrono::NaiveDate, Uuid},
    PgPool,
};
use utoipa::ToSchema;

use super::{
    transisi::{self, cari, label_status, Perpindahan, PKS},
    wajib_lihat_mitra, PERAN_BKS,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

/// Peringatan dini: PKS berlaku yang berakhir dalam sekian hari.
pub const HARI_PERINGATAN: i32 = 90;

#[derive(Serialize, ToSchema)]
pub struct PksDto {
    pub id: Uuid,
    pub mitra_id: Uuid,
    pub nomor: String,
    pub ruang_lingkup: Option<String>,
    /// YYYY-MM-DD
    pub tanggal_mulai: String,
    pub tanggal_berakhir: String,
    pub status: String,
    pub status_label: String,
    pub versi: i32,
    /// PKS sebelumnya yang diperpanjang oleh PKS ini.
    pub menggantikan_id: Option<Uuid>,
    /// Sisa hari sampai berakhir (hanya PKS berlaku; 0 = berakhir hari ini).
    pub sisa_hari: Option<i32>,
    /// Aksi yang boleh Anda lakukan sekarang.
    pub aksi_tersedia: Vec<String>,
}

pub(crate) async fn daftar_untuk_mitra(
    db: &PgPool,
    mitra_id: Uuid,
) -> Result<Vec<PksDto>, GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT id, mitra_id, nomor, ruang_lingkup,
                  to_char(tanggal_mulai, 'YYYY-MM-DD') AS "mulai!",
                  to_char(tanggal_berakhir, 'YYYY-MM-DD') AS "berakhir!",
                  status::text AS "status!", versi, menggantikan_id,
                  (tanggal_berakhir - (now() AT TIME ZONE 'Asia/Jakarta')::date) AS "sisa!"
           FROM pks WHERE mitra_id = $1 ORDER BY tanggal_mulai DESC, versi DESC"#,
        mitra_id
    )
    .fetch_all(db)
    .await?;
    Ok(baris
        .into_iter()
        .map(|r| {
            let berlaku = r.status == "berlaku";
            PksDto {
                id: r.id,
                mitra_id: r.mitra_id,
                nomor: r.nomor,
                ruang_lingkup: r.ruang_lingkup,
                tanggal_mulai: r.mulai,
                tanggal_berakhir: r.berakhir,
                status_label: label_status(&r.status),
                aksi_tersedia: Vec::new(),
                status: r.status,
                versi: r.versi,
                menggantikan_id: r.menggantikan_id,
                sisa_hari: berlaku.then_some(r.sisa),
            }
        })
        .collect())
}

/// Mengisi `aksi_tersedia` untuk BKS (petunjuk tampilan).
pub(crate) fn lengkapi_aksi(daftar: &mut [PksDto], pengguna: &Pengguna) {
    let bks = pengguna
        .peran
        .iter()
        .any(|p| p.peran == Peran::BiroKerjaSama);
    for p in daftar {
        if bks {
            p.aksi_tersedia = transisi::aksi_untuk(PKS, &p.status, Peran::BiroKerjaSama)
                .into_iter()
                .map(String::from)
                .collect();
            if matches!(p.status.as_str(), "berlaku" | "kedaluwarsa") {
                p.aksi_tersedia.push("perpanjang".into());
            }
        }
    }
}

fn tanggal(teks: &str, nama: &str) -> Result<NaiveDate, GalatApi> {
    NaiveDate::parse_from_str(teks, "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid(format!(
            "Tanggal {nama} \"{teks}\" tidak dikenal. Tulis dengan format tahun-bulan-tanggal, mis. 2026-11-17."
        ))
    })
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPks {
    pub nomor: String,
    pub ruang_lingkup: Option<String>,
    /// YYYY-MM-DD
    pub tanggal_mulai: String,
    pub tanggal_berakhir: String,
}

fn periksa(b: &BodyPks) -> Result<(NaiveDate, NaiveDate), GalatApi> {
    let nomor = b.nomor.trim();
    if nomor.is_empty() || nomor.chars().count() > 100 {
        return Err(GalatApi::DataTidakValid(
            "Nomor PKS wajib diisi (maksimal 100 karakter), sesuai nomor pada dokumen.".into(),
        ));
    }
    if b.ruang_lingkup
        .as_ref()
        .is_some_and(|r| r.chars().count() > 2000)
    {
        return Err(GalatApi::DataTidakValid(
            "Ruang lingkup terlalu panjang (maksimal 2000 karakter).".into(),
        ));
    }
    let mulai = tanggal(&b.tanggal_mulai, "mulai")?;
    let berakhir = tanggal(&b.tanggal_berakhir, "berakhir")?;
    if berakhir <= mulai {
        return Err(GalatApi::DataTidakValid(
            "Tanggal berakhir harus setelah tanggal mulai. Periksa kedua tanggalnya.".into(),
        ));
    }
    Ok((mulai, berakhir))
}

async fn muat(db: &PgPool, pengguna: &Pengguna, id: Uuid) -> Result<PksDto, GalatApi> {
    let mitra_id = sqlx::query_scalar!("SELECT mitra_id FROM pks WHERE id = $1", id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| GalatApi::TidakDitemukan("PKS tidak ditemukan.".into()))?;
    let mut semua = daftar_untuk_mitra(db, mitra_id).await?;
    lengkapi_aksi(&mut semua, pengguna);
    semua
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| GalatApi::TidakDitemukan("PKS tidak ditemukan.".into()))
}

async fn tambah(
    status: &Status,
    pengguna: &Pengguna,
    konteks: &KonteksPermintaan,
    mitra_id: Uuid,
    b: &BodyPks,
    menggantikan: Option<Uuid>,
    versi: i32,
) -> Result<PksDto, GalatApi> {
    let (mulai, berakhir) = periksa(b)?;
    let mut tx = status.db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO pks (mitra_id, nomor, ruang_lingkup, tanggal_mulai, tanggal_berakhir, versi, menggantikan_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        mitra_id,
        b.nomor.trim(),
        b.ruang_lingkup.as_deref().map(str::trim).filter(|r| !r.is_empty()),
        mulai,
        berakhir,
        versi,
        menggantikan
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        konteks,
        Entri {
            aksi: if menggantikan.is_some() { "perpanjang_pks" } else { "buat_pks" },
            entitas: "pks",
            entitas_id: Some(id),
            peran: peran_pemakai(pengguna, &PERAN_BKS),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "mitra_id": mitra_id, "nomor": b.nomor.trim(), "tanggal_mulai": b.tanggal_mulai,
                "tanggal_berakhir": b.tanggal_berakhir, "versi": versi, "menggantikan_id": menggantikan
            })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    muat(&status.db, pengguna, id).await
}

/// BKS membuat PKS (Draf) untuk satu mitra.
#[utoipa::path(post, path = "/api/mitra/{id}/pks", operation_id = "buat_pks", params(("id" = Uuid, Path)), request_body = BodyPks, responses(
    (status = 201, body = PksDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Nomor PKS sudah dipakai"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn buat(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(mitra_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyPks>,
) -> Result<(StatusCode, Json<PksDto>), GalatApi> {
    wajib_peran(&pengguna, &PERAN_BKS)?;
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM mitra WHERE id = $1) AS "ada!""#,
        mitra_id
    )
    .fetch_one(&status.db)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan("Mitra tidak ditemukan.".into()));
    }
    Ok((
        StatusCode::CREATED,
        Json(tambah(&status, &pengguna, &konteks, mitra_id, &b, None, 1).await?),
    ))
}

/// Perpanjangan = PKS baru (Draf) versi berikutnya yang menggantikan PKS ini, lewat alur yang sama.
#[utoipa::path(post, path = "/api/pks/{id}/perpanjang", operation_id = "perpanjang_pks", params(("id" = Uuid, Path)), request_body = BodyPks, responses(
    (status = 201, body = PksDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "PKS belum berlaku atau sudah diperpanjang"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn perpanjang(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyPks>,
) -> Result<(StatusCode, Json<PksDto>), GalatApi> {
    wajib_peran(&pengguna, &PERAN_BKS)?;
    let asal = sqlx::query!(
        r#"SELECT mitra_id, versi, status::text AS "status!",
                  EXISTS (SELECT 1 FROM pks x WHERE x.menggantikan_id = pks.id) AS "sudah!"
           FROM pks WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("PKS tidak ditemukan.".into()))?;
    if !matches!(asal.status.as_str(), "berlaku" | "kedaluwarsa") {
        return Err(GalatApi::UrutanTidakSah(format!(
            "PKS berstatus \"{}\" belum dapat diperpanjang. Hanya PKS yang berlaku atau sudah kedaluwarsa yang diperpanjang.",
            label_status(&asal.status)
        )));
    }
    if asal.sudah {
        return Err(GalatApi::Konflik(
            "PKS ini sudah diperpanjang. Buka PKS pengganti yang sudah ada.".into(),
        ));
    }
    Ok((
        StatusCode::CREATED,
        Json(
            tambah(
                &status,
                &pengguna,
                &konteks,
                asal.mitra_id,
                &b,
                Some(id),
                asal.versi + 1,
            )
            .await?,
        ),
    ))
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPks {
    Tandatangani,
    Berlakukan,
}

impl AksiPks {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Tandatangani => "tandatangani",
            Self::Berlakukan => "berlakukan",
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiPks {
    pub aksi: AksiPks,
}

/// BKS menandatangani lalu memberlakukan PKS. Kedaluwarsa dijalankan sistem, tidak lewat sini.
#[utoipa::path(post, path = "/api/pks/{id}/aksi", operation_id = "aksi_pks", params(("id" = Uuid, Path)), request_body = BodyAksiPks, responses(
    (status = 200, body = PksDto),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sah dari status saat ini"),
    (status = 422, body = crate::error::BodyGalat, description = "Tanggal berakhir sudah lewat"),
))]
pub async fn jalankan_aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiPks>,
) -> Result<Json<PksDto>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let p = sqlx::query!(
        r#"SELECT status::text AS "status!",
                  (tanggal_berakhir < (now() AT TIME ZONE 'Asia/Jakarta')::date) AS "lewat!"
           FROM pks WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("PKS tidak ditemukan.".into()))?;

    let aksi = b.aksi.sebagai_str();
    let t = cari(PKS, &p.status, aksi).ok_or_else(|| {
        GalatApi::UrutanTidakSah(format!(
            "Aksi \"{aksi}\" tidak dapat dilakukan saat PKS berstatus \"{}\". Muat ulang halaman untuk melihat aksi yang tersedia.",
            label_status(&p.status)
        ))
    })?;
    let peran = t.peran.ok_or(GalatApi::Internal)?;
    wajib_peran(&pengguna, &[peran]).map_err(|_| {
        GalatApi::Dilarang(format!(
            "Aksi \"{aksi}\" hanya dapat dilakukan oleh {}.",
            peran.label()
        ))
    })?;
    if p.lewat {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(vec![
            "tanggal berakhir PKS sudah lewat; buat PKS perpanjangan dengan tanggal baru".into(),
        ]));
    }

    sqlx::query!(
        "UPDATE pks SET status = $2::text::status_pks WHERE id = $1",
        id,
        t.ke
    )
    .execute(&mut *tx)
    .await?;
    transisi::catat(
        &mut tx,
        &konteks,
        Perpindahan {
            entitas: "pks",
            id,
            dari: &p.status,
            ke: t.ke,
            aksi,
            pelaku_id: Some(pengguna.id),
            peran: Some(peran),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat(&status.db, &pengguna, id).await?))
}

#[derive(Serialize, ToSchema)]
pub struct PksAkanBerakhir {
    pub pks_id: Uuid,
    pub mitra_id: Uuid,
    pub mitra: String,
    pub nomor: String,
    pub tanggal_berakhir: String,
    pub sisa_hari: i32,
    /// Sudah ada PKS perpanjangan (Draf atau seterusnya)?
    pub sudah_diperpanjang: bool,
}

/// PKS berlaku yang berakhir dalam 90 hari, yang paling dekat di atas. PIC hanya melihat milik mitranya.
#[utoipa::path(get, path = "/api/pks/akan-berakhir", operation_id = "pks_akan_berakhir", responses(
    (status = 200, body = Vec<PksAkanBerakhir>),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn akan_berakhir(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<PksAkanBerakhir>>, GalatApi> {
    let batas = super::cakupan_mitra(&pengguna)?;
    if let Some(ids) = &batas {
        for id in ids {
            wajib_lihat_mitra(&pengguna, *id)?;
        }
    }
    let baris = sqlx::query!(
        r#"SELECT p.id, p.mitra_id, m.nama AS mitra, p.nomor,
                  to_char(p.tanggal_berakhir, 'YYYY-MM-DD') AS "berakhir!",
                  (p.tanggal_berakhir - (now() AT TIME ZONE 'Asia/Jakarta')::date) AS "sisa!",
                  EXISTS (SELECT 1 FROM pks x WHERE x.menggantikan_id = p.id) AS "sudah!"
           FROM pks p JOIN mitra m ON m.id = p.mitra_id
           WHERE p.status = 'berlaku'
             AND p.tanggal_berakhir BETWEEN (now() AT TIME ZONE 'Asia/Jakarta')::date
                                        AND (now() AT TIME ZONE 'Asia/Jakarta')::date + $1::int
             AND ($2::uuid[] IS NULL OR p.mitra_id = ANY($2))
           ORDER BY p.tanggal_berakhir, m.nama"#,
        HARI_PERINGATAN,
        batas.as_deref()
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| PksAkanBerakhir {
                pks_id: r.id,
                mitra_id: r.mitra_id,
                mitra: r.mitra,
                nomor: r.nomor,
                tanggal_berakhir: r.berakhir,
                sisa_hari: r.sisa,
                sudah_diperpanjang: r.sudah,
            })
            .collect(),
    ))
}
