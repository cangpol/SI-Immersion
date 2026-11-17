//! Preferensi lowongan: mahasiswa Eligible memilih paling banyak 3 lowongan dari program (skema) berkasnya.
//! Satu pintu: `PUT /api/berkas/{id}/preferensi` mengganti seluruh daftar sekaligus. Preferensi bukan keputusan:
//! penempatan tetap lewat shortlist, keputusan PIC Mitra, dan penetapan Kepala Biro.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_dalam_cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::berkas::{detail::boleh_lihat_data_pendaftaran, pendaftaran::wajib_pemilik},
};

pub const MAKS_PREFERENSI: usize = 3;

#[derive(Serialize, ToSchema)]
pub struct LowonganPilihan {
    pub id: Uuid,
    pub judul: String,
    pub mitra: String,
    pub lokasi: Option<String>,
    pub kompetensi: Option<String>,
    pub kuota: i32,
    /// Urutan preferensi mahasiswa (1 sampai 3); kosong bila tidak dipilih.
    pub urutan: Option<i16>,
}

#[derive(Serialize, ToSchema)]
pub struct PreferensiBerkas {
    /// Pemilik berkas boleh mengubah preferensi selama berkas Eligible atau Matching.
    pub boleh_ubah: bool,
    pub maks: usize,
    /// Pilihan mahasiswa, urut dari preferensi pertama.
    pub dipilih: Vec<LowonganPilihan>,
    /// Lowongan yang bisa dipilih (Dipublikasikan, program yang sama dengan berkas). Hanya diisi untuk pemilik
    /// yang boleh mengubah.
    pub tersedia: Vec<LowonganPilihan>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPreferensi {
    /// Lowongan yang dipilih, urut dari preferensi pertama. Maksimal 3, tanpa pengulangan; kosong = hapus semua.
    pub lowongan_ids: Vec<Uuid>,
}

/// Memeriksa bentuk daftar (jumlah dan pengulangan) sebelum menyentuh basis data.
pub fn periksa_daftar(ids: &[Uuid]) -> Result<(), GalatApi> {
    if ids.len() > MAKS_PREFERENSI {
        return Err(GalatApi::DataTidakValid(format!(
            "Preferensi maksimal {MAKS_PREFERENSI} lowongan. Kurangi pilihan Anda lalu simpan lagi."
        )));
    }
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) {
            return Err(GalatApi::DataTidakValid(
                "Satu lowongan hanya boleh dipilih sekali. Hapus pilihan yang ganda lalu simpan lagi.".into(),
            ));
        }
    }
    Ok(())
}

fn status_boleh(status: &str) -> bool {
    matches!(status, "eligible" | "matching")
}

async fn susun(
    status: &Status,
    pengguna: &Pengguna,
    objek: &crate::auth::ObjekBerkas,
    berkas_id: Uuid,
) -> Result<PreferensiBerkas, GalatApi> {
    let b = sqlx::query!(
        r#"SELECT status::text AS "status!", program_id FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&status.db)
    .await?;
    let pemilik = wajib_pemilik(pengguna, objek, "").is_ok();
    let boleh_ubah = pemilik && status_boleh(&b.status);

    let dipilih = sqlx::query_as!(
        LowonganPilihan,
        r#"SELECT l.id, l.judul, m.nama AS mitra, l.lokasi, l.kompetensi, l.kuota, p.urutan AS "urutan?"
           FROM preferensi p
           JOIN lowongan l ON l.id = p.lowongan_id
           JOIN mitra m ON m.id = l.mitra_id
           WHERE p.berkas_id = $1 ORDER BY p.urutan"#,
        berkas_id
    )
    .fetch_all(&status.db)
    .await?;

    let tersedia = match (boleh_ubah, b.program_id) {
        (true, Some(program)) => {
            sqlx::query_as!(
                LowonganPilihan,
                r#"SELECT l.id, l.judul, m.nama AS mitra, l.lokasi, l.kompetensi, l.kuota,
                          (SELECT p.urutan FROM preferensi p WHERE p.berkas_id = $1 AND p.lowongan_id = l.id) AS "urutan?"
                   FROM lowongan l JOIN mitra m ON m.id = l.mitra_id
                   WHERE l.program_id = $2 AND l.status = 'dipublikasikan' AND m.status = 'aktif'
                   ORDER BY m.nama, l.judul"#,
                berkas_id,
                program
            )
            .fetch_all(&status.db)
            .await?
        }
        _ => Vec::new(),
    };
    Ok(PreferensiBerkas {
        boleh_ubah,
        maks: MAKS_PREFERENSI,
        dipilih,
        tersedia,
    })
}

/// Preferensi lowongan berkas ini, dan (untuk pemilik) lowongan yang bisa dipilih.
#[utoipa::path(get, path = "/api/berkas/{id}/preferensi", operation_id = "preferensi_lihat",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = PreferensiBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Berkas di luar cakupan atau peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<PreferensiBerkas>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    if !boleh_lihat_data_pendaftaran(&pengguna) {
        return Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki izin melihat preferensi mahasiswa.".into(),
        ));
    }
    Ok(Json(susun(&status, &pengguna, &objek, id).await?))
}

