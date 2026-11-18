//! Izin presensi: Izin Lokasi Lain (diajukan SEBELUM hari kerjanya, membawa lokasi pembanding) serta Sakit dan Izin
//! (dengan bukti). Diajukan hanya oleh mahasiswa pemilik berkas dan diputuskan hanya oleh Mentor pada penempatan aktif.
//! Tidak ada absen susulan lewat jalur lain: hari yang punya izin sakit atau izin tidak bisa diabsen.
//! Dua endpoint pengajuan sengaja terpisah karena bentuk isinya berbeda: Lokasi Lain berupa JSON, sedangkan Sakit dan
//! Izin wajib membawa bukti sebagai isi mentah permintaan (baris izin tidak dapat diubah, jadi bukti harus ada sejak
//! baris dibuat; tanpa multipart agar tidak ada dependensi baru).

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use super::{
    absen::{muat_konteks, wajib_baca, IzinDto, PERAN_FOTO},
    geo,
    jadwal::hari_kerja,
    keputusan::{alasan_wajib, wajib_mentor},
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{cakupan::peran_boleh_lihat_berkas, muat_objek_berkas, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::berkas::{
        dokumen::{jenis_dari_isi, TautanUnduh, DETIK_TAUTAN, MAKS_BYTE},
        pendaftaran::wajib_pemilik,
    },
};

/// Izin Lokasi Lain paling jauh diajukan sekian hari ke depan.
pub const LOKASI_LAIN_MAKS_HARI_DEPAN: i64 = 30;
/// Sakit atau Izin paling jauh diajukan untuk sekian hari ke belakang (hari ini termasuk).
pub const SAKIT_MAKS_HARI_BELAKANG: i64 = 3;
const MAKS_KETERANGAN: usize = 500;
const UNGGAH_PER_MENIT: u32 = 20;

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/presensi/berkas/{id}/izin-lokasi", post(ajukan_lokasi))
        .route("/api/presensi/izin/{id}/aksi", post(aksi))
        .route("/api/presensi/izin/{id}/bukti", axum::routing::get(bukti))
}

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/presensi/berkas/{id}/izin-bukti", post(ajukan_bukti))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

fn parse_tanggal(t: &str) -> Result<NaiveDate, GalatApi> {
    NaiveDate::parse_from_str(t.trim(), "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid(
            "Tanggal ditulis TTTT-BB-HH, misalnya 2026-11-17. Perbaiki lalu kirim lagi.".into(),
        )
    })
}

fn keterangan_sah(k: &str) -> Result<String, GalatApi> {
    let k = k.trim();
    if k.is_empty() || k.chars().count() > MAKS_KETERANGAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Keterangan wajib diisi (maksimal {MAKS_KETERANGAN} karakter). Jelaskan singkat keperluan izin Anda."
        )));
    }
    Ok(k.to_string())
}

/// Syarat umum pengajuan izin: berkas berjalan, penempatan aktif, jadwal kerja ada, tanggal dalam masa penempatan dan
/// jatuh pada hari kerja, dan belum ada izin lain yang berlaku pada hari itu. Mengembalikan id penempatan.
async fn syarat_umum(
    tx: &mut sqlx::PgConnection,
    berkas_id: Uuid,
    tanggal: NaiveDate,
) -> Result<(Uuid, NaiveDate), GalatApi> {
    let k = muat_konteks(tx, berkas_id).await?;
    let tolak = |pesan: &str| Err(GalatApi::UrutanTidakSah(pesan.into()));
    if !k.berkas_berjalan {
        return tolak("Izin hanya bisa diajukan selagi Immersion Anda berjalan. Berkas Anda belum atau tidak lagi berstatus Berjalan.");
    }
    let Some(penempatan_id) = k.penempatan_id else {
        return tolak("Anda belum memiliki penempatan aktif, sehingga izin belum bisa diajukan. Hubungi Biro Immersion.");
    };
    let Some(jadwal) = k.jadwal.as_deref() else {
        return tolak("Jadwal kerja belum ada pada Learning Agreement yang berlaku, sehingga izin belum bisa dinilai. Minta PIC Mitra mengisi jadwal kerja lalu minta amandemen LA ke Biro Immersion.");
    };
    let p = sqlx::query!(
        "SELECT tanggal_mulai, tanggal_selesai FROM penempatan WHERE id = $1",
        penempatan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if tanggal < p.tanggal_mulai || p.tanggal_selesai.is_some_and(|s| tanggal > s) {
        return Err(GalatApi::DataTidakValid(
            "Tanggal izin di luar masa penempatan Anda. Pilih tanggal di antara tanggal mulai dan selesai penempatan.".into(),
        ));
    }
    if !hari_kerja(jadwal, tanggal) {
        return Err(GalatApi::DataTidakValid(
            "Tanggal itu bukan hari kerja menurut Learning Agreement Anda, jadi tidak perlu izin. Pilih hari kerja.".into(),
        ));
    }
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM izin_presensi WHERE penempatan_id = $1 AND tanggal = $2
                          AND status <> 'ditolak') AS "ada!""#,
        penempatan_id,
        tanggal
    )
    .fetch_one(&mut *tx)
    .await?;
    if ada {
        return Err(GalatApi::UrutanTidakSah(
            "Pada tanggal itu sudah ada izin yang diajukan atau disetujui. Satu izin per hari; tunggu keputusan Mentor atau, bila ditolak, ajukan lagi.".into(),
        ));
    }
    Ok((penempatan_id, k.tanggal))
}

