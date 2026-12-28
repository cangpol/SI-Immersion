//! Pendaftaran mahasiswa (M4, Tahap 3). Mahasiswa memilih satu Program dan mengisi formulir untuk BERKASNYA
//! SENDIRI; tidak ada pendaftaran atas nama orang lain. Data akademik tidak pernah diterima dari klien.
//! Mengajukan, memverifikasi, dan memvalidasi memakai satu-satunya pintu `POST /api/berkas/{id}/aksi`.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::types::Uuid;
use utoipa::ToSchema;

use super::{
    detail::{DataAkademik, MAKS_MINAT, MAKS_MOTIVASI},
    ringkasan, RingkasanBerkas,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_dalam_cakupan, wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::program::aturan::SyaratEligibilitas,
};

#[derive(Serialize, ToSchema)]
pub struct ProfilMahasiswa {
    pub nim: String,
    pub nama: String,
    pub prodi: String,
    #[serde(flatten)]
    pub akademik: DataAkademik,
}

#[derive(Serialize, ToSchema)]
pub struct ProgramPendaftaran {
    pub id: Uuid,
    pub periode_id: Uuid,
    pub periode: String,
    pub skema: String,
    pub syarat_eligibilitas: SyaratEligibilitas,
    pub dokumen_wajib: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct PendaftaranSaya {
    pub mahasiswa: ProfilMahasiswa,
    /// Berkas Anda pada periode yang sedang membuka pendaftaran (atau yang terbaru bila tidak ada).
    pub berkas_id: Option<Uuid>,
    /// Program yang sedang membuka pendaftaran.
    pub program_tersedia: Vec<ProgramPendaftaran>,
}

/// Hanya mahasiswa pemilik berkas yang boleh mengisi formulir dan mengunggah dokumen (tidak ada "input atas nama").
pub(crate) fn wajib_pemilik(
    pengguna: &Pengguna,
    objek: &crate::auth::ObjekBerkas,
    kerja: &str,
) -> Result<(), GalatApi> {
    let pemilik = objek.mahasiswa_pengguna_id == Some(pengguna.id)
        && pengguna.peran.iter().any(|p| p.peran == Peran::Mahasiswa);
    if pemilik {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(format!(
            "Hanya mahasiswa pemilik berkas yang dapat {kerja}."
        )))
    }
}

pub(crate) struct Saya {
    pub(crate) id: Uuid,
}

fn tidak_tertaut() -> GalatApi {
    GalatApi::Dilarang(
        "Akun Anda belum tertaut ke data mahasiswa di SIAKAD. Hubungi BAA agar NIM Anda disinkronkan, lalu masuk kembali.".into(),
    )
}

pub(crate) async fn mahasiswa_saya(status: &Status, pengguna: &Pengguna) -> Result<Saya, GalatApi> {
    wajib_peran(pengguna, &[Peran::Mahasiswa])?;
    sqlx::query_scalar!(
        "SELECT id FROM mahasiswa_siakad WHERE pengguna_id = $1",
        pengguna.id
    )
    .fetch_optional(&status.db)
    .await?
    .map(|id| Saya { id })
    .ok_or_else(tidak_tertaut)
}

/// Berkas mahasiswa yang dipakai layarnya: di periode yang pendaftarannya dibuka lebih dulu, lalu yang terbaru.
pub(crate) async fn berkas_terkini(
    db: &sqlx::PgPool,
    mahasiswa_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM berkas_immersion b
         WHERE mahasiswa_id = $1
         ORDER BY EXISTS (SELECT 1 FROM program p WHERE p.periode_id = b.periode_id AND p.status = 'dibuka') DESC,
                  dibuat_pada DESC LIMIT 1",
        mahasiswa_id
    )
    .fetch_optional(db)
    .await
}

