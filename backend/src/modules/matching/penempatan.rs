//! Penetapan penempatan. Kaprodi mencatat kesesuaian CPL atas kandidat yang diterima mitra; Kepala Biro Immersion
//! menetapkan penempatan setelah catatan itu "sesuai", kuota masih ada, dan templat LA tersedia. Penetapan membuat
//! `penempatan`, memindahkan berkas ke `ditempatkan` lewat `workflow::jalankan_aksi_dalam`, dan menandai lowongan
//! `penuh` bila kuotanya terisi, semuanya dalam satu transaksi. Tanggal dan mentor diturunkan dari periode dan
//! lowongan; Kepala Biro tidak mengisinya lagi.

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
    auth::{
        cakupan::peran_boleh_lihat_berkas, muat_objek_berkas, wajib_dalam_cakupan, wajib_peran,
        Pengguna, Peran,
    },
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::mitra::transisi::{self, cari, Perpindahan, LOWONGAN},
    workflow::{self, aksi::Aksi, Pemicu},
};

const MAKS_CATATAN: usize = 1000;
const PERAN_LIHAT: &[Peran] = &[
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

/// Lowongan kandidat yang diterima mitra: bahan penilaian kesesuaian CPL oleh Kaprodi.
#[derive(Serialize, ToSchema)]
pub struct LowonganDiterima {
    pub judul: String,
    pub mitra: String,
    pub kompetensi: Option<String>,
    pub deskripsi: Option<String>,
    pub lokasi: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CatatanCpl {
    /// Lowongan kandidat yang diterima; kosong bila belum ada kandidat yang diterima.
    pub lowongan: Option<LowonganDiterima>,
    /// Kaprodi sudah mencatat kesesuaian CPL untuk kandidat yang diterima.
    pub ada: bool,
    pub sesuai: Option<bool>,
    pub catatan: Option<String>,
    pub diperbarui_pada: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyCatatanCpl {
    /// Apakah penempatan di lowongan ini sesuai dengan CPL prodi mahasiswa.
    pub sesuai: bool,
    /// Wajib bila `sesuai` salah: jelaskan apa yang tidak sesuai.
    pub catatan: Option<String>,
}

async fn muat_catatan(
    db: impl sqlx::PgExecutor<'_>,
    berkas_id: Uuid,
) -> Result<CatatanCpl, sqlx::Error> {
    let c = sqlx::query!(
        r#"SELECT l.judul, mt.nama AS mitra, l.kompetensi, l.deskripsi, l.lokasi,
                  c.sesuai AS "sesuai?", c.catatan AS "catatan?",
                  to_char(c.diperbarui_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diperbarui_pada?"
           FROM kandidat k
           JOIN lowongan l ON l.id = k.lowongan_id
           JOIN mitra mt ON mt.id = l.mitra_id
           LEFT JOIN catatan_cpl c ON c.kandidat_id = k.id
           WHERE k.berkas_id = $1 AND k.status = 'diterima'"#,
        berkas_id
    )
    .fetch_optional(db)
    .await?;
    Ok(match c {
        Some(c) => CatatanCpl {
            lowongan: Some(LowonganDiterima {
                judul: c.judul,
                mitra: c.mitra,
                kompetensi: c.kompetensi,
                deskripsi: c.deskripsi,
                lokasi: c.lokasi,
            }),
            ada: c.sesuai.is_some(),
            sesuai: c.sesuai,
            catatan: c.catatan,
            diperbarui_pada: c.diperbarui_pada,
        },
        None => CatatanCpl {
            lowongan: None,
            ada: false,
            sesuai: None,
            catatan: None,
            diperbarui_pada: None,
        },
    })
}

/// Catatan kesesuaian CPL untuk kandidat yang diterima. Kaprodi prodinya, Staf Biro, dan Kepala Biro.
#[utoipa::path(get, path = "/api/matching/berkas/{id}/catatan-cpl", operation_id = "catatan_cpl_lihat",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = CatatanCpl),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak atau di luar prodi Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat_catatan(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<CatatanCpl>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    Ok(Json(muat_catatan(&status.db, id).await?))
}

/// Kaprodi mencatat apakah penempatan di lowongan yang diterima mitra sesuai CPL prodinya. Hanya Kaprodi prodi
/// mahasiswa, hanya saat berkas Diterima Mitra; dapat diperbarui sampai penempatan ditetapkan. Ketidaksesuaian
/// memblokir penetapan dan wajib dijelaskan.
#[utoipa::path(put, path = "/api/matching/berkas/{id}/catatan-cpl", operation_id = "catatan_cpl_simpan",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyCatatanCpl, responses(
    (status = 200, body = CatatanCpl),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Kaprodi prodi mahasiswa ini"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak berstatus Diterima Mitra"),
    (status = 422, body = crate::error::BodyGalat, description = "Penjelasan ketidaksesuaian kosong atau terlalu panjang"),
))]
pub async fn simpan_catatan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyCatatanCpl>,
) -> Result<Json<CatatanCpl>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, id).await?;
    let kaprodi_prodi_ini = pengguna
        .peran
        .iter()
        .any(|p| p.peran == Peran::Kaprodi && peran_boleh_lihat_berkas(pengguna.id, p, &objek));
    if !kaprodi_prodi_ini {
        return Err(GalatApi::Dilarang(
            "Hanya Kaprodi dari prodi mahasiswa ini yang dapat mencatat kesesuaian CPL. Tidak ada input atas nama.".into(),
        ));
    }
    let catatan = b
        .catatan
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if !b.sesuai && catatan.is_none() {
        return Err(GalatApi::DataTidakValid(
            "Jelaskan apa yang tidak sesuai dengan CPL. Biro Immersion memakai catatan ini untuk mencari penempatan lain.".into(),
        ));
    }
    if catatan.is_some_and(|c| c.chars().count() > MAKS_CATATAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Catatan terlalu panjang. Ringkas hingga maksimal {MAKS_CATATAN} karakter."
        )));
    }

    let mut tx = status.db.begin().await?;
    let berkas_status = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if berkas_status != "diterima_mitra" {
        return Err(GalatApi::UrutanTidakSah(
            "Catatan CPL hanya dapat dibuat setelah mitra menerima kandidat dan sebelum penempatan ditetapkan. Muat ulang berkas untuk melihat statusnya.".into(),
        ));
    }
    let kandidat = sqlx::query!(
        "SELECT id, lowongan_id FROM kandidat WHERE berkas_id = $1 AND status = 'diterima'",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::UrutanTidakSah("Berkas ini belum memiliki kandidat yang diterima mitra.".into())
    })?;
    let lama = muat_catatan(&mut *tx, id).await?;
    sqlx::query!(
        "INSERT INTO catatan_cpl (berkas_id, lowongan_id, kandidat_id, sesuai, catatan, dibuat_oleh)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (berkas_id, lowongan_id) DO UPDATE
           SET kandidat_id = EXCLUDED.kandidat_id, sesuai = EXCLUDED.sesuai, catatan = EXCLUDED.catatan,
               dibuat_oleh = EXCLUDED.dibuat_oleh,
               diperbarui_pada = now()",
        id,
        kandidat.lowongan_id,
        kandidat.id,
        b.sesuai,
        catatan,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "catat_cpl",
            entitas: "berkas_immersion",
            entitas_id: Some(id),
            peran: Some(Peran::Kaprodi),
            nilai_lama: lama
                .ada
                .then(|| json!({ "sesuai": lama.sesuai, "catatan": lama.catatan })),
            nilai_baru: Some(json!({ "sesuai": b.sesuai, "catatan": catatan })),
            alasan: None,
        },
    )
    .await?;
    let hasil = muat_catatan(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(hasil))
}