#[allow(clippy::too_many_arguments)]
async fn simpan_izin(
    tx: &mut sqlx::PgConnection,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    berkas_id: Uuid,
    penempatan_id: Uuid,
    jenis: &str,
    tanggal: NaiveDate,
    keterangan: &str,
    lokasi: Option<(&str, f64, f64, i32)>,
    kunci_bukti: Option<&str>,
) -> Result<Uuid, GalatApi> {
    let id = sqlx::query_scalar!(
        "INSERT INTO izin_presensi (berkas_id, penempatan_id, jenis, tanggal, keterangan, lokasi_nama, latitude,
                                    longitude, radius_m, kunci_bukti, diajukan_oleh)
         VALUES ($1, $2, $3::text::jenis_izin_presensi, $4, $5, $6, $7::float8::numeric, $8::float8::numeric, $9, $10, $11)
         RETURNING id",
        berkas_id,
        penempatan_id,
        jenis,
        tanggal,
        keterangan,
        lokasi.map(|l| l.0),
        lokasi.map(|l| l.1),
        lokasi.map(|l| l.2),
        lokasi.map(|l| l.3),
        kunci_bukti,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
         VALUES ('izin_presensi', $1, NULL, 'diajukan', 'ajukan', $2, $3::text::peran)",
        id,
        pengguna.id,
        Peran::Mahasiswa.sebagai_str()
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: "ajukan_izin_presensi",
            entitas: "izin_presensi",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "berkas_id": berkas_id, "jenis": jenis, "tanggal": tanggal.to_string() }),
            ),
            alasan: None,
        },
    )
    .await?;
    Ok(id)
}

// ---------------------------------------------------------------- Izin Lokasi Lain

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyIzinLokasi {
    /// Tanggal kerja di lokasi lain, `TTTT-BB-HH`; harus sesudah hari ini (diajukan sebelum hari itu).
    pub tanggal: String,
    pub keterangan: String,
    /// Nama tempat kerja hari itu (mis. kantor klien).
    pub lokasi_nama: String,
    pub latitude: f64,
    pub longitude: f64,
    /// 10 sampai 5000 meter; bawaan 100.
    pub radius_m: Option<i32>,
}