/// Data akademik Anda (hanya baca), program yang membuka pendaftaran, dan nomor berkas Anda bila sudah ada.
#[utoipa::path(get, path = "/api/pendaftaran/saya", operation_id = "pendaftaran_saya", responses(
    (status = 200, body = PendaftaranSaya),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa, atau akun belum tertaut ke SIAKAD"),
))]
pub async fn saya(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<PendaftaranSaya>, GalatApi> {
    let s = mahasiswa_saya(&status, &pengguna).await?;
    let m = sqlx::query!(
        r#"SELECT m.nim, m.nama, p.nama AS prodi, m.ipk::float8 AS "ipk!", m.sks_lulus, m.semester, m.status_aktif,
                  to_char(m.disinkronkan_pada AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD"T"HH24:MI:SS') AS "disinkronkan_pada!"
           FROM mahasiswa_siakad m JOIN prodi p ON p.id = m.prodi_id WHERE m.id = $1"#,
        s.id
    )
    .fetch_one(&status.db)
    .await?;

    let program = sqlx::query!(
        "SELECT pr.id, pr.periode_id, pe.nama AS periode, sk.nama AS skema, pe.min_sks_lulus,
                a.syarat_eligibilitas, a.dokumen_wajib
         FROM program pr
         JOIN periode pe ON pe.id = pr.periode_id
         JOIN skema sk ON sk.id = pr.skema_id
         JOIN aturan_skema a ON a.id = pr.aturan_skema_id
         WHERE pr.status = 'dibuka'
         ORDER BY pe.tanggal_buka DESC, sk.nama"
    )
    .fetch_all(&status.db)
    .await?;
    let berkas_id = berkas_terkini(&status.db, s.id).await?;

    Ok(Json(PendaftaranSaya {
        mahasiswa: ProfilMahasiswa {
            nim: m.nim,
            nama: m.nama,
            prodi: m.prodi,
            akademik: DataAkademik {
                ipk: m.ipk,
                sks_lulus: m.sks_lulus,
                semester: m.semester,
                status_aktif: m.status_aktif,
                disinkronkan_pada: m.disinkronkan_pada,
            },
        },
        berkas_id,
        program_tersedia: program
            .into_iter()
            .map(|p| {
                let mut syarat: SyaratEligibilitas =
                    serde_json::from_value(p.syarat_eligibilitas).unwrap_or_default();
                syarat.sks_lulus_minimum = Some(
                    syarat
                        .sks_lulus_minimum
                        .map_or(p.min_sks_lulus, |s| s.max(p.min_sks_lulus)),
                );
                ProgramPendaftaran {
                    id: p.id,
                    periode_id: p.periode_id,
                    periode: p.periode,
                    skema: p.skema,
                    syarat_eligibilitas: syarat,
                    dokumen_wajib: serde_json::from_value(p.dokumen_wajib).unwrap_or_default(),
                }
            })
            .collect(),
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyDaftar {
    /// Program (skema) yang dipilih. Satu Berkas per mahasiswa per periode.
    pub program_id: Uuid,
}

struct ProgramBuka {
    periode_id: Uuid,
}

async fn program_dibuka(status: &Status, id: Uuid) -> Result<ProgramBuka, GalatApi> {
    let p = sqlx::query!(
        r#"SELECT periode_id, status::text AS "status!" FROM program WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Program tidak ditemukan. Muat ulang halaman lalu pilih program dari daftar.".into(),
        )
    })?;
    if p.status != "dibuka" {
        return Err(GalatApi::DataTidakValid(
            "Program ini sedang tidak membuka pendaftaran. Pilih program lain yang pendaftarannya dibuka.".into(),
        ));
    }
    Ok(ProgramBuka {
        periode_id: p.periode_id,
    })
}

/// Membuat Berkas berstatus Draf untuk Anda pada program yang dipilih. Status tidak pernah dikirim klien.
#[utoipa::path(post, path = "/api/pendaftaran", operation_id = "pendaftaran_buat", request_body = BodyDaftar, responses(
    (status = 201, body = RingkasanBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa, atau akun belum tertaut ke SIAKAD"),
    (status = 404, body = crate::error::BodyGalat, description = "Program tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Anda sudah punya Berkas pada periode ini"),
    (status = 422, body = crate::error::BodyGalat, description = "Program tidak membuka pendaftaran"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyDaftar>,
) -> Result<(StatusCode, Json<RingkasanBerkas>), GalatApi> {
    let s = mahasiswa_saya(&status, &pengguna).await?;
    let program = program_dibuka(&status, b.program_id).await?;

    let mut tx = status.db.begin().await?;
    let dibuat = sqlx::query_scalar!(
        "INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id) VALUES ($1, $2, $3) RETURNING id",
        s.id,
        program.periode_id,
        b.program_id
    )
    .fetch_one(&mut *tx)
    .await;
    let id = match dibuat {
        Ok(id) => id,
        Err(e) if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") => {
            return Err(GalatApi::Konflik(
                "Anda sudah punya Berkas pada periode ini. Buka Berkas Anda untuk melanjutkan; satu mahasiswa hanya punya satu Berkas per periode.".into(),
            ));
        }
        Err(e) => return Err(e.into()),
    };
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
         VALUES ('berkas_immersion', $1, NULL, 'draf', 'daftar', $2, 'mahasiswa')",
        id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "daftar",
            entitas: "berkas_immersion",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(json!({ "status": "draf", "program_id": b.program_id })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(ringkasan(&status, &pengguna, id).await?),
    ))
}

/// Isi formulir (draf tersimpan otomatis). Sengaja tanpa IPK, SKS, atau semester: itu dari SIAKAD.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyIsian {
    /// Ganti program selama masih draf. Kosong = tidak berubah.
    pub program_id: Option<Uuid>,
    pub minat: Option<String>,
    pub motivasi: Option<String>,
}

fn bersihkan(nilai: Option<String>, maks: usize, nama: &str) -> Result<Option<String>, GalatApi> {
    let v = nilai
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if v.as_ref().is_some_and(|s| s.chars().count() > maks) {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} terlalu panjang. Ringkas hingga maksimal {maks} karakter."
        )));
    }
    Ok(v)
}

