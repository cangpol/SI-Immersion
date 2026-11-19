//! Tagihan per berkas dan status lunas (M11). `tandai_lunas` adalah SATU-SATUNYA tempat status lunas ditulis: dipanggil
//! konfirmasi Biro Keuangan dan impor sistem keuangan. `status_keuangan` dibaca rekognisi.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgExecutor};
use utoipa::{IntoParams, ToSchema};

use super::komponen::PERAN_BACA;
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_dalam_cakupan, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::monitoring::kasus::{catat_riwayat, CatatRiwayat},
};

/// Status berkas yang sudah ditempatkan: sejak itu tagihan program diterbitkan (spesifikasi: "setelah penempatan
/// ditetapkan").
const STATUS_DITAGIH: &[&str] = &[
    "ditempatkan",
    "la_lengkap",
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
    "direkognisi",
];

/// Keadaan administrasi keuangan satu berkas. Lunas = semua komponen biaya program sudah ditagihkan DAN sudah lunas;
/// program tanpa komponen biaya berarti tidak ada yang harus dibayar.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct StatusKeuangan {
    pub lunas: bool,
    /// Tagihan yang sudah terbit tetapi belum lunas.
    pub belum_lunas: i64,
    /// Komponen biaya program yang belum diterbitkan tagihannya untuk berkas ini.
    pub belum_terbit: i64,
}

