//! Survei mahasiswa, survei mitra, dan tracer study (M9). Satu instrumen per jenis per periode; pertanyaan terkunci
//! sesudah dibuka; jawaban append-only dan unik per instrumen per berkas. Frontend hanya mengirim jawaban dan aksi
//! `buka`; jenis responden dan kelayakannya dihitung server.

use std::collections::{BTreeMap, BTreeSet};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_peran, Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::monitoring::kasus::{catat_riwayat, kunci_unik, CatatRiwayat},
};

/// Peran yang menyusun dan membuka instrumen (Biro Layanan Immersion memegang A pada survei dan tracer).
pub const PERAN_KELOLA: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
/// Peran yang boleh membaca instrumen dan rekap (LPM dan pimpinan hanya membaca).
pub const PERAN_BACA: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Lpm,
    Peran::WrAkademik,
    Peran::Rektor,
];

/// Berkas yang sudah selesai dijalani: sejak itu survei kepuasan dibuka.
pub const STATUS_SURVEI: &[&str] = &["selesai", "dinilai", "direkognisi", "ditutup"];
/// Tracer dibuka sesudah rekognisi.
pub const STATUS_TRACER: &[&str] = &["direkognisi", "ditutup"];

const MAKS_TEKS_JAWABAN: usize = 2000;
const MAKS_PERTANYAAN: i64 = 40;