/// Menyimpan isian formulir dan, bila diminta, mengganti program. Hanya pemilik berkas, hanya saat Draf.
#[utoipa::path(put, path = "/api/berkas/{id}/isian", operation_id = "isian_simpan",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyIsian, responses(
    (status = 200, body = RingkasanBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak lagi berstatus draf"),
    (status = 422, body = crate::error::BodyGalat, description = "Isian atau program tidak valid"),
))]
pub async fn simpan_isian(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyIsian>,
) -> Result<Json<RingkasanBerkas>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    // Peninjau tidak mengisi formulir atas nama mahasiswa.
    wajib_pemilik(&pengguna, &objek, "mengisi formulir pendaftaran")?;

    let minat = bersihkan(b.minat, MAKS_MINAT, "Minat")?;
    let motivasi = bersihkan(b.motivasi, MAKS_MOTIVASI, "Motivasi")?;
    let program_baru = match b.program_id {
        Some(p) => Some((p, program_dibuka(&status, p).await?)),
        None => None,
    };

    let mut tx = status.db.begin().await?;
    let berkas = sqlx::query!(
        r#"SELECT status::text AS "status!", periode_id, program_id FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if berkas.status != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Berkas sudah diajukan sehingga isiannya tidak bisa diubah. Bila perlu revisi, tunggu berkas dikembalikan ke Anda.".into(),
        ));
    }
    let mut program_diganti = false;
    if let Some((program_id, program)) = program_baru {
        if program.periode_id != berkas.periode_id {
            return Err(GalatApi::DataTidakValid(
                "Program itu berada di periode lain. Pilih program pada periode berkas Anda."
                    .into(),
            ));
        }
        if berkas.program_id != Some(program_id) {
            sqlx::query!(
                "UPDATE berkas_immersion SET program_id = $2 WHERE id = $1",
                id,
                program_id
            )
            .execute(&mut *tx)
            .await?;
            program_diganti = true;
        }
    }

    let mut isi = serde_json::Map::new();
    if let Some(v) = minat {
        isi.insert("minat".into(), Value::String(v));
    }
    if let Some(v) = motivasi {
        isi.insert("motivasi".into(), Value::String(v));
    }
    let isi_json = Value::Object(isi);
    sqlx::query!(
        "INSERT INTO isian_berkas (berkas_id, isi, diperbarui_oleh) VALUES ($1, $2, $3)
         ON CONFLICT (berkas_id) DO UPDATE
            SET isi = EXCLUDED.isi, diperbarui_pada = now(), diperbarui_oleh = EXCLUDED.diperbarui_oleh",
        id,
        isi_json,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;

    // Isi formulir tidak ditulis ke audit (data pribadi); cukup bidang mana yang terisi dan perubahan program.
    let terisi = isi_json.as_object().map(|o| o.len()).unwrap_or(0);
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "simpan_isian",
            entitas: "berkas_immersion",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "bidang_terisi": terisi, "program_diganti": program_diganti }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ringkasan(&status, &pengguna, id).await?))
}