#[derive(Serialize, ToSchema)]
pub struct HasilPenempatan {
    pub penempatan_id: Uuid,
    pub berkas_id: Uuid,
    pub lowongan_id: Uuid,
    /// Tanggal ISO (YYYY-MM-DD).
    pub tanggal_mulai: String,
    pub tanggal_selesai: String,
    /// Selalu `ditempatkan` bila berhasil.
    pub status_berkas: String,
    /// Kuota lowongan terisi sehingga lowongan menjadi Penuh.
    pub lowongan_penuh: bool,
}

/// Kepala Biro Immersion menetapkan penempatan. Syarat: berkas Diterima Mitra, kandidat diterima ada, catatan CPL
/// Kaprodi "sesuai", lowongan masih punya kuota, dan Aturan Skema memiliki templat LA. Mentor dan tanggal
/// diturunkan dari lowongan dan periode.
#[utoipa::path(post, path = "/api/matching/berkas/{id}/penempatan", operation_id = "penempatan_tetapkan",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = HasilPenempatan),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Kepala Biro Immersion"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas tidak berstatus Diterima Mitra atau sudah punya penempatan aktif"),
    (status = 422, body = crate::error::BodyGalat, description = "Syarat penetapan belum terpenuhi"),
))]
pub async fn tetapkan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<HasilPenempatan>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::KepalaBiroImmersion])?;

    let mut tx = status.db.begin().await?;
    let berkas = sqlx::query!(
        r#"SELECT status::text AS "status!", program_id FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into()))?;
    if berkas.status != "diterima_mitra" {
        return Err(GalatApi::UrutanTidakSah(
            "Penempatan hanya dapat ditetapkan untuk berkas yang sudah diterima mitra. Muat ulang berkas untuk melihat statusnya.".into(),
        ));
    }
    let aktif = sqlx::query_scalar!(
        "SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
        id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if aktif.is_some() {
        return Err(GalatApi::Konflik(
            "Berkas ini sudah memiliki penempatan aktif. Tutup penempatan lama lebih dulu lewat penanganan kasus.".into(),
        ));
    }
    let kandidat = sqlx::query!(
        "SELECT lowongan_id FROM kandidat WHERE berkas_id = $1 AND status = 'diterima'",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::DataTidakValid("Belum ada kandidat yang diterima mitra untuk berkas ini.".into())
    })?;

    let cpl = muat_catatan(&mut *tx, id).await?;
    match cpl.sesuai {
        None => {
            return Err(GalatApi::DataTidakValid(
                "Kaprodi belum mencatat kesesuaian CPL. Minta Kaprodi mencatatnya lebih dulu.".into(),
            ))
        }
        Some(false) => {
            return Err(GalatApi::DataTidakValid(format!(
                "Kaprodi menandai penempatan ini tidak sesuai CPL ({}). Hubungi Kaprodi atau cari kandidat lain.",
                cpl.catatan.as_deref().unwrap_or("tanpa keterangan")
            )))
        }
        Some(true) => {}
    }

    // Kunci lowongan agar dua penetapan serentak tidak melampaui kuota.
    let lowongan = sqlx::query!(
        r#"SELECT mitra_id, judul, kuota, mentor_id, status::text AS "status!"
           FROM lowongan WHERE id = $1 FOR UPDATE"#,
        kandidat.lowongan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !matches!(lowongan.status.as_str(), "dipublikasikan" | "penuh") {
        return Err(GalatApi::DataTidakValid(
            "Lowongan ini sudah ditutup atau ditarik. Cari kandidat di lowongan lain.".into(),
        ));
    }
    // Tanpa Mentor, logbook dan laporan mahasiswa tidak akan pernah bisa dikonfirmasi.
    let mentor_siap = sqlx::query_scalar!(
        r#"SELECT mentor_aktif($1, $2) AS "siap!""#,
        lowongan.mentor_id,
        lowongan.mitra_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !mentor_siap {
        return Err(GalatApi::Konflik(format!(
            "Lowongan \"{}\" belum punya Mentor aktif. Minta PIC mitra menautkan Mentor di detail lowongan itu, lalu tetapkan penempatan lagi.",
            lowongan.judul
        )));
    }
    let terisi = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM penempatan WHERE lowongan_id = $1 AND status = 'aktif'"#,
        kandidat.lowongan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if terisi >= i64::from(lowongan.kuota) {
        return Err(GalatApi::DataTidakValid(format!(
            "Kuota lowongan \"{}\" sudah terisi ({} dari {}). Cari kandidat di lowongan lain.",
            lowongan.judul, terisi, lowongan.kuota
        )));
    }

    let templat = sqlx::query_scalar!(
        "SELECT a.templat_la FROM program p JOIN aturan_skema a ON a.id = p.aturan_skema_id WHERE p.id = $1",
        berkas.program_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    if templat.as_deref().is_none_or(|t| t.trim().is_empty()) {
        return Err(GalatApi::DataTidakValid(
            "Aturan Skema program ini belum memiliki templat Learning Agreement. Minta Biro Immersion melengkapinya di modul Program.".into(),
        ));
    }

    // Tanggal dari periode dan waktu server (WIB), bukan dari klien.
    let p = sqlx::query!(
        r#"INSERT INTO penempatan (berkas_id, lowongan_id, mentor_id, tanggal_mulai, tanggal_selesai)
           SELECT b.id, $2, $3,
                  GREATEST(per.tanggal_buka, (now() AT TIME ZONE 'Asia/Jakarta')::date), per.tanggal_tutup
           FROM berkas_immersion b JOIN periode per ON per.id = b.periode_id
           WHERE b.id = $1 AND per.tanggal_tutup >= (now() AT TIME ZONE 'Asia/Jakarta')::date
           RETURNING id, tanggal_mulai::text AS "tanggal_mulai!", tanggal_selesai::text AS "tanggal_selesai!""#,
        id,
        kandidat.lowongan_id,
        lowongan.mentor_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::DataTidakValid(
            "Periode berkas ini sudah berakhir sehingga penempatan tidak dapat ditetapkan. Hubungi Biro Immersion.".into(),
        )
    })?;

    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
         VALUES ('penempatan', $1, NULL, 'aktif', 'tetapkan', $2, 'kepala_biro_immersion')",
        p.id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "tetapkan_penempatan",
            entitas: "penempatan",
            entitas_id: Some(p.id),
            peran: Some(Peran::KepalaBiroImmersion),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "berkas_id": id, "lowongan_id": kandidat.lowongan_id,
                "tanggal_mulai": p.tanggal_mulai, "tanggal_selesai": p.tanggal_selesai
            })),
            alasan: None,
        },
    )
    .await?;

    // LA Draf pertama dibuat sistem dari templat Aturan Skema; gagal di sini membatalkan seluruh penetapan.
    super::la::buat_draf(&mut tx, &konteks, p.id, None, None).await?;

    workflow::jalankan_aksi_dalam(
        &mut tx,
        &konteks,
        Pemicu::Modul(&pengguna),
        id,
        Aksi::TetapkanPenempatan,
        None,
    )
    .await?;

    // Kuota terisi: lowongan Penuh (transisi sistem, tercatat di riwayat dan audit).
    let penuh = terisi + 1 >= i64::from(lowongan.kuota);
    if penuh && lowongan.status == "dipublikasikan" {
        let t = cari(LOWONGAN, "dipublikasikan", "penuhi").ok_or(GalatApi::Internal)?;
        sqlx::query!(
            "UPDATE lowongan SET status = $2::text::status_lowongan WHERE id = $1 AND status = 'dipublikasikan'",
            kandidat.lowongan_id,
            t.ke
        )
        .execute(&mut *tx)
        .await?;
        transisi::catat(
            &mut tx,
            &konteks,
            Perpindahan {
                entitas: "lowongan",
                id: kandidat.lowongan_id,
                dari: "dipublikasikan",
                ke: t.ke,
                aksi: t.aksi,
                pelaku_id: None,
                peran: None,
                alasan: Some("Kuota terisi oleh penempatan aktif."),
            },
        )
        .await?;
    }

    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan)
         SELECT 'penempatan_ditetapkan', $1, pp.pengguna_id,
                'Mahasiswa ditetapkan pada lowongan \"' || $2::text || '\". Learning Agreement akan disiapkan untuk ditandatangani.'
         FROM peran_pengguna pp
         WHERE pp.peran = 'pic_mitra' AND pp.mitra_id = $3
           AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())",
        id,
        lowongan.judul,
        lowongan.mitra_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(HasilPenempatan {
        penempatan_id: p.id,
        berkas_id: id,
        lowongan_id: kandidat.lowongan_id,
        tanggal_mulai: p.tanggal_mulai,
        tanggal_selesai: p.tanggal_selesai,
        status_berkas: "ditempatkan".into(),
        lowongan_penuh: penuh,
    }))
}