fn status_vec(daftar: &[&str]) -> Vec<String> {
    daftar.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PertanyaanDto {
    pub id: Uuid,
    pub urutan: i32,
    pub teks: String,
    /// `skala` (1 sampai 5), `pilihan`, atau `teks`.
    pub tipe: String,
    pub wajib: bool,
    pub opsi: Vec<String>,
    /// Opsi yang dihitung "bekerja atau lanjut studi" pada tracer. Hanya terlihat oleh pengelola.
    pub opsi_positif: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstrumenDto {
    pub id: Uuid,
    pub periode_id: Uuid,
    pub periode: String,
    /// `mahasiswa`, `mitra`, atau `tracer`.
    pub jenis: String,
    pub judul: String,
    /// Kosong selama masih draf.
    pub dibuka_pada: Option<String>,
    pub jumlah_jawaban: i64,
    pub pertanyaan: Vec<PertanyaanDto>,
    /// Aksi yang boleh Anda lakukan sekarang (`buka`).
    pub aksi_tersedia: Vec<String>,
    /// Pertanyaan dapat ditambah atau dihapus (selama draf).
    pub boleh_ubah: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterInstrumen {
    /// Saring per periode.
    pub periode_id: Option<Uuid>,
}

async fn muat_pertanyaan(
    db: &sqlx::PgPool,
    instrumen: &[Uuid],
    sembunyikan_positif: bool,
) -> Result<BTreeMap<Uuid, Vec<PertanyaanDto>>, sqlx::Error> {
    let baris = sqlx::query!(
        r#"SELECT id, instrumen_id, urutan, teks, tipe::text AS "tipe!", wajib, opsi, opsi_positif
           FROM pertanyaan_survei WHERE instrumen_id = ANY($1) ORDER BY instrumen_id, urutan"#,
        instrumen
    )
    .fetch_all(db)
    .await?;
    let mut peta: BTreeMap<Uuid, Vec<PertanyaanDto>> = BTreeMap::new();
    for r in baris {
        peta.entry(r.instrumen_id).or_default().push(PertanyaanDto {
            id: r.id,
            urutan: r.urutan,
            teks: r.teks,
            tipe: r.tipe,
            wajib: r.wajib,
            opsi: r.opsi.unwrap_or_default(),
            opsi_positif: if sembunyikan_positif {
                Vec::new()
            } else {
                r.opsi_positif.unwrap_or_default()
            },
        });
    }
    Ok(peta)
}

async fn muat_instrumen(
    db: &sqlx::PgPool,
    pengguna: &Pengguna,
    periode_id: Option<Uuid>,
    id: Option<Uuid>,
) -> Result<Vec<InstrumenDto>, GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT i.id, i.periode_id, pe.nama AS periode, i.jenis::text AS "jenis!", i.judul,
                  to_char(i.dibuka_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuka_pada?",
                  (SELECT count(*) FROM jawaban_survei j WHERE j.instrumen_id = i.id) AS "jumlah_jawaban!"
           FROM instrumen_survei i JOIN periode pe ON pe.id = i.periode_id
           WHERE ($1::uuid IS NULL OR i.periode_id = $1) AND ($2::uuid IS NULL OR i.id = $2)
           ORDER BY pe.tanggal_buka DESC, i.jenis"#,
        periode_id,
        id
    )
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = baris.iter().map(|b| b.id).collect();
    let mut pertanyaan = muat_pertanyaan(db, &ids, false).await?;
    let kelola = pengguna
        .peran
        .iter()
        .any(|p| PERAN_KELOLA.contains(&p.peran));
    Ok(baris
        .into_iter()
        .map(|b| {
            let draf = b.dibuka_pada.is_none();
            InstrumenDto {
                id: b.id,
                periode_id: b.periode_id,
                periode: b.periode,
                jenis: b.jenis,
                judul: b.judul,
                dibuka_pada: b.dibuka_pada,
                jumlah_jawaban: b.jumlah_jawaban,
                pertanyaan: pertanyaan.remove(&b.id).unwrap_or_default(),
                aksi_tersedia: if kelola && draf {
                    vec!["buka".to_string()]
                } else {
                    Vec::new()
                },
                boleh_ubah: kelola && draf,
            }
        })
        .collect())
}

/// Instrumen survei beserta pertanyaannya.
#[utoipa::path(get, path = "/api/outcome/survei/instrumen", operation_id = "survei_daftar_instrumen",
    params(ParameterInstrumen), responses(
    (status = 200, body = Vec<InstrumenDto>),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion dan LPM"),
))]
pub async fn daftar_instrumen(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterInstrumen>,
) -> Result<Json<Vec<InstrumenDto>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    Ok(Json(
        muat_instrumen(&status.db, &pengguna, q.periode_id, None).await?,
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyInstrumen {
    pub periode_id: Uuid,
    /// `mahasiswa`, `mitra`, atau `tracer`.
    pub jenis: String,
    /// 1 sampai 150 karakter.
    pub judul: String,
}

fn jenis_sah(j: &str) -> bool {
    matches!(j, "mahasiswa" | "mitra" | "tracer")
}

/// Biro menyusun instrumen baru (draf) untuk satu periode. Satu instrumen per jenis per periode.
#[utoipa::path(post, path = "/api/outcome/survei/instrumen", operation_id = "survei_buat_instrumen",
    request_body = BodyInstrumen, responses(
    (status = 201, body = InstrumenDto),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
    (status = 409, body = BodyGalat, description = "Instrumen jenis ini sudah ada pada periode"),
    (status = 422, body = BodyGalat, description = "Jenis atau judul tidak sah"),
))]
pub async fn buat_instrumen(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyInstrumen>,
) -> Result<(StatusCode, Json<InstrumenDto>), GalatApi> {
    wajib_peran(&pengguna, PERAN_KELOLA)?;
    let judul = b.judul.trim().to_string();
    if judul.is_empty() || judul.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Judul wajib diisi, maksimal 150 karakter. Contoh: \"Survei kepuasan mahasiswa\"."
                .into(),
        ));
    }
    if !jenis_sah(&b.jenis) {
        return Err(GalatApi::DataTidakValid(
            "Jenis survei harus mahasiswa, mitra, atau tracer. Pilih salah satunya dari daftar."
                .into(),
        ));
    }
    let ada: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM periode WHERE id = $1) AS "ada!""#,
        b.periode_id
    )
    .fetch_one(&status.db)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan(
            "Periode tidak ditemukan. Pilih periode dari daftar periode.".into(),
        ));
    }
    let mut tx = status.db.begin().await?;
    let id: Option<Uuid> = sqlx::query_scalar!(
        "INSERT INTO instrumen_survei (periode_id, jenis, judul, dibuat_oleh)
         VALUES ($1, $2::text::jenis_survei, $3, $4)
         ON CONFLICT (periode_id, jenis) DO NOTHING RETURNING id",
        b.periode_id,
        b.jenis,
        judul,
        pengguna.id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        return Err(GalatApi::Konflik(
            "Instrumen dengan jenis ini sudah ada pada periode tersebut. Buka instrumen yang ada dan ubah pertanyaannya.".into(),
        ));
    };
    let peran = crate::auth::peran_pemakai(&pengguna, PERAN_KELOLA);
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "instrumen_survei",
            id,
            dari: None,
            ke: "draf",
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
            aksi: "buat_instrumen_survei",
            entitas: "instrumen_survei",
            entitas_id: Some(id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "periode_id": b.periode_id, "jenis": b.jenis, "judul": judul }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    let mut daftar = muat_instrumen(&status.db, &pengguna, None, Some(id)).await?;
    Ok((StatusCode::CREATED, Json(daftar.remove(0))))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPertanyaan {
    /// 1 sampai 500 karakter.
    pub teks: String,
    /// `skala`, `pilihan`, atau `teks`.
    pub tipe: String,
    #[serde(default = "wajib_bawaan")]
    pub wajib: bool,
    /// Wajib untuk `pilihan` (2 sampai 10 opsi); kosong untuk tipe lain.
    #[serde(default)]
    pub opsi: Vec<String>,
    /// Opsi yang dihitung bekerja atau lanjut studi (hanya tracer); harus bagian dari `opsi`.
    #[serde(default)]
    pub opsi_positif: Vec<String>,
}