/// Mahasiswa pemilik mengajukan Izin Lokasi Lain untuk hari kerja yang akan datang. Setelah disetujui Mentor, absen hari
/// itu dibandingkan dengan lokasi di izin ini, bukan titik absen biasa.
#[utoipa::path(post, path = "/api/presensi/berkas/{id}/izin-lokasi", operation_id = "presensi_izin_lokasi",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyIzinLokasi, responses(
    (status = 201, body = IzinDto),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas belum berjalan atau sudah ada izin pada tanggal itu"),
    (status = 422, body = BodyGalat, description = "Tanggal, lokasi, atau keterangan tidak valid"),
))]
pub async fn ajukan_lokasi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyIzinLokasi>,
) -> Result<(StatusCode, Json<IzinDto>), GalatApi> {
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_pemilik(&pengguna, &objek, "mengajukan izin")?;
    let tanggal = parse_tanggal(&b.tanggal)?;
    let keterangan = keterangan_sah(&b.keterangan)?;
    let nama = b.lokasi_nama.trim();
    if nama.is_empty() || nama.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Nama lokasi wajib diisi (maksimal 150 karakter), misalnya nama kantor klien.".into(),
        ));
    }
    if !geo::koordinat_sah(b.latitude, b.longitude) {
        return Err(GalatApi::DataTidakValid(
            "Koordinat lokasi tidak valid. Tandai lokasi di peta lalu kirim lagi.".into(),
        ));
    }
    let radius = b.radius_m.unwrap_or(100);
    if !(10..=5000).contains(&radius) {
        return Err(GalatApi::DataTidakValid(
            "Radius lokasi antara 10 dan 5000 meter. Perbaiki radiusnya.".into(),
        ));
    }

    let mut tx = status.db.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let (penempatan_id, hari_ini) = syarat_umum(&mut tx, berkas_id, tanggal).await?;
    if tanggal <= hari_ini {
        return Err(GalatApi::DataTidakValid(
            "Izin Lokasi Lain harus diajukan sebelum hari kerjanya. Pilih tanggal sesudah hari ini.".into(),
        ));
    }
    if tanggal > hari_ini + Duration::days(LOKASI_LAIN_MAKS_HARI_DEPAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Izin Lokasi Lain paling jauh diajukan {LOKASI_LAIN_MAKS_HARI_DEPAN} hari ke depan. Pilih tanggal yang lebih dekat."
        )));
    }
    let id = simpan_izin(
        &mut tx,
        &konteks,
        &pengguna,
        berkas_id,
        penempatan_id,
        "lokasi_lain",
        tanggal,
        &keterangan,
        Some((nama, b.latitude, b.longitude, radius)),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(IzinDto {
            id,
            jenis: "lokasi_lain".into(),
            tanggal: tanggal.to_string(),
            status: "diajukan".into(),
            keterangan,
            lokasi_nama: Some(nama.to_string()),
            alasan: None,
            ada_bukti: false,
        }),
    ))
}

// ---------------------------------------------------------------- Sakit dan Izin (dengan bukti)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisIzinBukti {
    Sakit,
    Izin,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterIzinBukti {
    /// `sakit` atau `izin`.
    pub jenis: JenisIzinBukti,
    /// Tanggal tidak masuk, `TTTT-BB-HH`; hari ini sampai 3 hari ke belakang.
    pub tanggal: String,
    pub keterangan: String,
}

