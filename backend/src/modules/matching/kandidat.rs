//! Kandidat: Staf Biro mengirim shortlist (berkas Matching → lowongan), PIC Mitra pemilik lowongan menerima atau
//! menolak. Penerimaan memindahkan berkas ke `diterima_mitra` lewat `workflow::jalankan_aksi_dalam` dalam transaksi
//! yang sama dengan perubahan kandidat. PIC Mitra tidak pernah melihat IPK, SKS, atau nilai mahasiswa.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection};
use utoipa::ToSchema;

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::{
        berkas::detail::isian_dari_json,
        mitra::transisi::{self, cari, Perpindahan, KANDIDAT},
    },
    workflow::{self, aksi::Aksi, Pemicu},
};

const PERAN_BIRO: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
const MAKS_ALASAN: usize = 1000;
/// Satu-satunya jenis dokumen yang boleh dibuka PIC Mitra, dan hanya milik kandidat shortlist mitranya.
pub const JENIS_DOKUMEN_KANDIDAT: [&str; 2] = ["cv", "portofolio"];

/// Mitra-mitra yang dipegang pengguna sebagai PIC.
pub fn mitra_pic(p: &Pengguna) -> Vec<Uuid> {
    p.peran
        .iter()
        .filter_map(|x| match (&x.peran, &x.cakupan) {
            (Peran::PicMitra, Cakupan::Mitra(id)) => Some(*id),
            _ => None,
        })
        .collect()
}

