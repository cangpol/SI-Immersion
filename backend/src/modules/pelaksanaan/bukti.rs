//! Bukti kegiatan logbook. Aturan unggah sama dengan dokumen berkas (jenis dari isi, maksimal 5 MB, nama objek acak,
//! hash tersimpan, unduh lewat tautan bertanda tangan 5 menit setelah cek akses); pemeriksaan isinya dipakai ulang
//! dari `berkas::dokumen`, tidak ditulis dua kali.

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::IntoParams;

use super::logbook::{muat_logbook_dan_objek, peran_pelaku, wajib_baca, BuktiLogbook};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::berkas::{
        dokumen::{jenis_dari_isi, nama_tampil, nama_unduh, TautanUnduh, DETIK_TAUTAN, MAKS_BYTE},
        pendaftaran::wajib_pemilik,
    },
};

/// Bukti paling banyak per logbook.
pub const MAKS_BUKTI: i64 = 5;
const UNGGAH_PER_MENIT: u32 = 20;

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/pelaksanaan/logbook/{id}/bukti", post(unggah))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterBukti {
    /// Nama berkas asli untuk ditampilkan (opsional).
    pub nama: Option<String>,
}

/// Mengunggah bukti kegiatan sebagai isi mentah permintaan. Hanya mahasiswa pemilik, hanya selagi logbook draf.
#[utoipa::path(post, path = "/api/pelaksanaan/logbook/{id}/bukti", operation_id = "logbook_bukti_unggah",
    params(("id" = Uuid, Path, description = "ID logbook"), ParameterBukti),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses(
    (status = 201, body = BuktiLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Logbook tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Logbook sudah diajukan atau bukti sudah penuh"),
    (status = 413, body = crate::error::BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = crate::error::BodyGalat, description = "Isi berkas tidak valid"),
    (status = 503, body = crate::error::BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unggah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    Query(q): Query<ParameterBukti>,
    isi: Bytes,
) -> Result<(StatusCode, Json<BuktiLogbook>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("unggah bukti ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let (berkas_id, _, objek) = muat_logbook_dan_objek(&status.db, id).await?;
    wajib_pemilik(&pengguna, &objek, "mengunggah bukti logbook")?;
    if isi.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Berkas kosong. Pilih berkas PDF, PNG, atau JPEG yang berisi lalu unggah lagi.".into(),
        ));
    }
    if isi.len() > MAKS_BYTE {
        return Err(GalatApi::IsiTerlaluBesar);
    }
    let Some((jenis_isi, ekstensi)) = jenis_dari_isi(&isi) else {
        return Err(GalatApi::DataTidakValid(
            "Jenis berkas tidak didukung. Unggah berkas PDF, PNG, atau JPEG (maksimal 5 MB)."
                .into(),
        ));
    };
    let nama_asli = nama_tampil(q.nama.as_deref(), &format!("bukti.{ekstensi}"));
    let sha = Sha256::digest(&isi).to_vec();
    let ukuran = i32::try_from(isi.len()).map_err(|_| GalatApi::IsiTerlaluBesar)?;

    let mut tx = status.db.begin().await?;
    let st = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM logbook WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if st != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Logbook ini sudah diajukan sehingga buktinya tidak bisa diubah. Bila perlu revisi, tunggu logbook dikembalikan kepada Anda.".into(),
        ));
    }
    let jumlah = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM logbook_bukti WHERE logbook_id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if jumlah >= MAKS_BUKTI {
        return Err(GalatApi::Konflik(format!(
            "Bukti sudah mencapai batas {MAKS_BUKTI} berkas per logbook. Hapus bukti yang tidak diperlukan lalu unggah lagi."
        )));
    }
    let kunci = format!("logbook/{berkas_id}/{}", Uuid::new_v4());
    let bukti_id = sqlx::query_scalar!(
        "INSERT INTO logbook_bukti (logbook_id, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        id,
        kunci,
        nama_asli,
        jenis_isi,
        ukuran,
        sha,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unggah_bukti_logbook",
            entitas: "logbook_bukti",
            entitas_id: Some(bukti_id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "logbook_id": id, "jenis_isi": jenis_isi, "ukuran_byte": ukuran }),
            ),
            alasan: None,
        },
    )
    .await?;
    // Tulis ke penyimpanan SEBELUM commit: bila gagal, baris metadata ikut batal dan tidak ada bukti "hantu".
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &nama_unduh(&nama_asli))
        .await
    {
        tracing::error!(error = %e, "gagal menulis bukti logbook ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await;
        return Err(e.into());
    }
    Ok((
        StatusCode::CREATED,
        Json(BuktiLogbook {
            id: bukti_id,
            nama_asli,
            jenis_isi: jenis_isi.to_string(),
            ukuran_byte: ukuran,
        }),
    ))
}