fn wajib_bawaan() -> bool {
    true
}

fn bersih(daftar: &[String]) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    for o in daftar {
        let o = o.trim().to_string();
        if !o.is_empty() && !hasil.contains(&o) {
            hasil.push(o);
        }
    }
    hasil
}

/// Menambah pertanyaan pada instrumen yang masih draf. Urutan mengikuti penambahan.
#[utoipa::path(post, path = "/api/outcome/survei/instrumen/{id}/pertanyaan", operation_id = "survei_tambah_pertanyaan",
    params(("id" = Uuid, Path, description = "ID instrumen")), request_body = BodyPertanyaan, responses(
    (status = 201, body = PertanyaanDto),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion"),
    (status = 404, body = BodyGalat, description = "Instrumen tidak ada"),
    (status = 409, body = BodyGalat, description = "Instrumen sudah dibuka"),
    (status = 422, body = BodyGalat, description = "Pertanyaan tidak sah"),
))]
pub async fn tambah_pertanyaan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyPertanyaan>,
) -> Result<(StatusCode, Json<PertanyaanDto>), GalatApi> {
    wajib_peran(&pengguna, PERAN_KELOLA)?;
    let teks = b.teks.trim().to_string();
    if teks.is_empty() || teks.chars().count() > 500 {
        return Err(GalatApi::DataTidakValid(
            "Teks pertanyaan wajib diisi, maksimal 500 karakter.".into(),
        ));
    }
    let opsi = bersih(&b.opsi);
    let positif = bersih(&b.opsi_positif);
    match b.tipe.as_str() {
        "skala" | "teks" => {
            if !opsi.is_empty() || !positif.is_empty() {
                return Err(GalatApi::DataTidakValid(
                    "Hanya pertanyaan bertipe pilihan yang memiliki opsi. Kosongkan opsi atau ubah tipenya menjadi pilihan.".into(),
                ));
            }
        }
        "pilihan" => {
            if !(2..=10).contains(&opsi.len()) {
                return Err(GalatApi::DataTidakValid(
                    "Pertanyaan pilihan memerlukan 2 sampai 10 opsi yang berbeda. Tambahkan atau kurangi opsinya.".into(),
                ));
            }
            if positif.iter().any(|p| !opsi.contains(p)) {
                return Err(GalatApi::DataTidakValid(
                    "Opsi \"bekerja atau lanjut studi\" harus salah satu dari daftar opsi. Samakan penulisannya.".into(),
                ));
            }
        }
        _ => {
            return Err(GalatApi::DataTidakValid(
                "Tipe pertanyaan harus skala, pilihan, atau teks.".into(),
            ))
        }
    }
    let mut tx = status.db.begin().await?;
    let dibuka: Option<Option<String>> = sqlx::query_scalar!(
        "SELECT dibuka_pada::text FROM instrumen_survei WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    match dibuka {
        None => {
            return Err(GalatApi::TidakDitemukan(
                "Instrumen tidak ditemukan. Muat ulang daftar instrumen.".into(),
            ))
        }
        Some(Some(_)) => {
            return Err(GalatApi::Konflik(
                "Instrumen sudah dibuka sehingga pertanyaannya terkunci. Susun instrumen baru pada periode berikutnya.".into(),
            ))
        }
        Some(None) => {}
    }
    let jumlah: i64 = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM pertanyaan_survei WHERE instrumen_id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if jumlah >= MAKS_PERTANYAAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Satu instrumen paling banyak {MAKS_PERTANYAAN} pertanyaan. Hapus yang tidak perlu terlebih dahulu."
        )));
    }
    let opsi_db: Option<&[String]> = (b.tipe == "pilihan").then_some(opsi.as_slice());
    let positif_db: Option<&[String]> =
        (b.tipe == "pilihan" && !positif.is_empty()).then_some(positif.as_slice());
    let r = sqlx::query!(
        "INSERT INTO pertanyaan_survei (instrumen_id, urutan, teks, tipe, wajib, opsi, opsi_positif)
         VALUES ($1,
                 (SELECT coalesce(max(urutan), 0) + 1 FROM pertanyaan_survei WHERE instrumen_id = $1),
                 $2, $3::text::tipe_pertanyaan, $4, $5::text[], $6::text[])
         RETURNING id, urutan",
        id,
        teks,
        b.tipe,
        b.wajib,
        opsi_db as Option<&[String]>,
        positif_db as Option<&[String]>
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "tambah_pertanyaan_survei",
            entitas: "pertanyaan_survei",
            entitas_id: Some(r.id),
            peran: crate::auth::peran_pemakai(&pengguna, PERAN_KELOLA),
            nilai_lama: None,
            nilai_baru: Some(json!({ "instrumen_id": id, "teks": teks, "tipe": b.tipe })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(PertanyaanDto {
            id: r.id,
            urutan: r.urutan,
            teks,
            tipe: b.tipe,
            wajib: b.wajib,
            opsi: opsi_db.map(<[String]>::to_vec).unwrap_or_default(),
            opsi_positif: positif_db.map(<[String]>::to_vec).unwrap_or_default(),
        }),
    ))
}

