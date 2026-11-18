//! Unggah dan unduh dokumen Berkas (M4). Aturan unggah: jenis dari ISI berkas (magic bytes), bukan dari klien;
//! maksimal 5 MB; nama objek acak; hash SHA-256 disimpan; unduh hanya lewat tautan bertanda tangan 5 menit
//! SETELAH hak akses diperiksa. Hanya mahasiswa pemilik yang mengunggah, hanya saat Draf, hanya jenis dokumen
//! yang diminta Aturan Skema program berkas. Verifikasi kelengkapan dilakukan Staf Biro lewat aksi berkas.

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use super::pendaftaran::wajib_pemilik;
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::cakupan::peran_boleh_lihat_berkas,
    auth::{muat_objek_berkas, wajib_dalam_cakupan, Pengguna},
    error::GalatApi,
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
};

pub const MAKS_BYTE: usize = 5 * 1024 * 1024;
/// Masa berlaku tautan unduh.
pub const DETIK_TAUTAN: u64 = 300;
/// Batas unggah per IP per menit (lebih ketat daripada batas umum).
const UNGGAH_PER_MENIT: u32 = 20;

/// Tautan unduh dan unggah dipisah: unggah punya batas ukuran dan laju sendiri.
pub fn rute() -> Router<Status> {
    Router::new().route("/api/dokumen/{id}/unduh", get(unduh))
}

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/berkas/{id}/dokumen", post(unggah))
        // Pemeriksa bawaan axum (2 MB) dimatikan; batas 5 MB dipasang eksplisit di bawah.
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

/// Jenis berkas dari isinya. Hanya PDF, PNG, dan JPEG.
pub(crate) fn jenis_dari_isi(isi: &[u8]) -> Option<(&'static str, &'static str)> {
    if isi.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else if isi.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if isi.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else {
        None
    }
}

/// Nama untuk ditampilkan: tanpa path dan karakter kontrol, paling banyak 150 karakter.
pub(crate) fn nama_tampil(mentah: Option<&str>, bawaan: &str) -> String {
    let nama: String = mentah
        .and_then(|n| n.rsplit(['/', '\\']).next())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(150)
        .collect();
    let nama = nama.trim();
    if nama.is_empty() {
        bawaan.to_string()
    } else {
        nama.to_string()
    }
}