/// Mahasiswa pemilik mengajukan izin sakit atau izin dengan bukti (PDF, PNG, atau JPEG, maksimal 5 MB) sebagai isi
/// mentah permintaan. Hari itu tidak boleh sudah punya presensi.
#[utoipa::path(post, path = "/api/presensi/berkas/{id}/izin-bukti", operation_id = "presensi_izin_bukti",
    params(("id" = Uuid, Path, description = "ID berkas"), ParameterIzinBukti),
    request_body(content = Vec<u8>, content_type = "application/octet-stream", description = "Bukti PDF, PNG, atau JPEG"),
    responses(
    (status = 201, body = IzinDto),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas belum berjalan, sudah ada izin, atau sudah absen pada tanggal itu"),
    (status = 413, body = BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = BodyGalat, description = "Tanggal, keterangan, atau bukti tidak valid"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn ajukan_bukti(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    Query(q): Query<ParameterIzinBukti>,
    isi: Bytes,
) -> Result<(StatusCode, Json<IzinDto>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("izin ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_pemilik(&pengguna, &objek, "mengajukan izin")?;
    let tanggal = parse_tanggal(&q.tanggal)?;
    let keterangan = keterangan_sah(&q.keterangan)?;
    if isi.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Bukti kosong. Lampirkan surat dokter atau bukti lain (PDF, PNG, atau JPEG) lalu kirim lagi.".into(),
        ));
    }
    if isi.len() > MAKS_BYTE {
        return Err(GalatApi::IsiTerlaluBesar);
    }
    let Some((jenis_isi, ekstensi)) = jenis_dari_isi(&isi) else {
        return Err(GalatApi::DataTidakValid(
            "Jenis bukti tidak didukung. Unggah PDF, PNG, atau JPEG (maksimal 5 MB).".into(),
        ));
    };
    let jenis = match q.jenis {
        JenisIzinBukti::Sakit => "sakit",
        JenisIzinBukti::Izin => "izin",
    };

    let mut tx = status.db.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let (penempatan_id, hari_ini) = syarat_umum(&mut tx, berkas_id, tanggal).await?;
    if tanggal > hari_ini || tanggal < hari_ini - Duration::days(SAKIT_MAKS_HARI_BELAKANG) {
        return Err(GalatApi::DataTidakValid(format!(
            "Izin sakit atau izin diajukan untuk hari ini atau paling jauh {SAKIT_MAKS_HARI_BELAKANG} hari ke belakang. Untuk hari kerja yang akan datang, pakai Izin Lokasi Lain bila bekerja di tempat lain."
        )));
    }
    let sudah_absen = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM presensi WHERE penempatan_id = $1 AND tanggal = $2) AS "ada!""#,
        penempatan_id,
        tanggal
    )
    .fetch_one(&mut *tx)
    .await?;
    if sudah_absen {
        return Err(GalatApi::UrutanTidakSah(
            "Pada tanggal itu Anda sudah absen, sehingga izin tidak bisa diajukan. Bicarakan dengan Mentor bila absennya perlu dikoreksi.".into(),
        ));
    }
    let kunci = format!("presensi-izin/{berkas_id}/{}.{ekstensi}", Uuid::new_v4());
    let id = simpan_izin(
        &mut tx,
        &konteks,
        &pengguna,
        berkas_id,
        penempatan_id,
        jenis,
        tanggal,
        &keterangan,
        None,
        Some(&kunci),
    )
    .await?;
    // Tulis ke penyimpanan SEBELUM commit: bila gagal, baris izin ikut batal dan tidak ada izin tanpa bukti.
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &format!("bukti-izin.{ekstensi}"))
        .await
    {
        tracing::error!(error = %e, "gagal menulis bukti izin ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await;
        return Err(e.into());
    }
    Ok((
        StatusCode::CREATED,
        Json(IzinDto {
            id,
            jenis: jenis.into(),
            tanggal: tanggal.to_string(),
            status: "diajukan".into(),
            keterangan,
            lokasi_nama: None,
            alasan: None,
            ada_bukti: true,
        }),
    ))
}