pub async fn status_keuangan<'e, E: PgExecutor<'e>>(
    db: E,
    berkas_id: Uuid,
) -> Result<StatusKeuangan, sqlx::Error> {
    let r = sqlx::query!(
        r#"SELECT
             (SELECT count(*) FROM komponen_biaya k
               WHERE k.program_id = b.program_id
                 AND NOT EXISTS (SELECT 1 FROM tagihan t WHERE t.berkas_id = b.id AND t.komponen_id = k.id)) AS "belum_terbit!",
             (SELECT count(*) FROM tagihan t WHERE t.berkas_id = b.id AND t.status = 'belum_lunas') AS "belum_lunas!"
           FROM berkas_immersion b WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_one(db)
    .await?;
    Ok(StatusKeuangan {
        lunas: r.belum_terbit == 0 && r.belum_lunas == 0,
        belum_lunas: r.belum_lunas,
        belum_terbit: r.belum_terbit,
    })
}

/// Menandai satu tagihan lunas. `oleh` kosong untuk impor sistem keuangan. Mengembalikan `false` bila sudah lunas
/// (tidak ada yang berubah), supaya impor berulang aman.
pub async fn tandai_lunas(
    tx: &mut PgConnection,
    tagihan_id: Uuid,
    oleh: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    let sumber = if oleh.is_some() {
        "konfirmasi"
    } else {
        "impor"
    };
    let n = sqlx::query!(
        "UPDATE tagihan SET status = 'lunas', dilunasi_pada = now(), dilunasi_oleh = $2, sumber_lunas = $3
         WHERE id = $1 AND status = 'belum_lunas'",
        tagihan_id,
        oleh,
        sumber
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    catat_riwayat(
        tx,
        CatatRiwayat {
            entitas: "tagihan",
            id: tagihan_id,
            dari: Some("belum_lunas"),
            ke: "lunas",
            aksi: if oleh.is_some() {
                "konfirmasi_lunas"
            } else {
                "impor_lunas"
            },
            pelaku: oleh,
            peran: oleh.map(|_| Peran::BiroKeuangan),
            alasan: None,
        },
    )
    .await?;
    Ok(true)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagihanDto {
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub komponen: String,
    /// Rupiah penuh.
    pub jumlah: i64,
    /// `belum_lunas` atau `lunas`.
    pub status: String,
    pub diterbitkan_pada: String,
    pub dilunasi_pada: Option<String>,
    /// `konfirmasi` (Biro Keuangan) atau `impor` (sistem keuangan).
    pub sumber_lunas: Option<String>,
    pub aksi_tersedia: Vec<AksiTagihan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiTagihan {
    /// Biro Keuangan mengonfirmasi pembayaran sudah diterima.
    KonfirmasiLunas,
}

struct BarisTagihan {
    id: Uuid,
    berkas_id: Uuid,
    nim: String,
    mahasiswa: String,
    komponen: String,
    jumlah: i64,
    status: String,
    diterbitkan_pada: String,
    dilunasi_pada: Option<String>,
    sumber_lunas: Option<String>,
}

impl BarisTagihan {
    fn ke_dto(self, pengguna: &Pengguna) -> TagihanDto {
        let bisa = self.status == "belum_lunas" && pengguna.punya_peran(Peran::BiroKeuangan);
        TagihanDto {
            id: self.id,
            berkas_id: self.berkas_id,
            nim: self.nim,
            mahasiswa: self.mahasiswa,
            komponen: self.komponen,
            jumlah: self.jumlah,
            status: self.status,
            diterbitkan_pada: self.diterbitkan_pada,
            dilunasi_pada: self.dilunasi_pada,
            sumber_lunas: self.sumber_lunas,
            aksi_tersedia: if bisa {
                vec![AksiTagihan::KonfirmasiLunas]
            } else {
                vec![]
            },
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterTagihan {
    pub program_id: Option<Uuid>,
    /// `belum_lunas` atau `lunas`.
    pub status: Option<String>,
}

/// Tagihan lintas berkas untuk pengelola (Biro Keuangan, Biro Immersion, BAA); paling banyak 500 baris.
#[utoipa::path(get, path = "/api/keuangan/tagihan", operation_id = "keuangan_daftar_tagihan",
    params(ParameterTagihan), responses(
    (status = 200, body = Vec<TagihanDto>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 422, body = BodyGalat, description = "Status tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterTagihan>,
) -> Result<Json<Vec<TagihanDto>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    if let Some(s) = &q.status {
        if !["belum_lunas", "lunas"].contains(&s.as_str()) {
            return Err(GalatApi::DataTidakValid(
                "Status tidak dikenal. Pilih belum_lunas atau lunas.".into(),
            ));
        }
    }
    let baris = sqlx::query_as!(
        BarisTagihan,
        r#"SELECT t.id, t.berkas_id, m.nim, m.nama AS mahasiswa, k.nama AS komponen,
                  t.jumlah::bigint AS "jumlah!", t.status::text AS "status!",
                  to_char(t.diterbitkan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diterbitkan_pada!",
                  to_char(t.dilunasi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dilunasi_pada?",
                  t.sumber_lunas
           FROM tagihan t
           JOIN komponen_biaya k ON k.id = t.komponen_id
           JOIN berkas_immersion b ON b.id = t.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE ($1::uuid IS NULL OR k.program_id = $1)
             AND ($2::text IS NULL OR t.status::text = $2)
           ORDER BY t.status DESC, t.diterbitkan_pada, m.nim
           LIMIT 500"#,
        q.program_id,
        q.status
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris.into_iter().map(|b| b.ke_dto(&pengguna)).collect(),
    ))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KeuanganBerkas {
    pub status: StatusKeuangan,
    pub tagihan: Vec<TagihanDto>,
}

/// Tagihan dan status lunas satu berkas. Mahasiswa pemilik, Kaprodi prodinya, dan pengelola keuangan yang membaca.
#[utoipa::path(get, path = "/api/keuangan/berkas/{id}", operation_id = "keuangan_per_berkas",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = KeuanganBerkas),
    (status = 403, body = BodyGalat, description = "Di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn per_berkas(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<KeuanganBerkas>, GalatApi> {
    let mut boleh: Vec<Peran> = PERAN_BACA.to_vec();
    boleh.extend([Peran::Mahasiswa, Peran::Kaprodi]);
    wajib_peran(&pengguna, &boleh)?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    let baris = sqlx::query_as!(
        BarisTagihan,
        r#"SELECT t.id, t.berkas_id, m.nim, m.nama AS mahasiswa, k.nama AS komponen,
                  t.jumlah::bigint AS "jumlah!", t.status::text AS "status!",
                  to_char(t.diterbitkan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diterbitkan_pada!",
                  to_char(t.dilunasi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dilunasi_pada?",
                  t.sumber_lunas
           FROM tagihan t
           JOIN komponen_biaya k ON k.id = t.komponen_id
           JOIN berkas_immersion b ON b.id = t.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE t.berkas_id = $1 ORDER BY k.nama"#,
        berkas_id
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(KeuanganBerkas {
        status: status_keuangan(&status.db, berkas_id).await?,
        tagihan: baris.into_iter().map(|b| b.ke_dto(&pengguna)).collect(),
    }))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HasilTerbit {
    /// Tagihan baru yang diterbitkan; berkas yang sudah punya tagihan komponen itu dilewati.
    pub diterbitkan: u64,
}

/// Biro Keuangan menerbitkan tagihan seluruh komponen program untuk setiap berkas yang sudah ditempatkan. Aman
/// dijalankan berulang: tagihan yang sudah ada tidak digandakan, komponen baru ditagihkan.
#[utoipa::path(post, path = "/api/keuangan/program/{id}/tagihan", operation_id = "keuangan_terbitkan_tagihan",
    params(("id" = Uuid, Path, description = "ID program")), responses(
    (status = 200, body = HasilTerbit),
    (status = 403, body = BodyGalat, description = "Hanya Biro Keuangan"),
    (status = 404, body = BodyGalat, description = "Program tidak ada"),
    (status = 409, body = BodyGalat, description = "Program belum punya komponen biaya"),
))]
pub async fn terbitkan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(program_id): Path<Uuid>,
) -> Result<Json<HasilTerbit>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroKeuangan])?;
    let mut tx = status.db.begin().await?;
    let ada: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM program WHERE id = $1) AS "ada!""#,
        program_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan(
            "Program tidak ditemukan. Pilih program dari daftar program periode.".into(),
        ));
    }
    let punya: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM komponen_biaya WHERE program_id = $1) AS "ada!""#,
        program_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !punya {
        return Err(GalatApi::Konflik(
            "Program ini belum punya komponen biaya. Tambahkan komponen biaya dulu, lalu terbitkan tagihan."
                .into(),
        ));
    }
    let n = sqlx::query!(
        "INSERT INTO tagihan (berkas_id, komponen_id, jumlah, diterbitkan_oleh)
         SELECT b.id, k.id, k.jumlah, $2
         FROM berkas_immersion b JOIN komponen_biaya k ON k.program_id = b.program_id
         WHERE b.program_id = $1 AND b.status::text = ANY($3)
         ON CONFLICT (berkas_id, komponen_id) DO NOTHING",
        program_id,
        pengguna.id,
        &STATUS_DITAGIH
            .iter()
            .map(|s| (*s).to_string())
            .collect::<Vec<_>>()
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "terbitkan_tagihan",
            entitas: "program",
            entitas_id: Some(program_id),
            peran: Some(Peran::BiroKeuangan),
            nilai_lama: None,
            nilai_baru: Some(json!({ "diterbitkan": n })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(HasilTerbit { diterbitkan: n }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiTagihan {
    pub aksi: AksiTagihan,
}

/// Biro Keuangan mengonfirmasi pembayaran. Tagihan yang sudah lunas tidak dapat dikonfirmasi lagi (409).
#[utoipa::path(post, path = "/api/keuangan/tagihan/{id}/aksi", operation_id = "keuangan_aksi_tagihan",
    params(("id" = Uuid, Path, description = "ID tagihan")), request_body = BodyAksiTagihan, responses(
    (status = 200, body = TagihanDto),
    (status = 403, body = BodyGalat, description = "Hanya Biro Keuangan"),
    (status = 404, body = BodyGalat, description = "Tagihan tidak ada"),
    (status = 409, body = BodyGalat, description = "Tagihan sudah lunas"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiTagihan>,
) -> Result<(StatusCode, Json<TagihanDto>), GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroKeuangan])?;
    let AksiTagihan::KonfirmasiLunas = b.aksi;
    let mut tx = status.db.begin().await?;
    let sekarang: Option<String> = sqlx::query_scalar!(
        "SELECT status::text FROM tagihan WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Tagihan tidak ditemukan. Muat ulang daftar tagihan.".into())
    })?;
    if sekarang.as_deref() != Some("belum_lunas") {
        return Err(GalatApi::UrutanTidakSah(
            "Tagihan ini sudah lunas, jadi tidak perlu dikonfirmasi lagi. Muat ulang daftar tagihan.".into(),
        ));
    }
    tandai_lunas(&mut tx, id, Some(pengguna.id)).await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "konfirmasi_lunas",
            entitas: "tagihan",
            entitas_id: Some(id),
            peran: Some(Peran::BiroKeuangan),
            nilai_lama: Some(json!({ "status": "belum_lunas" })),
            nilai_baru: Some(json!({ "status": "lunas" })),
            alasan: None,
        },
    )
    .await?;
    let baris = sqlx::query_as!(
        BarisTagihan,
        r#"SELECT t.id, t.berkas_id, m.nim, m.nama AS mahasiswa, k.nama AS komponen,
                  t.jumlah::bigint AS "jumlah!", t.status::text AS "status!",
                  to_char(t.diterbitkan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diterbitkan_pada!",
                  to_char(t.dilunasi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dilunasi_pada?",
                  t.sumber_lunas
           FROM tagihan t
           JOIN komponen_biaya k ON k.id = t.komponen_id
           JOIN berkas_immersion b ON b.id = t.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE t.id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::OK, Json(baris.ke_dto(&pengguna))))
}