/// Memberi tautan unduh bertanda tangan (5 menit) setelah cakupan ke logbooknya diperiksa. Pembukaan dicatat di audit.
#[utoipa::path(get, path = "/api/pelaksanaan/bukti/{id}/unduh", operation_id = "logbook_bukti_unduh",
    params(("id" = Uuid, Path, description = "ID bukti")), responses(
    (status = 200, body = TautanUnduh),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Bukti tidak ada"),
    (status = 503, body = crate::error::BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unduh(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<TautanUnduh>, GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        return Err(GalatApi::LayananTidakTersedia);
    };
    let b = sqlx::query!(
        "SELECT l.berkas_id, b.kunci_objek, b.nama_asli FROM logbook_bukti b JOIN logbook l ON l.id = b.logbook_id WHERE b.id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Bukti tidak ditemukan. Muat ulang halaman logbooknya.".into()))?;
    let objek = muat_objek_berkas(&status.db, b.berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let url = simpanan
        .url_unduh(&b.kunci_objek, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan unduh bukti");
            GalatApi::LayananTidakTersedia
        })?;
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unduh_bukti_logbook",
            entitas: "logbook_bukti",
            entitas_id: Some(id),
            peran: peran_pelaku(&pengguna, &objek),
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(TautanUnduh {
        url,
        berlaku_detik: DETIK_TAUTAN,
        nama: b.nama_asli,
    }))
}

/// Menghapus bukti. Hanya mahasiswa pemilik, hanya selagi logbook draf.
#[utoipa::path(delete, path = "/api/pelaksanaan/bukti/{id}", operation_id = "logbook_bukti_hapus",
    params(("id" = Uuid, Path, description = "ID bukti")), responses(
    (status = 204, description = "Bukti dihapus"),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Bukti tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Logbook sudah diajukan"),
))]
pub async fn hapus(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, GalatApi> {
    let b = sqlx::query!(
        "SELECT logbook_id, kunci_objek FROM logbook_bukti WHERE id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Bukti tidak ditemukan. Muat ulang halaman logbooknya.".into())
    })?;
    let (_, _, objek) = muat_logbook_dan_objek(&status.db, b.logbook_id).await?;
    wajib_pemilik(&pengguna, &objek, "menghapus bukti logbook")?;
    let mut tx = status.db.begin().await?;
    let st = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM logbook WHERE id = $1 FOR UPDATE"#,
        b.logbook_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if st != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Logbook ini sudah diajukan sehingga buktinya tidak bisa dihapus. Tunggu sampai logbook dikembalikan kepada Anda.".into(),
        ));
    }
    sqlx::query!("DELETE FROM logbook_bukti WHERE id = $1", id)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "hapus_bukti_logbook",
            entitas: "logbook_bukti",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: Some(json!({ "logbook_id": b.logbook_id })),
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    // Objek di penyimpanan dihapus setelah commit; kegagalannya hanya meninggalkan objek yatim, bukan data salah.
    if let Some(simpanan) = status.penyimpanan.clone() {
        if let Err(e) = simpanan.hapus(&b.kunci_objek).await {
            tracing::warn!(error = %e, "objek bukti logbook tidak terhapus dari penyimpanan");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