// ---------------------------------------------------------------- keputusan Mentor

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiIzin {
    Setujui,
    /// Alasan wajib.
    Tolak,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiIzin {
    pub aksi: AksiIzin,
    /// Wajib untuk `tolak`; diabaikan untuk `setujui`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilKeputusanIzin {
    pub id: Uuid,
    /// `disetujui` atau `ditolak`.
    pub status: String,
    pub alasan: Option<String>,
}

/// Mentor menyetujui atau menolak izin. Hanya Mentor pada penempatan aktif, hanya dari `diajukan`; izin yang ditolak
/// boleh diajukan lagi oleh mahasiswa untuk hari yang sama.
#[utoipa::path(post, path = "/api/presensi/izin/{id}/aksi", operation_id = "presensi_izin_aksi",
    params(("id" = Uuid, Path, description = "ID izin")), request_body = BodyAksiIzin, responses(
    (status = 200, body = HasilKeputusanIzin),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan Mentor penempatan ini atau di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Izin tidak ada"),
    (status = 409, body = BodyGalat, description = "Izin sudah diputuskan"),
    (status = 422, body = BodyGalat, description = "Alasan penolakan belum diisi"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiIzin>,
) -> Result<Json<HasilKeputusanIzin>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let i = sqlx::query!(
        r#"SELECT berkas_id, status::text AS "status!" FROM izin_presensi WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Izin tidak ditemukan. Muat ulang antrean Anda.".into()))?;
    let objek = muat_objek_berkas(&mut *tx, i.berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    wajib_mentor(&pengguna, &objek, "memutuskan izin")?;
    if i.status != "diajukan" {
        return Err(GalatApi::UrutanTidakSah(
            "Izin ini sudah diputuskan dan keputusannya tidak dapat diubah. Muat ulang antrean Anda.".into(),
        ));
    }
    let (ke, aksi, alasan) = match b.aksi {
        AksiIzin::Setujui => ("disetujui", "setujui", None),
        AksiIzin::Tolak => ("ditolak", "tolak", Some(alasan_wajib(&b.alasan)?)),
    };
    sqlx::query!(
        "UPDATE izin_presensi SET status = $2::text::status_izin_presensi, diputuskan_oleh = $3,
                diputuskan_pada = now(), alasan = $4 WHERE id = $1",
        id,
        ke,
        pengguna.id,
        alasan
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('izin_presensi', $1, 'diajukan', $2, $3, $4, $5::text::peran, $6)",
        id,
        ke,
        aksi,
        pengguna.id,
        Peran::MentorMitra.sebagai_str(),
        alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: &format!("{aksi}_izin_presensi"),
            entitas: "izin_presensi",
            entitas_id: Some(id),
            peran: Some(Peran::MentorMitra),
            nilai_lama: Some(json!({ "status": "diajukan" })),
            nilai_baru: Some(json!({ "status": ke })),
            alasan: alasan.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(HasilKeputusanIzin {
        id,
        status: ke.into(),
        alasan,
    }))
}

// ---------------------------------------------------------------- bukti

/// Tautan unduh bukti izin (5 menit), hanya untuk Mentor, Dosen Pembimbing, dan Biro Immersion dalam cakupannya.
/// Bukti sakit adalah data kesehatan (UU 27/2022), jadi Kaprodi dan pemilik tidak termasuk. Dicatat di audit.
#[utoipa::path(get, path = "/api/presensi/izin/{id}/bukti", operation_id = "presensi_izin_bukti_unduh",
    params(("id" = Uuid, Path, description = "ID izin")), responses(
    (status = 200, body = TautanUnduh),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Peran atau cakupan tidak berhak melihat bukti"),
    (status = 404, body = BodyGalat, description = "Izin atau bukti tidak ada"),
    (status = 410, body = BodyGalat, description = "Bukti sudah dihapus setelah masa simpan"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn bukti(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<TautanUnduh>, GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        return Err(GalatApi::LayananTidakTersedia);
    };
    let i = sqlx::query!(
        r#"SELECT berkas_id, kunci_bukti, to_char(tanggal, 'YYYY-MM-DD') AS "tanggal!", jenis::text AS "jenis!",
                  bukti_dihapus_pada IS NOT NULL AS "dihapus!"
           FROM izin_presensi WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Izin tidak ditemukan. Muat ulang kalender kehadiran.".into()))?;
    let objek = muat_objek_berkas(&status.db, i.berkas_id).await?;
    let peran = pengguna
        .peran
        .iter()
        .find(|x| PERAN_FOTO.contains(&x.peran) && peran_boleh_lihat_berkas(pengguna.id, x, &objek))
        .map(|x| x.peran)
        .ok_or_else(|| {
            GalatApi::Dilarang(
                "Bukti izin hanya dapat dilihat Mentor dan Dosen Pembimbing mahasiswa itu serta Biro Immersion. Bukti sakit adalah data kesehatan.".into(),
            )
        })?;
    let Some(kunci) = i.kunci_bukti else {
        return Err(GalatApi::TidakDitemukan(
            "Izin ini tidak memiliki bukti. Izin Lokasi Lain hanya memuat lokasi.".into(),
        ));
    };
    if i.dihapus {
        return Err(GalatApi::SudahDihapus(
            "Bukti ini sudah dihapus otomatis karena melewati masa simpan. Catatan izinnya (tanggal, jenis, keputusan) tetap ada.".into(),
        ));
    }
    let url = simpanan
        .url_unduh(&kunci, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan bukti izin");
            GalatApi::LayananTidakTersedia
        })?;
    let ekstensi = kunci.rsplit('.').next().unwrap_or("pdf");
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "lihat_bukti_izin_presensi",
            entitas: "izin_presensi",
            entitas_id: Some(id),
            peran: Some(peran),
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
        nama: format!("izin-{}-{}.{ekstensi}", i.tanggal, i.jenis),
    }))
}