/// Menghapus pertanyaan dari instrumen yang masih draf.
#[utoipa::path(delete, path = "/api/outcome/survei/pertanyaan/{id}", operation_id = "survei_hapus_pertanyaan",
    params(("id" = Uuid, Path, description = "ID pertanyaan")), responses(
    (status = 204, description = "Terhapus"),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion"),
    (status = 404, body = BodyGalat, description = "Pertanyaan tidak ada"),
    (status = 409, body = BodyGalat, description = "Instrumen sudah dibuka"),
))]
pub async fn hapus_pertanyaan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, GalatApi> {
    wajib_peran(&pengguna, PERAN_KELOLA)?;
    let mut tx = status.db.begin().await?;
    let baris = sqlx::query!(
        r#"SELECT q.instrumen_id, q.teks, i.dibuka_pada IS NOT NULL AS "dibuka!"
           FROM pertanyaan_survei q JOIN instrumen_survei i ON i.id = q.instrumen_id
           WHERE q.id = $1 FOR UPDATE OF i"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Pertanyaan tidak ditemukan. Muat ulang daftar instrumen.".into())
    })?;
    if baris.dibuka {
        return Err(GalatApi::Konflik(
            "Instrumen sudah dibuka sehingga pertanyaannya terkunci dan tidak dapat dihapus."
                .into(),
        ));
    }
    sqlx::query!("DELETE FROM pertanyaan_survei WHERE id = $1", id)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "hapus_pertanyaan_survei",
            entitas: "pertanyaan_survei",
            entitas_id: Some(id),
            peran: crate::auth::peran_pemakai(&pengguna, PERAN_KELOLA),
            nilai_lama: Some(json!({ "instrumen_id": baris.instrumen_id, "teks": baris.teks })),
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiInstrumen {
    Buka,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiInstrumen {
    pub aksi: AksiInstrumen,
}

/// Membuka instrumen: sejak itu pertanyaannya terkunci dan responden menerima undangan. Tracer wajib memuat satu
/// pertanyaan pilihan yang menandai opsi "bekerja atau lanjut studi", karena indikator tracer dihitung darinya.
#[utoipa::path(post, path = "/api/outcome/survei/instrumen/{id}/aksi", operation_id = "survei_aksi_instrumen",
    params(("id" = Uuid, Path, description = "ID instrumen")), request_body = BodyAksiInstrumen, responses(
    (status = 200, body = InstrumenDto),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion"),
    (status = 404, body = BodyGalat, description = "Instrumen tidak ada"),
    (status = 409, body = BodyGalat, description = "Instrumen sudah dibuka"),
    (status = 422, body = BodyGalat, description = "Instrumen belum lengkap"),
))]
pub async fn aksi_instrumen(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiInstrumen>,
) -> Result<Json<InstrumenDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_KELOLA)?;
    let AksiInstrumen::Buka = b.aksi;
    let mut tx = status.db.begin().await?;
    let baris = sqlx::query!(
        r#"SELECT jenis::text AS "jenis!", dibuka_pada IS NOT NULL AS "dibuka!"
           FROM instrumen_survei WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Instrumen tidak ditemukan. Muat ulang daftar instrumen.".into())
    })?;
    if baris.dibuka {
        return Err(GalatApi::UrutanTidakSah(
            "Instrumen ini sudah dibuka dan tidak dapat dibuka ulang. Muat ulang daftar instrumen."
                .into(),
        ));
    }
    let r = sqlx::query!(
        r#"SELECT count(*) AS "total!",
                  count(*) FILTER (WHERE tipe = 'pilihan' AND opsi_positif IS NOT NULL) AS "penanda!"
           FROM pertanyaan_survei WHERE instrumen_id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    let mut kurang = Vec::new();
    if r.total == 0 {
        kurang
            .push("Tambahkan paling sedikit satu pertanyaan sebelum instrumen dibuka.".to_string());
    }
    if baris.jenis == "tracer" && r.penanda == 0 {
        kurang.push(
            "Tracer memerlukan satu pertanyaan pilihan yang menandai opsi \"bekerja atau lanjut studi\"; indikator tracer dihitung dari pertanyaan itu."
                .to_string(),
        );
    }
    if !kurang.is_empty() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(kurang));
    }
    sqlx::query!(
        "UPDATE instrumen_survei SET dibuka_pada = now(), dibuka_oleh = $2 WHERE id = $1",
        id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    let peran = crate::auth::peran_pemakai(&pengguna, PERAN_KELOLA);
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "instrumen_survei",
            id,
            dari: Some("draf"),
            ke: "dibuka",
            aksi: "buka",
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
            aksi: "buka_instrumen_survei",
            entitas: "instrumen_survei",
            entitas_id: Some(id),
            peran,
            nilai_lama: Some(json!({ "status": "draf" })),
            nilai_baru: Some(json!({ "status": "dibuka" })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    let mut daftar = muat_instrumen(&status.db, &pengguna, None, Some(id)).await?;
    Ok(Json(daftar.remove(0)))
}

// ---------------------------------------------------------------------------------------------------------------
// Responden

#[derive(Debug, Serialize, ToSchema)]
pub struct PertanyaanResponden {
    pub id: Uuid,
    pub urutan: i32,
    pub teks: String,
    pub tipe: String,
    pub wajib: bool,
    pub opsi: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TugasSurvei {
    pub instrumen_id: Uuid,
    pub jenis: String,
    pub judul: String,
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub sudah_diisi: bool,
    pub pertanyaan: Vec<PertanyaanResponden>,
}

/// Peran responden yang dipakai pengguna untuk jenis survei ini, bila ada.
fn peran_responden(pengguna: &Pengguna, jenis: &str) -> Option<Peran> {
    match jenis {
        "mahasiswa" | "tracer" => pengguna
            .punya_peran(Peran::Mahasiswa)
            .then_some(Peran::Mahasiswa),
        "mitra" => pengguna
            .punya_peran(Peran::PicMitra)
            .then_some(Peran::PicMitra),
        _ => None,
    }
}

fn mitra_pengguna(pengguna: &Pengguna) -> Vec<Uuid> {
    pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::PicMitra)
        .filter_map(|p| match p.cakupan {
            Cakupan::Mitra(m) => Some(m),
            _ => None,
        })
        .collect()
}

/// Survei yang menunggu Anda: mahasiswa menjawab survei dan tracer untuk berkasnya, PIC Mitra menjawab survei mitra
/// untuk peserta di mitranya. Daftar selalu dihitung dari peran dan cakupan Anda.
#[utoipa::path(get, path = "/api/outcome/survei/tugas", operation_id = "survei_tugas", responses(
    (status = 200, body = Vec<TugasSurvei>),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
))]
pub async fn tugas(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<TugasSurvei>>, GalatApi> {
    let mitra = mitra_pengguna(&pengguna);
    let mahasiswa = pengguna.punya_peran(Peran::Mahasiswa);
    if !mahasiswa && mitra.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let baris = sqlx::query!(
        r#"SELECT i.id AS instrumen_id, i.jenis::text AS "jenis!", i.judul, b.id AS berkas_id, ms.nim, ms.nama,
                  EXISTS(SELECT 1 FROM jawaban_survei j WHERE j.instrumen_id = i.id AND j.berkas_id = b.id) AS "sudah!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
           JOIN instrumen_survei i ON i.periode_id = b.periode_id AND i.dibuka_pada IS NOT NULL
           WHERE ($1 AND ms.pengguna_id = $2
                  AND ((i.jenis = 'mahasiswa' AND b.status::text = ANY($3))
                       OR (i.jenis = 'tracer' AND b.status::text = ANY($4))))
              OR (i.jenis = 'mitra' AND b.status::text = ANY($3)
                  AND EXISTS (SELECT 1 FROM penempatan pe JOIN lowongan l ON l.id = pe.lowongan_id
                               WHERE pe.berkas_id = b.id AND pe.status = 'aktif' AND l.mitra_id = ANY($5)))
           ORDER BY 6, i.dibuka_pada, ms.nama"#,
        mahasiswa,
        pengguna.id,
        &status_vec(STATUS_SURVEI),
        &status_vec(STATUS_TRACER),
        &mitra
    )
    .fetch_all(&status.db)
    .await?;
    let ids: Vec<Uuid> = baris
        .iter()
        .map(|b| b.instrumen_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let pertanyaan = muat_pertanyaan(&status.db, &ids, true).await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|b| TugasSurvei {
                pertanyaan: pertanyaan
                    .get(&b.instrumen_id)
                    .map(|l| {
                        l.iter()
                            .map(|q| PertanyaanResponden {
                                id: q.id,
                                urutan: q.urutan,
                                teks: q.teks.clone(),
                                tipe: q.tipe.clone(),
                                wajib: q.wajib,
                                opsi: q.opsi.clone(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                instrumen_id: b.instrumen_id,
                jenis: b.jenis,
                judul: b.judul,
                berkas_id: b.berkas_id,
                nim: b.nim,
                mahasiswa: b.nama,
                sudah_diisi: b.sudah,
            })
            .collect(),
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ButirJawaban {
    pub pertanyaan_id: Uuid,
    /// 1 sampai 5, untuk pertanyaan bertipe skala.
    pub skala: Option<i16>,
    /// Salah satu opsi, untuk pertanyaan bertipe pilihan.
    pub pilihan: Option<String>,
    /// Teks bebas, maksimal 2.000 karakter.
    pub teks: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyJawaban {
    pub jawaban: Vec<ButirJawaban>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HasilJawaban {
    pub jawaban_id: Uuid,
}

/// Mengirim jawaban satu instrumen untuk satu berkas. Jawaban tidak dapat diubah atau diulang.
#[utoipa::path(post, path = "/api/outcome/survei/instrumen/{id}/berkas/{berkas_id}/jawaban",
    operation_id = "survei_kirim_jawaban",
    params(("id" = Uuid, Path, description = "ID instrumen"), ("berkas_id" = Uuid, Path, description = "ID berkas")),
    request_body = BodyJawaban, responses(
    (status = 201, body = HasilJawaban),
    (status = 403, body = BodyGalat, description = "Bukan responden instrumen ini untuk berkas ini"),
    (status = 404, body = BodyGalat, description = "Instrumen atau berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Sudah dijawab, instrumen belum dibuka, atau berkas belum waktunya"),
    (status = 422, body = BodyGalat, description = "Jawaban tidak sah"),
))]
pub async fn kirim_jawaban(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path((id, berkas_id)): Path<(Uuid, Uuid)>,
    JsonAman(b): JsonAman<BodyJawaban>,
) -> Result<(StatusCode, Json<HasilJawaban>), GalatApi> {
    let instrumen = sqlx::query!(
        r#"SELECT periode_id, jenis::text AS "jenis!", dibuka_pada IS NOT NULL AS "dibuka!"
           FROM instrumen_survei WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Survei tidak ditemukan. Muat ulang daftar survei Anda.".into())
    })?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    let berkas = sqlx::query!(
        r#"SELECT periode_id, status::text AS "status!" FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&status.db)
    .await?;

    // Hanya responden yang sah: mahasiswa pemilik berkas, atau PIC Mitra tempat berkas ditempatkan.
    let peran = peran_responden(&pengguna, &instrumen.jenis).ok_or_else(|| {
        GalatApi::Dilarang(
            "Survei ini tidak ditujukan untuk peran Anda. Mahasiswa mengisi survei mahasiswa dan tracer; PIC Mitra mengisi survei mitra.".into(),
        )
    })?;
    let milik_sendiri = match peran {
        Peran::Mahasiswa => objek.mahasiswa_pengguna_id == Some(pengguna.id),
        _ => matches!(objek.mitra_id, Some(m) if mitra_pengguna(&pengguna).contains(&m)),
    };
    if !milik_sendiri || berkas.periode_id != instrumen.periode_id {
        return Err(GalatApi::Dilarang(
            "Anda hanya dapat menjawab survei untuk berkas Anda sendiri atau peserta di mitra Anda.".into(),
        ));
    }
    if !instrumen.dibuka {
        return Err(GalatApi::UrutanTidakSah(
            "Survei ini belum dibuka. Tunggu undangan dari Biro Layanan Immersion.".into(),
        ));
    }
    let boleh_status = if instrumen.jenis == "tracer" {
        STATUS_TRACER
    } else {
        STATUS_SURVEI
    };
    if !boleh_status.contains(&berkas.status.as_str()) {
        return Err(GalatApi::UrutanTidakSah(
            if instrumen.jenis == "tracer" {
                "Tracer study dibuka setelah rekognisi nilai di SIAKAD. Tunggu hingga berkas berstatus Direkognisi."
            } else {
                "Survei dibuka setelah pelaksanaan Immersion selesai. Tunggu hingga berkas berstatus Selesai."
            }
            .into(),
        ));
    }

    // Validasi jawaban terhadap pertanyaan instrumen.
    let pertanyaan = sqlx::query!(
        r#"SELECT id, teks, tipe::text AS "tipe!", wajib, opsi FROM pertanyaan_survei WHERE instrumen_id = $1"#,
        id
    )
    .fetch_all(&status.db)
    .await?;
    let mut dijawab: BTreeSet<Uuid> = BTreeSet::new();
    for j in &b.jawaban {
        let Some(q) = pertanyaan.iter().find(|q| q.id == j.pertanyaan_id) else {
            return Err(GalatApi::DataTidakValid(
                "Ada jawaban untuk pertanyaan yang bukan bagian survei ini. Muat ulang halaman lalu isi kembali.".into(),
            ));
        };
        if !dijawab.insert(q.id) {
            return Err(GalatApi::DataTidakValid(format!(
                "Pertanyaan \"{}\" dijawab lebih dari sekali. Kirim satu jawaban per pertanyaan.",
                q.teks
            )));
        }
        let terisi = (j.skala.is_some() as u8)
            + (j.pilihan.is_some() as u8)
            + (j.teks.as_deref().is_some_and(|t| !t.trim().is_empty()) as u8);
        let galat =
            |pesan: &str| GalatApi::DataTidakValid(format!("Pertanyaan \"{}\": {pesan}", q.teks));
        if terisi != 1 {
            return Err(galat("isi tepat satu jawaban sesuai jenis pertanyaannya."));
        }
        match q.tipe.as_str() {
            "skala" if j.skala.is_some_and(|s| (1..=5).contains(&s)) => {}
            "skala" => return Err(galat("pilih angka 1 sampai 5.")),
            "pilihan"
                if j.pilihan
                    .as_ref()
                    .is_some_and(|p| q.opsi.as_deref().unwrap_or_default().contains(p)) => {}
            "pilihan" => return Err(galat("pilih salah satu opsi yang tersedia.")),
            _ => match j.teks.as_deref().map(str::trim) {
                Some(t) if !t.is_empty() && t.chars().count() <= MAKS_TEKS_JAWABAN => {}
                _ => {
                    return Err(galat(&format!(
                        "tulis jawaban teks, maksimal {MAKS_TEKS_JAWABAN} karakter."
                    )))
                }
            },
        }
    }
    let kurang: Vec<String> = pertanyaan
        .iter()
        .filter(|q| q.wajib && !dijawab.contains(&q.id))
        .map(|q| format!("Jawab pertanyaan wajib: \"{}\".", q.teks))
        .collect();
    if !kurang.is_empty() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(kurang));
    }

    let mut tx = status.db.begin().await?;
    let jawaban_id: Uuid = match sqlx::query_scalar!(
        "INSERT INTO jawaban_survei (instrumen_id, berkas_id, responden_id, peran)
         VALUES ($1, $2, $3, $4::text::peran) RETURNING id",
        id,
        berkas_id,
        pengguna.id,
        peran.sebagai_str()
    )
    .fetch_one(&mut *tx)
    .await
    {
        Ok(v) => v,
        Err(e) if kunci_unik(&e) => {
            return Err(GalatApi::Konflik(
                "Survei ini sudah dijawab untuk berkas tersebut dan tidak dapat diubah. Terima kasih atas partisipasi Anda.".into(),
            ))
        }
        Err(e) => return Err(e.into()),
    };
    for j in &b.jawaban {
        sqlx::query!(
            "INSERT INTO jawaban_butir (jawaban_id, pertanyaan_id, skala, pilihan, teks) VALUES ($1, $2, $3, $4, $5)",
            jawaban_id,
            j.pertanyaan_id,
            j.skala,
            j.pilihan,
            j.teks.as_deref().map(str::trim)
        )
        .execute(&mut *tx)
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "kirim_jawaban_survei",
            entitas: "jawaban_survei",
            entitas_id: Some(jawaban_id),
            peran: Some(peran),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "instrumen_id": id, "berkas_id": berkas_id, "jenis": instrumen.jenis }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(HasilJawaban { jawaban_id })))
}