/// Nama untuk header unduhan: hanya ASCII aman.
pub(crate) fn nama_unduh(nama: &str) -> String {
    nama.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterUnggah {
    /// Jenis dokumen menurut Aturan Skema, mis. `cv`.
    pub jenis: String,
    /// Nama berkas asli untuk ditampilkan (opsional).
    pub nama: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct DokumenBerkas {
    pub id: Uuid,
    pub jenis: String,
    pub versi: i32,
    pub nama_asli: String,
    pub jenis_isi: String,
    pub ukuran_byte: i32,
    pub status_verifikasi: String,
}

/// Mengunggah dokumen sebagai isi mentah permintaan (bukan multipart). Mengunggah jenis yang sama lagi
/// membuat versi baru; versi lama tetap tersimpan. Hanya pemilik berkas, hanya saat Draf.
#[utoipa::path(post, path = "/api/berkas/{id}/dokumen", operation_id = "dokumen_unggah",
    params(("id" = Uuid, Path, description = "ID berkas"), ParameterUnggah),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses(
    (status = 201, body = DokumenBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak lagi berstatus draf"),
    (status = 413, body = crate::error::BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = crate::error::BodyGalat, description = "Jenis dokumen atau isi berkas tidak valid"),
    (status = 503, body = crate::error::BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unggah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    Query(q): Query<ParameterUnggah>,
    isi: Bytes,
) -> Result<(StatusCode, Json<DokumenBerkas>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("unggah ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    wajib_pemilik(&pengguna, &objek, "mengunggah dokumen")?;

    if isi.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Berkas kosong. Pilih berkas PDF, PNG, atau JPEG yang berisi lalu unggah lagi.".into(),
        ));
    }
    if isi.len() > MAKS_BYTE {
        return Err(GalatApi::IsiTerlaluBesar);
    }
    // Jenis ditentukan dari isi; header Content-Type dan ekstensi dari klien tidak dipercaya.
    let Some((jenis_isi, ekstensi)) = jenis_dari_isi(&isi) else {
        return Err(GalatApi::DataTidakValid(
            "Jenis berkas tidak didukung. Unggah berkas PDF, PNG, atau JPEG (maksimal 5 MB)."
                .into(),
        ));
    };
    let nama_asli = nama_tampil(q.nama.as_deref(), &format!("{}.{ekstensi}", q.jenis));
    let sha = Sha256::digest(&isi).to_vec();
    let ukuran = i32::try_from(isi.len()).map_err(|_| GalatApi::IsiTerlaluBesar)?;

    let mut tx = status.db.begin().await?;
    let berkas = sqlx::query!(
        r#"SELECT status::text AS "status!", program_id FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if berkas.status != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Berkas sudah diajukan sehingga dokumennya tidak bisa diubah. Bila perlu revisi, tunggu berkas dikembalikan ke Anda.".into(),
        ));
    }
    let Some(program_id) = berkas.program_id else {
        return Err(GalatApi::DataTidakValid(
            "Pilih program (skema) dulu sebelum mengunggah dokumen.".into(),
        ));
    };
    let wajib: Vec<String> = serde_json::from_value(
        sqlx::query_scalar!(
            "SELECT a.dokumen_wajib FROM program p JOIN aturan_skema a ON a.id = p.aturan_skema_id WHERE p.id = $1",
            program_id
        )
        .fetch_one(&mut *tx)
        .await?,
    )
    .unwrap_or_default();
    if !wajib.contains(&q.jenis) {
        return Err(GalatApi::DataTidakValid(format!(
            "Jenis dokumen \"{}\" tidak diminta untuk program ini. Jenis yang diminta: {}.",
            q.jenis,
            if wajib.is_empty() {
                "tidak ada".to_string()
            } else {
                wajib.join(", ")
            }
        )));
    }

    let versi = sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(versi), 0) + 1 AS "versi!" FROM dokumen_berkas WHERE berkas_id = $1 AND jenis = $2"#,
        id,
        q.jenis
    )
    .fetch_one(&mut *tx)
    .await?;
    let kunci = format!("berkas/{id}/{}", Uuid::new_v4());
    let dokumen_id = sqlx::query_scalar!(
        "INSERT INTO dokumen_berkas (berkas_id, jenis, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, versi, diunggah_oleh)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        id,
        q.jenis,
        kunci,
        nama_asli,
        jenis_isi,
        ukuran,
        sha,
        versi,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unggah_dokumen",
            entitas: "dokumen_berkas",
            entitas_id: Some(dokumen_id),
            peran: Some(crate::auth::Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "berkas_id": id, "jenis": q.jenis, "versi": versi,
                "jenis_isi": jenis_isi, "ukuran_byte": ukuran
            })),
            alasan: None,
        },
    )
    .await?;

    // Tulis ke penyimpanan SEBELUM commit: bila gagal, baris metadata ikut batal dan tidak ada dokumen "hantu".
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &nama_unduh(&nama_asli))
        .await
    {
        tracing::error!(error = %e, "gagal menulis dokumen ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await; // jangan tinggalkan objek yatim
        return Err(e.into());
    }

    Ok((
        StatusCode::CREATED,
        Json(DokumenBerkas {
            id: dokumen_id,
            jenis: q.jenis,
            versi,
            nama_asli,
            jenis_isi: jenis_isi.to_string(),
            ukuran_byte: ukuran,
            status_verifikasi: "menunggu".into(),
        }),
    ))
}

#[derive(Serialize, ToSchema)]
pub struct TautanUnduh {
    /// Tautan bertanda tangan; hanya berlaku sebentar dan tidak perlu disimpan.
    pub url: String,
    pub berlaku_detik: u64,
    pub nama: String,
}