#[derive(Serialize, ToSchema)]
pub struct KandidatBiro {
    pub id: Uuid,
    pub lowongan_id: Uuid,
    pub lowongan: String,
    pub mitra: String,
    /// diajukan, diterima, ditolak, atau ditarik.
    pub status: String,
    /// Alasan penolakan atau penarikan.
    pub alasan: Option<String>,
    pub diajukan_pada: String,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarKandidatBerkas {
    pub berkas_id: Uuid,
    pub kandidat: Vec<KandidatBiro>,
}

async fn kandidat_berkas(
    db: impl sqlx::PgExecutor<'_>,
    berkas_id: Uuid,
) -> Result<Vec<KandidatBiro>, sqlx::Error> {
    sqlx::query_as!(
        KandidatBiro,
        r#"SELECT k.id, k.lowongan_id, l.judul AS lowongan, m.nama AS mitra, k.status::text AS "status!", k.alasan,
                  to_char(k.dibuat_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diajukan_pada!"
           FROM kandidat k
           JOIN lowongan l ON l.id = k.lowongan_id
           JOIN mitra m ON m.id = l.mitra_id
           WHERE k.berkas_id = $1
           ORDER BY k.dibuat_pada, k.id"#,
        berkas_id
    )
    .fetch_all(db)
    .await
}

/// Kandidat (shortlist) sebuah berkas Matching beserta keputusan mitra. Hanya Staf dan Kepala Biro.
#[utoipa::path(get, path = "/api/matching/berkas/{id}/kandidat", operation_id = "kandidat_per_berkas",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DaftarKandidatBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn per_berkas(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DaftarKandidatBerkas>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BIRO)?;
    let ada = sqlx::query_scalar!("SELECT id FROM berkas_immersion WHERE id = $1", id)
        .fetch_optional(&status.db)
        .await?;
    if ada.is_none() {
        return Err(GalatApi::TidakDitemukan(
            "Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into(),
        ));
    }
    Ok(Json(DaftarKandidatBerkas {
        berkas_id: id,
        kandidat: kandidat_berkas(&status.db, id).await?,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyShortlist {
    /// Lowongan tujuan shortlist. Minimal satu, tanpa pengulangan.
    pub lowongan_ids: Vec<Uuid>,
}

/// Mengirim berkas Matching ke satu atau lebih lowongan sebagai kandidat. Lowongan yang sudah punya kandidat
/// berlaku untuk berkas ini dilewati (tidak digandakan). PIC mitra terkait diberi tahu. Hanya Staf dan Kepala Biro.
#[utoipa::path(post, path = "/api/matching/berkas/{id}/kandidat", operation_id = "kandidat_shortlist",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyShortlist, responses(
    (status = 200, body = DaftarKandidatBerkas),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak berstatus Matching"),
    (status = 422, body = crate::error::BodyGalat, description = "Daftar atau lowongan tidak valid"),
))]
pub async fn shortlist(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyShortlist>,
) -> Result<Json<DaftarKandidatBerkas>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BIRO)?;
    if b.lowongan_ids.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Pilih minimal satu lowongan untuk shortlist.".into(),
        ));
    }
    for (i, l) in b.lowongan_ids.iter().enumerate() {
        if b.lowongan_ids[..i].contains(l) {
            return Err(GalatApi::DataTidakValid(
                "Satu lowongan hanya boleh dipilih sekali. Hapus yang ganda lalu kirim lagi."
                    .into(),
            ));
        }
    }
    let peran = peran_pemakai(&pengguna, PERAN_BIRO);

    let mut tx = status.db.begin().await?;
    let berkas = sqlx::query!(
        r#"SELECT status::text AS "status!", program_id FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into()))?;
    if berkas.status != "matching" {
        return Err(GalatApi::UrutanTidakSah(
            "Shortlist hanya dapat dikirim untuk berkas berstatus Matching. Muat ulang daftar untuk melihat berkas yang menunggu.".into(),
        ));
    }
    let Some(program) = berkas.program_id else {
        return Err(GalatApi::DataTidakValid(
            "Berkas belum memiliki program (skema), sehingga belum ada lowongan yang dapat dipilih.".into(),
        ));
    };
    let sah = sqlx::query!(
        "SELECT l.id, l.judul, l.mitra_id FROM lowongan l JOIN mitra m ON m.id = l.mitra_id
         WHERE l.id = ANY($1) AND l.program_id = $2 AND l.status = 'dipublikasikan' AND m.status = 'aktif'",
        &b.lowongan_ids,
        program
    )
    .fetch_all(&mut *tx)
    .await?;
    if sah.len() != b.lowongan_ids.len() {
        return Err(GalatApi::DataTidakValid(
            "Ada lowongan yang tidak dapat dipilih: belum dipublikasikan, sudah penuh atau ditutup, atau bukan untuk program (skema) berkas ini. Muat ulang rekomendasi lalu pilih dari lowongan yang tersedia.".into(),
        ));
    }

    for lowongan_id in &b.lowongan_ids {
        let Some(l) = sah.iter().find(|l| l.id == *lowongan_id) else {
            continue;
        };
        let sudah = sqlx::query_scalar!(
            "SELECT id FROM kandidat WHERE berkas_id = $1 AND lowongan_id = $2 AND status IN ('diajukan', 'diterima')",
            id,
            l.id
        )
        .fetch_optional(&mut *tx)
        .await?;
        if sudah.is_some() {
            continue;
        }
        let kandidat_id = sqlx::query_scalar!(
            "INSERT INTO kandidat (berkas_id, lowongan_id, program_id, diajukan_oleh) VALUES ($1, $2, $3, $4) RETURNING id",
            id,
            l.id,
            program,
            pengguna.id
        )
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
             VALUES ('kandidat', $1, NULL, 'diajukan', 'shortlist', $2, $3::text::peran)",
            kandidat_id,
            pengguna.id,
            peran.map(Peran::sebagai_str)
        )
        .execute(&mut *tx)
        .await?;
        audit::catat(
            &mut tx,
            &konteks,
            Entri {
                aksi: "shortlist",
                entitas: "kandidat",
                entitas_id: Some(kandidat_id),
                peran,
                nilai_lama: None,
                nilai_baru: Some(json!({ "berkas_id": id, "lowongan_id": l.id })),
                alasan: None,
            },
        )
        .await?;
        sqlx::query!(
            "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan)
             SELECT 'kandidat_baru', $1, pp.pengguna_id, $2
             FROM peran_pengguna pp
             WHERE pp.peran = 'pic_mitra' AND pp.mitra_id = $3
               AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())",
            id,
            format!(
                "Ada kandidat baru untuk lowongan \"{}\" yang menunggu keputusan Anda. Buka Matching untuk menerima atau menolak.",
                l.judul
            ),
            l.mitra_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(DaftarKandidatBerkas {
        berkas_id: id,
        kandidat: kandidat_berkas(&status.db, id).await?,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct DokumenKandidat {
    pub id: Uuid,
    /// `cv` atau `portofolio`.
    pub jenis: String,
    pub nama: String,
}

/// Kandidat sebagaimana dilihat PIC Mitra. Sengaja TANPA IPK, SKS, nilai, dan NIM.
#[derive(Serialize, ToSchema)]
pub struct KandidatMitra {
    pub id: Uuid,
    pub lowongan_id: Uuid,
    pub lowongan: String,
    pub status: String,
    pub alasan: Option<String>,
    pub mahasiswa: String,
    pub prodi: String,
    pub minat: Option<String>,
    pub motivasi: Option<String>,
    /// CV dan portofolio terbaru; hanya untuk kandidat yang masih diajukan atau diterima.
    pub dokumen: Vec<DokumenKandidat>,
    pub diajukan_pada: String,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarKandidatMitra {
    pub kandidat: Vec<KandidatMitra>,
}

/// Kandidat untuk lowongan mitra Anda; yang menunggu keputusan tampil lebih dulu. Hanya PIC Mitra.
#[utoipa::path(get, path = "/api/matching/kandidat", operation_id = "kandidat_untuk_mitra", responses(
    (status = 200, body = DaftarKandidatMitra),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC Mitra"),
))]
pub async fn untuk_mitra(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<DaftarKandidatMitra>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::PicMitra])?;
    let mitra = mitra_pic(&pengguna);
    let baris = sqlx::query!(
        r#"SELECT k.id, k.berkas_id, k.lowongan_id, l.judul AS lowongan, k.status::text AS "status!", k.alasan,
                  ms.nama AS mahasiswa, pr.nama AS prodi,
                  to_char(k.dibuat_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diajukan_pada!"
           FROM kandidat k
           JOIN lowongan l ON l.id = k.lowongan_id
           JOIN berkas_immersion b ON b.id = k.berkas_id
           JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = ms.prodi_id
           WHERE l.mitra_id = ANY($1)
           ORDER BY (k.status <> 'diajukan'), k.dibuat_pada DESC, k.id
           LIMIT 200"#,
        &mitra
    )
    .fetch_all(&status.db)
    .await?;

    let berkas_ids: Vec<Uuid> = baris.iter().map(|r| r.berkas_id).collect();
    let isian = sqlx::query!(
        "SELECT berkas_id, isi FROM isian_berkas WHERE berkas_id = ANY($1)",
        &berkas_ids
    )
    .fetch_all(&status.db)
    .await?;
    let jenis: Vec<String> = JENIS_DOKUMEN_KANDIDAT
        .iter()
        .map(|s| s.to_string())
        .collect();
    let dokumen = sqlx::query!(
        "SELECT DISTINCT ON (berkas_id, jenis) id, berkas_id, jenis, nama_asli
         FROM dokumen_berkas WHERE berkas_id = ANY($1) AND jenis = ANY($2)
         ORDER BY berkas_id, jenis, versi DESC",
        &berkas_ids,
        &jenis
    )
    .fetch_all(&status.db)
    .await?;

    let kandidat = baris
        .into_iter()
        .map(|r| {
            let isi = isian
                .iter()
                .find(|i| i.berkas_id == r.berkas_id)
                .map(|i| isian_dari_json(&i.isi))
                .unwrap_or_default();
            let masih_berlaku = matches!(r.status.as_str(), "diajukan" | "diterima");
            let dokumen = if masih_berlaku {
                dokumen
                    .iter()
                    .filter(|d| d.berkas_id == r.berkas_id)
                    .map(|d| DokumenKandidat {
                        id: d.id,
                        jenis: d.jenis.clone(),
                        nama: d.nama_asli.clone(),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            KandidatMitra {
                id: r.id,
                lowongan_id: r.lowongan_id,
                lowongan: r.lowongan,
                status: r.status,
                alasan: r.alasan,
                mahasiswa: r.mahasiswa,
                prodi: r.prodi,
                minat: isi.minat,
                motivasi: isi.motivasi,
                dokumen,
                diajukan_pada: r.diajukan_pada,
            }
        })
        .collect();
    Ok(Json(DaftarKandidatMitra { kandidat }))
}

#[derive(Deserialize, ToSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AksiKandidat {
    Terima,
    Tolak,
}

impl AksiKandidat {
    fn nama(self) -> &'static str {
        match self {
            Self::Terima => "terima",
            Self::Tolak => "tolak",
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiKandidat {
    pub aksi: AksiKandidat,
    /// Wajib untuk `tolak`; opsional untuk `terima`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilKandidat {
    pub kandidat_id: Uuid,
    pub status: String,
    /// Status berkas sesudah aksi (`diterima_mitra` bila diterima; tetap `matching` bila ditolak).
    pub status_berkas: String,
}

async fn tarik_lainnya(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    berkas_id: Uuid,
    kecuali: Uuid,
) -> Result<(), GalatApi> {
    let lain = sqlx::query_scalar!(
        "SELECT id FROM kandidat WHERE berkas_id = $1 AND status = 'diajukan' AND id <> $2 ORDER BY id FOR UPDATE",
        berkas_id,
        kecuali
    )
    .fetch_all(&mut *tx)
    .await?;
    let alasan = "Mahasiswa sudah diterima di lowongan lain.";
    for id in lain {
        sqlx::query!(
            "UPDATE kandidat SET status = 'ditarik', alasan = $2, diputuskan_pada = now() WHERE id = $1",
            id,
            alasan
        )
        .execute(&mut *tx)
        .await?;
        let t = cari(KANDIDAT, "diajukan", "tarik").ok_or(GalatApi::Internal)?;
        transisi::catat(
            tx,
            konteks,
            Perpindahan {
                entitas: "kandidat",
                id,
                dari: "diajukan",
                ke: t.ke,
                aksi: t.aksi,
                pelaku_id: None,
                peran: None,
                alasan: Some(alasan),
            },
        )
        .await?;
    }
    Ok(())
}

/// Keputusan PIC Mitra atas satu kandidat. Menerima memindahkan berkas ke Diterima Mitra dan menarik kandidat
/// lain pada berkas yang sama, semuanya dalam satu transaksi. Menolak wajib beralasan dan berkas tetap Matching.
#[utoipa::path(post, path = "/api/kandidat/{id}/aksi", operation_id = "kandidat_aksi",
    params(("id" = Uuid, Path, description = "ID kandidat")), request_body = BodyAksiKandidat, responses(
    (status = 200, body = HasilKandidat),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra pemilik lowongan"),
    (status = 404, body = crate::error::BodyGalat, description = "Kandidat tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Kandidat sudah diputuskan atau berkas bukan Matching"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan tidak valid"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiKandidat>,
) -> Result<Json<HasilKandidat>, GalatApi> {
    let awal = sqlx::query!(
        "SELECT k.berkas_id, l.mitra_id FROM kandidat k JOIN lowongan l ON l.id = k.lowongan_id WHERE k.id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Kandidat tidak ditemukan. Muat ulang daftar kandidat.".into()))?;
    if !mitra_pic(&pengguna).contains(&awal.mitra_id) {
        return Err(GalatApi::Dilarang(
            "Hanya PIC dari mitra pemilik lowongan ini yang dapat memutuskan kandidatnya. Tidak ada input atas nama.".into(),
        ));
    }

    // Kunci berkas lebih dulu, baru kandidat: urutan yang sama di semua jalur mencegah kebuntuan.
    let mut tx = status.db.begin().await?;
    let berkas_status = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        awal.berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let sekarang = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM kandidat WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if sekarang != "diajukan" {
        return Err(GalatApi::UrutanTidakSah(
            "Kandidat ini sudah diputuskan atau ditarik. Muat ulang daftar kandidat.".into(),
        ));
    }
    if berkas_status != "matching" {
        return Err(GalatApi::UrutanTidakSah(
            "Berkas mahasiswa ini tidak lagi berstatus Matching. Muat ulang daftar kandidat."
                .into(),
        ));
    }
    let alasan = b.alasan.as_deref().map(str::trim).filter(|a| !a.is_empty());
    if b.aksi == AksiKandidat::Tolak && alasan.is_none() {
        return Err(GalatApi::DataTidakValid(
            "Alasan wajib diisi saat menolak kandidat. Tulis alasan singkat agar Biro Immersion dapat mencari kandidat lain.".into(),
        ));
    }
    if alasan.is_some_and(|a| a.chars().count() > MAKS_ALASAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan terlalu panjang. Ringkas hingga maksimal {MAKS_ALASAN} karakter."
        )));
    }

    let t = cari(KANDIDAT, "diajukan", b.aksi.nama()).ok_or(GalatApi::Internal)?;
    sqlx::query!(
        "UPDATE kandidat SET status = $2::text::status_kandidat, alasan = $3, diputuskan_oleh = $4, diputuskan_pada = now()
         WHERE id = $1 AND status = 'diajukan'",
        id,
        t.ke,
        alasan,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    transisi::catat(
        &mut tx,
        &konteks,
        Perpindahan {
            entitas: "kandidat",
            id,
            dari: "diajukan",
            ke: t.ke,
            aksi: t.aksi,
            pelaku_id: Some(pengguna.id),
            peran: t.peran,
            alasan,
        },
    )
    .await?;

    let status_berkas = if b.aksi == AksiKandidat::Terima {
        tarik_lainnya(&mut tx, &konteks, awal.berkas_id, id).await?;
        let hasil = workflow::jalankan_aksi_dalam(
            &mut tx,
            &konteks,
            Pemicu::Modul(&pengguna),
            awal.berkas_id,
            Aksi::TerimaKandidat,
            None,
        )
        .await?;
        hasil.ke.sebagai_str().to_string()
    } else {
        berkas_status
    };
    tx.commit().await?;
    Ok(Json(HasilKandidat {
        kandidat_id: id,
        status: t.ke.to_string(),
        status_berkas,
    }))
}