/// Mengganti seluruh preferensi (maksimal 3, urut dari yang pertama). Hanya mahasiswa pemilik, hanya saat
/// berkas Eligible atau Matching; lowongan harus Dipublikasikan dan satu program dengan berkas.
#[utoipa::path(put, path = "/api/berkas/{id}/preferensi", operation_id = "preferensi_simpan",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyPreferensi, responses(
    (status = 200, body = PreferensiBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas belum Eligible atau sudah ditempatkan"),
    (status = 422, body = crate::error::BodyGalat, description = "Daftar atau lowongan tidak valid"),
))]
pub async fn simpan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyPreferensi>,
) -> Result<Json<PreferensiBerkas>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    wajib_pemilik(&pengguna, &objek, "memilih preferensi lowongan")?;
    periksa_daftar(&b.lowongan_ids)?;

    let mut tx = status.db.begin().await?;
    let berkas = sqlx::query!(
        r#"SELECT status::text AS "status!", program_id FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !status_boleh(&berkas.status) {
        return Err(GalatApi::UrutanTidakSah(
            "Preferensi hanya dapat diisi setelah berkas Eligible dan sebelum penempatan ditetapkan.".into(),
        ));
    }
    let Some(program) = berkas.program_id else {
        return Err(GalatApi::DataTidakValid(
            "Berkas belum memiliki program (skema), sehingga belum ada lowongan yang dapat dipilih.".into(),
        ));
    };

    if !b.lowongan_ids.is_empty() {
        let sah: Vec<Uuid> = sqlx::query_scalar!(
            "SELECT l.id FROM lowongan l JOIN mitra m ON m.id = l.mitra_id
             WHERE l.id = ANY($1) AND l.program_id = $2 AND l.status = 'dipublikasikan' AND m.status = 'aktif'",
            &b.lowongan_ids,
            program
        )
        .fetch_all(&mut *tx)
        .await?;
        if sah.len() != b.lowongan_ids.len() {
            return Err(GalatApi::DataTidakValid(
                "Ada lowongan yang tidak dapat dipilih: belum dipublikasikan, sudah penuh atau ditutup, atau bukan untuk program (skema) Anda. Muat ulang daftar lalu pilih dari lowongan yang tersedia.".into(),
            ));
        }
    }

    sqlx::query!("DELETE FROM preferensi WHERE berkas_id = $1", id)
        .execute(&mut *tx)
        .await?;
    for (i, lowongan) in b.lowongan_ids.iter().enumerate() {
        sqlx::query!(
            "INSERT INTO preferensi (berkas_id, lowongan_id, program_id, urutan) VALUES ($1, $2, $3, $4)",
            id,
            lowongan,
            program,
            i16::try_from(i + 1).unwrap_or(1)
        )
        .execute(&mut *tx)
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "simpan_preferensi",
            entitas: "berkas_immersion",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(json!({ "lowongan_ids": b.lowongan_ids })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(susun(&status, &pengguna, &objek, id).await?))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn daftar_maksimal_tiga_tanpa_pengulangan() {
        let (a, b, c, d) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        assert!(periksa_daftar(&[]).is_ok());
        assert!(periksa_daftar(&[a, b, c]).is_ok());
        assert!(periksa_daftar(&[a, b, c, d]).is_err());
        assert!(periksa_daftar(&[a, b, a]).is_err());
    }
}