/// Memberi tautan unduh bertanda tangan (berlaku 5 menit) setelah hak akses ke berkasnya diperiksa.
#[utoipa::path(get, path = "/api/dokumen/{id}/unduh", operation_id = "dokumen_unduh",
    params(("id" = Uuid, Path, description = "ID dokumen")), responses(
    (status = 200, body = TautanUnduh),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Dokumen tidak ada"),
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
    let d = sqlx::query!(
        "SELECT berkas_id, kunci_objek, nama_asli, jenis FROM dokumen_berkas WHERE id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Dokumen tidak ditemukan. Muat ulang halaman berkasnya.".into())
    })?;
    // Jalur sempit PIC Mitra: hanya CV dan portofolio kandidat shortlist mitranya sendiri.
    let mitra = crate::modules::matching::kandidat::mitra_pic(&pengguna);
    let sebagai_pic = !mitra.is_empty()
        && crate::modules::matching::kandidat::JENIS_DOKUMEN_KANDIDAT.contains(&d.jenis.as_str())
        && sqlx::query_scalar!(
            "SELECT k.id FROM kandidat k JOIN lowongan l ON l.id = k.lowongan_id
             WHERE k.berkas_id = $1 AND k.status IN ('diajukan', 'diterima') AND l.mitra_id = ANY($2) LIMIT 1",
            d.berkas_id,
            &mitra
        )
        .fetch_optional(&status.db)
        .await?
        .is_some();
    let objek = muat_objek_berkas(&status.db, d.berkas_id).await?;
    if !sebagai_pic {
        wajib_dalam_cakupan(&pengguna, &objek)?;
        if !super::detail::boleh_lihat_data_pendaftaran(&pengguna) {
            return Err(GalatApi::Dilarang(
                "Peran Anda tidak memiliki izin melihat dokumen pendaftaran mahasiswa.".into(),
            ));
        }
    }
    let url = simpanan
        .url_unduh(&d.kunci_objek, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan unduh");
            GalatApi::LayananTidakTersedia
        })?;

    // Akses ke data pribadi dicatat (UU PDP): siapa membuka dokumen mana, dengan peran apa.
    let peran = if sebagai_pic {
        Some(crate::auth::Peran::PicMitra)
    } else {
        pengguna
            .peran
            .iter()
            .find(|p| peran_boleh_lihat_berkas(pengguna.id, p, &objek))
            .map(|p| p.peran)
    };
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unduh_dokumen",
            entitas: "dokumen_berkas",
            entitas_id: Some(id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(Value::Object(
                [("jenis".to_string(), json!(d.jenis))]
                    .into_iter()
                    .collect(),
            )),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(TautanUnduh {
        url,
        berlaku_detik: DETIK_TAUTAN,
        nama: d.nama_asli,
    }))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn jenis_dikenali_dari_isi_bukan_dari_nama() {
        assert_eq!(
            jenis_dari_isi(b"%PDF-1.7 ..."),
            Some(("application/pdf", "pdf"))
        );
        assert_eq!(
            jenis_dari_isi(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]),
            Some(("image/png", "png"))
        );
        assert_eq!(
            jenis_dari_isi(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(("image/jpeg", "jpg"))
        );
        assert_eq!(jenis_dari_isi(b"<html><script>"), None);
        assert_eq!(jenis_dari_isi(b"MZ\x90\x00"), None);
        assert_eq!(jenis_dari_isi(b"PK\x03\x04"), None);
        assert_eq!(jenis_dari_isi(b""), None);
    }

    #[test]
    fn nama_dibersihkan_dari_path_dan_karakter_kontrol() {
        assert_eq!(
            nama_tampil(Some("..\\..\\etc/CV Saya.pdf"), "x.pdf"),
            "CV Saya.pdf"
        );
        assert_eq!(nama_tampil(Some("a\u{0}b\n.pdf"), "x.pdf"), "ab.pdf");
        assert_eq!(nama_tampil(Some("   "), "cv.pdf"), "cv.pdf");
        assert_eq!(nama_tampil(None, "cv.pdf"), "cv.pdf");
        assert_eq!(
            nama_tampil(Some(&"a".repeat(300)), "x").chars().count(),
            150
        );
        assert_eq!(nama_unduh("CV \"Ani\" é.pdf"), "CV _Ani_ _.pdf");
    }
}
