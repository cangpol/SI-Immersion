//! Absen masuk dan pulang, kalender kehadiran, dan foto presensi.
//!
//! Satu-satunya jalur absen adalah `POST /api/presensi/berkas/{id}/absen` oleh mahasiswa pemilik berkas: foto mentah dari
//! kamera di aplikasi, koordinat, dan akurasi. Waktu dan tanggal SELALU dari server (`now()` basis data); klien tidak
//! punya kolom untuk itu dan nilai apa pun yang dikirimnya diabaikan. Tidak ada unggah dari galeri, tidak ada absen
//! susulan, dan tidak ada "absen atas nama". Hasil "Di luar titik" tetap tercatat (tidak ditolak) dan menunggu Mentor.

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection};
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use super::{
    geo::{self, HasilPresensi, Sebab, TitikBanding},
    jadwal::{self, SlotJadwal},
    kode,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{
        cakupan::{peran_boleh_lihat_berkas, ObjekBerkas},
        muat_objek_berkas, Pengguna, Peran,
    },
    error::{BodyGalat, GalatApi},
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::{
        berkas::{
            dokumen::{jenis_dari_isi, TautanUnduh, DETIK_TAUTAN, MAKS_BYTE},
            pendaftaran::wajib_pemilik,
        },
        pelaksanaan::logbook::PERAN_PEMBACA,
    },
};

const ABSEN_PER_MENIT: u32 = 20;
/// Peran yang boleh MELIHAT foto presensi (cakupan berkas tetap diperiksa): Mentor, Dosen Pembimbing, dan Biro
/// Immersion. Kaprodi dan peran lain tidak: foto wajah adalah data pribadi (UU 27/2022).
pub(super) const PERAN_FOTO: &[Peran] = &[
    Peran::MentorMitra,
    Peran::DosenPembimbing,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/presensi/berkas/{id}", get(daftar))
        .route("/api/presensi/{id}/foto", get(foto))
}

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/presensi/berkas/{id}/absen", post(absen))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, ABSEN_PER_MENIT, percaya_proxy)
}

// ---------------------------------------------------------------- DTO

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisPresensi {
    Masuk,
    Pulang,
}

impl JenisPresensi {
    fn teks(self) -> &'static str {
        match self {
            Self::Masuk => "masuk",
            Self::Pulang => "pulang",
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct PresensiDto {
    pub id: Uuid,
    /// Tanggal WIB menurut server, `YYYY-MM-DD`.
    pub tanggal: String,
    /// `masuk` atau `pulang`.
    pub jenis: String,
    /// Jam WIB menurut server, `HH:MM`.
    pub jam: String,
    /// `sesuai_titik` atau `di_luar_titik`.
    pub hasil: String,
    /// `tidak_perlu`, `menunggu`, `dikonfirmasi`, atau `ditolak`.
    pub konfirmasi: String,
    /// Jarak ke titik terdekat (meter), kosong bila tidak ada pembanding.
    pub jarak_m: Option<f64>,
    pub akurasi_m: f64,
    /// Mengapa perlu diperiksa Mentor; kosong bila tidak perlu.
    pub sebab: Option<Sebab>,
    /// Pembandingnya lokasi dari Izin Lokasi Lain yang disetujui, bukan titik absen.
    pub memakai_izin_lokasi: bool,
    /// Foto masih tersimpan (dihapus otomatis setelah masa simpan).
    pub foto_tersedia: bool,
    /// Alasan penolakan Mentor.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct IzinDto {
    pub id: Uuid,
    /// `lokasi_lain`, `sakit`, atau `izin`.
    pub jenis: String,
    pub tanggal: String,
    /// `diajukan`, `disetujui`, atau `ditolak`.
    pub status: String,
    pub keterangan: String,
    pub lokasi_nama: Option<String>,
    pub alasan: Option<String>,
    /// Ada bukti yang masih tersimpan (sakit atau izin); false bila tidak ada atau sudah dihapus setelah masa simpan.
    /// Bukti hanya dapat dibuka Mentor, Dosen, dan Biro.
    pub ada_bukti: bool,
}

/// Keadaan absen hari ini, dihitung server dengan aturan yang sama seperti saat absen. Hanya untuk mahasiswa pemilik.
#[derive(Serialize, ToSchema)]
pub struct HariIni {
    pub tanggal: String,
    pub jadwal_hari_ini: String,
    pub dalam_jam_kerja: bool,
    pub sudah_masuk: bool,
    pub sudah_pulang: bool,
    pub bisa_masuk: bool,
    pub bisa_pulang: bool,
    /// Kode di layar tempat magang diminta. Tanpa kode absen tetap tercatat, tetapi menunggu Mentor.
    pub perlu_kode: bool,
    /// Penjelasan mengapa belum bisa absen (cara memperbaikinya), bila ada.
    pub alasan: Option<String>,
}

/// Titik absen terverifikasi pada lowongan penempatan aktif, untuk peta.
#[derive(Serialize, ToSchema)]
pub struct TitikPresensi {
    pub nama: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: i32,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarPresensi {
    pub berkas_id: Uuid,
    /// Bulan yang ditampilkan, `YYYY-MM` (WIB).
    pub bulan: String,
    /// Jadwal kerja pada Learning Agreement yang berlaku.
    pub jadwal_kerja: Option<Vec<SlotJadwal>>,
    pub hari_ini: Option<HariIni>,
    /// Titik absen yang sudah diverifikasi Staf Biro (kosong bila belum ada penempatan aktif).
    pub titik: Vec<TitikPresensi>,
    pub presensi: Vec<PresensiDto>,
    pub izin: Vec<IzinDto>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterAbsen {
    /// `masuk` atau `pulang`.
    pub jenis: JenisPresensi,
    /// Garis lintang dari geolocation perangkat, -90 sampai 90.
    pub latitude: f64,
    /// Garis bujur dari geolocation perangkat, -180 sampai 180.
    pub longitude: f64,
    /// Akurasi GPS (meter) dari geolocation perangkat.
    pub akurasi_m: f64,
    /// Kode yang sedang tampil di layar tempat magang. Kosong bila tidak ada; kode yang salah atau lewat ditolak 422.
    pub kode: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterBulan {
    /// `YYYY-MM`; bawaannya bulan ini (WIB).
    pub bulan: Option<String>,
}

// ---------------------------------------------------------------- konteks absen

pub(super) struct Izin {
    id: Uuid,
    jenis: String,
    status: String,
    lokasi: Option<TitikBanding>,
}

pub(super) struct Konteks {
    pub(super) berkas_berjalan: bool,
    pub(super) penempatan_id: Option<Uuid>,
    lowongan_id: Option<Uuid>,
    wajib_kode: bool,
    rahasia_absen: Vec<u8>,
    waktu: DateTime<Utc>,
    /// Tanggal hari ini menurut server (WIB).
    pub(super) tanggal: NaiveDate,
    hari: u8,
    la_berlaku: bool,
    lokasi_disetujui: bool,
    pub(super) jadwal: Option<Vec<SlotJadwal>>,
    izin: Option<Izin>,
    sudah_masuk: bool,
    sudah_pulang: bool,
}

/// Lokasi lebih dulu, karena paling perlu dijelaskan; lalu kode; lalu pemeriksaan acak.
fn sebab(lokasi: Option<Sebab>, kode_sah: Option<bool>, dicek_acak: bool) -> Option<Sebab> {
    lokasi
        .or((kode_sah == Some(false)).then_some(Sebab::TanpaKode))
        .or(dicek_acak.then_some(Sebab::CekAcak))
}

fn jam(menit: u32) -> String {
    format!("{:02}:{:02}", menit / 60, menit % 60)
}

/// Semua yang menentukan boleh tidaknya absen, dibaca dari basis data (termasuk jam server).
pub(super) async fn muat_konteks(
    db: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<Konteks, GalatApi> {
    let b = sqlx::query!(
        r#"SELECT status::text AS "status!", now() AS "waktu!" FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&mut *db)
    .await?;
    let (tanggal, hari, _) = jadwal::waktu_wib(b.waktu);
    let mut k = Konteks {
        berkas_berjalan: matches!(b.status.as_str(), "berjalan" | "intervensi"),
        penempatan_id: None,
        lowongan_id: None,
        wajib_kode: false,
        rahasia_absen: Vec::new(),
        waktu: b.waktu,
        tanggal,
        hari,
        la_berlaku: false,
        lokasi_disetujui: false,
        jadwal: None,
        izin: None,
        sudah_masuk: false,
        sudah_pulang: false,
    };
    let Some(p) = sqlx::query!(
        "SELECT pe.id, pe.lowongan_id, l.wajib_kode_absen, m.rahasia_absen
         FROM penempatan pe JOIN lowongan l ON l.id = pe.lowongan_id JOIN mitra m ON m.id = l.mitra_id
         WHERE pe.berkas_id = $1 AND pe.status = 'aktif'",
        berkas_id
    )
    .fetch_optional(&mut *db)
    .await?
    else {
        return Ok(k);
    };
    k.penempatan_id = Some(p.id);
    k.lowongan_id = Some(p.lowongan_id);
    k.wajib_kode = p.wajib_kode_absen;
    k.rahasia_absen = p.rahasia_absen;

    if let Some(la) = sqlx::query!(
        r#"SELECT la.jadwal_kerja AS "jadwal_kerja?",
                  EXISTS (SELECT 1 FROM tanda_tangan_la t
                          WHERE t.la_id = la.id AND t.urutan = 1 AND t.persetujuan_lokasi) AS "lokasi_setuju!"
           FROM learning_agreement la WHERE la.penempatan_id = $1 AND la.status = 'berlaku'"#,
        p.id
    )
    .fetch_optional(&mut *db)
    .await?
    {
        k.la_berlaku = true;
        k.lokasi_disetujui = la.lokasi_setuju;
        k.jadwal = la.jadwal_kerja.as_ref().and_then(jadwal::dari_json);
    }
    k.izin = sqlx::query!(
        r#"SELECT id, jenis::text AS "jenis!", status::text AS "status!", latitude::float8 AS "lat?",
                  longitude::float8 AS "lon?", radius_m AS "radius?"
           FROM izin_presensi WHERE penempatan_id = $1 AND tanggal = $2 AND status <> 'ditolak'"#,
        p.id,
        tanggal
    )
    .fetch_optional(&mut *db)
    .await?
    .map(|i| Izin {
        id: i.id,
        jenis: i.jenis,
        status: i.status,
        lokasi: match (i.lat, i.lon, i.radius) {
            (Some(latitude), Some(longitude), Some(radius_m)) => Some(TitikBanding {
                id: i.id,
                latitude,
                longitude,
                radius_m,
            }),
            _ => None,
        },
    });
    for j in sqlx::query_scalar!(
        r#"SELECT jenis::text AS "jenis!" FROM presensi WHERE penempatan_id = $1 AND tanggal = $2"#,
        p.id,
        tanggal
    )
    .fetch_all(&mut *db)
    .await?
    {
        k.sudah_masuk |= j == "masuk";
        k.sudah_pulang |= j == "pulang";
    }
    Ok(k)
}

impl Konteks {
    /// Lokasi dari Izin Lokasi Lain yang disetujui untuk hari ini.
    fn izin_lokasi(&self) -> Option<(Uuid, TitikBanding)> {
        self.izin
            .as_ref()
            .filter(|i| i.jenis == "lokasi_lain" && i.status == "disetujui")
            .and_then(|i| i.lokasi.clone().map(|l| (i.id, l)))
    }

    /// Di lokasi izin tidak ada layar mitra, jadi kode hanya diminta di tempat magang.
    fn perlu_kode(&self) -> bool {
        self.wajib_kode && self.izin_lokasi().is_none()
    }

    fn dalam_jam_kerja(&self) -> bool {
        self.jadwal
            .as_deref()
            .is_some_and(|j| jadwal::dalam_jam_kerja(j, self.waktu))
    }

    /// Syarat absen, dalam urutan yang sama untuk absen sungguhan dan untuk keadaan hari ini. Semuanya 409 dengan
    /// penjelasan cara memperbaikinya.
    fn periksa(&self, jenis: JenisPresensi) -> Result<(), GalatApi> {
        let tolak = |pesan: String| Err(GalatApi::UrutanTidakSah(pesan));
        if !self.berkas_berjalan {
            return tolak("Absen hanya tersedia selagi Immersion Anda berjalan. Berkas Anda belum atau tidak lagi berstatus Berjalan.".into());
        }
        if self.penempatan_id.is_none() {
            return tolak("Anda belum memiliki penempatan aktif, sehingga belum ada titik absen. Hubungi Biro Immersion.".into());
        }
        if !self.la_berlaku {
            return tolak("Learning Agreement Anda belum berlaku, sehingga jadwal kerja dan persetujuan lokasi belum ada. Selesaikan tanda tangan LA terlebih dulu.".into());
        }
        if !self.lokasi_disetujui {
            return tolak("Anda belum memberi persetujuan lokasi pada Learning Agreement yang berlaku. Minta amandemen LA ke Biro Immersion, lalu tanda tangani ulang dan centang persetujuan lokasi.".into());
        }
        let Some(jadwal) = self.jadwal.as_deref() else {
            return tolak("Jadwal kerja belum ditetapkan pada Learning Agreement Anda. Minta PIC Mitra mengisi jadwal kerja pada lowongan, lalu minta amandemen LA ke Biro Immersion.".into());
        };
        if !jadwal::dalam_jam_kerja(jadwal, self.waktu) {
            let hari_ini = jadwal::ringkas_hari(jadwal, self.hari);
            return tolak(if hari_ini.is_empty() {
                "Hari ini bukan hari kerja menurut Learning Agreement Anda, jadi absen belum bisa dilakukan. Absen lagi pada hari kerja, atau ajukan izin lebih dulu bila ada tugas khusus.".into()
            } else {
                format!("Absen hanya bisa dilakukan pada jam kerja menurut Learning Agreement. Jam kerja hari ini: {hari_ini} WIB.")
            });
        }
        if let Some(i) = &self.izin {
            if matches!(i.jenis.as_str(), "sakit" | "izin") {
                return tolak(format!(
                    "Hari ini Anda mengajukan {} ({}), sehingga tidak ada absen. Tidak ada absen susulan lewat jalur lain.",
                    if i.jenis == "sakit" { "izin sakit" } else { "izin" },
                    if i.status == "disetujui" { "sudah disetujui" } else { "menunggu keputusan Mentor" }
                ));
            }
        }
        match jenis {
            JenisPresensi::Masuk if self.sudah_masuk => {
                return tolak(
                    "Anda sudah absen masuk hari ini. Absen masuk hanya sekali per hari.".into(),
                );
            }
            JenisPresensi::Pulang if self.sudah_pulang => {
                return tolak(
                    "Anda sudah absen pulang hari ini. Absen pulang hanya sekali per hari.".into(),
                );
            }
            JenisPresensi::Pulang if !self.sudah_masuk => {
                return tolak("Absen pulang baru bisa dilakukan setelah absen masuk hari ini. Absen masuk lebih dulu.".into());
            }
            _ => {}
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- absen

/// Mahasiswa pemilik berkas absen masuk atau pulang dengan foto dari kamera, koordinat, dan akurasi. Tanggal dan jam
/// dicatat dari jam server; apa pun yang dikirim klien soal waktu diabaikan. Di luar titik, tanpa kode dari layar tempat
/// magang, atau terpilih acak: tetap tercatat dan menunggu konfirmasi Mentor.
#[utoipa::path(post, path = "/api/presensi/berkas/{id}/absen", operation_id = "presensi_absen",
    params(("id" = Uuid, Path, description = "ID berkas"), ParameterAbsen),
    request_body(content = Vec<u8>, content_type = "application/octet-stream", description = "Foto JPEG atau PNG dari kamera"),
    responses(
    (status = 201, body = PresensiDto),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Di luar jam kerja, LA belum berlaku, sudah absen, atau ada izin hari ini"),
    (status = 413, body = BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = BodyGalat, description = "Foto, koordinat, atau kode absen tidak valid"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn absen(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    Query(q): Query<ParameterAbsen>,
    isi: Bytes,
) -> Result<(StatusCode, Json<PresensiDto>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("absen ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_pemilik(&pengguna, &objek, "absen")?;

    if isi.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Foto kosong. Ambil foto dengan kamera di aplikasi lalu kirim lagi.".into(),
        ));
    }
    if isi.len() > MAKS_BYTE {
        return Err(GalatApi::IsiTerlaluBesar);
    }
    let Some((jenis_isi, ekstensi)) =
        jenis_dari_isi(&isi).filter(|(j, _)| matches!(*j, "image/jpeg" | "image/png"))
    else {
        return Err(GalatApi::DataTidakValid(
            "Foto tidak dapat dibaca. Absen memakai foto dari kamera di aplikasi (JPEG atau PNG, maksimal 5 MB); berkas lain tidak diterima.".into(),
        ));
    };
    if !geo::koordinat_sah(q.latitude, q.longitude) || !geo::akurasi_sah(q.akurasi_m) {
        return Err(GalatApi::DataTidakValid(
            "Lokasi dari perangkat tidak valid. Nyalakan GPS, izinkan akses lokasi untuk aplikasi ini, lalu coba absen lagi.".into(),
        ));
    }

    let mut tx = status.db.begin().await?;
    // Kunci berkas lebih dulu (urutan yang sama dengan jalur lain), supaya dua permintaan serentak tidak melewati
    // pemeriksaan "sudah absen" bersamaan.
    sqlx::query_scalar!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let k = muat_konteks(&mut tx, berkas_id).await?;
    k.periksa(q.jenis)?;
    let (penempatan_id, lowongan_id) = k
        .penempatan_id
        .zip(k.lowongan_id)
        .ok_or(GalatApi::Internal)?;

    // Pembanding: lokasi dari Izin Lokasi Lain yang disetujui hari ini, selain itu titik absen yang sudah
    // diverifikasi Staf Biro.
    let izin_lokasi = k.izin_lokasi();
    let pembanding: Vec<TitikBanding> = match &izin_lokasi {
        Some((_, lokasi)) => vec![lokasi.clone()],
        None => sqlx::query!(
            r#"SELECT id, latitude::float8 AS "latitude!", longitude::float8 AS "longitude!", radius_m
               FROM titik_absen WHERE lowongan_id = $1 AND diverifikasi_pada IS NOT NULL"#,
            lowongan_id
        )
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|t| TitikBanding {
            id: t.id,
            latitude: t.latitude,
            longitude: t.longitude,
            radius_m: t.radius_m,
        })
        .collect(),
    };
    let nilai = geo::nilai(&pembanding, q.latitude, q.longitude, q.akurasi_m);
    let kode_sah = match q.kode.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        _ if !k.perlu_kode() => None,
        None => Some(false),
        Some(x) if kode::cocok(&k.rahasia_absen, k.waktu, x) => Some(true),
        Some(_) => {
            return Err(GalatApi::DataTidakValid(
                "Kode absen salah atau sudah berganti. Lihat lagi layar di tempat magang, masukkan kode yang baru, lalu kirim ulang.".into(),
            ))
        }
    };
    let lolos = nilai.hasil == HasilPresensi::SesuaiTitik && kode_sah != Some(false);
    let dicek_acak =
        lolos && rand::rng().random_range(0..100) < status.konfig.presensi_cek_acak_persen;
    let konfirmasi = if lolos && !dicek_acak {
        "tidak_perlu"
    } else {
        "menunggu"
    };
    let (titik_id, izin_id) = match &izin_lokasi {
        Some((id, _)) => (None, Some(*id)),
        None => (nilai.titik_id, None),
    };

    let kunci = format!("presensi/{berkas_id}/{}.{ekstensi}", Uuid::new_v4());
    let id = sqlx::query_scalar!(
        "INSERT INTO presensi (berkas_id, penempatan_id, tanggal, jenis, kunci_foto, latitude, longitude, akurasi_m,
                               titik_id, izin_id, jarak_m, hasil, konfirmasi, kode_sah, dicek_acak)
         VALUES ($1, $2, $3, $4::text::jenis_presensi, $5, $6::float8::numeric, $7::float8::numeric, $8::float8::numeric,
                 $9, $10, $11::float8::numeric, $12::text::hasil_presensi, $13::text::konfirmasi_presensi, $14, $15)
         RETURNING id",
        berkas_id,
        penempatan_id,
        k.tanggal,
        q.jenis.teks(),
        kunci,
        q.latitude,
        q.longitude,
        q.akurasi_m,
        titik_id,
        izin_id,
        nilai.jarak_m,
        nilai.hasil.sebagai_str(),
        konfirmasi,
        kode_sah,
        dicek_acak
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
         VALUES ('presensi', $1, NULL, $2, $3, $4, $5::text::peran)",
        id,
        konfirmasi,
        format!("absen_{}", q.jenis.teks()),
        pengguna.id,
        Peran::Mahasiswa.sebagai_str()
    )
    .execute(&mut *tx)
    .await?;
    // Audit tanpa koordinat mentah: lokasi hanya ada pada baris presensi (minimisasi data, UU 27/2022).
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: if q.jenis == JenisPresensi::Masuk {
                "absen_masuk"
            } else {
                "absen_pulang"
            },
            entitas: "presensi",
            entitas_id: Some(id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "berkas_id": berkas_id,
                "hasil": nilai.hasil.sebagai_str(),
                "jarak_m": nilai.jarak_m.map(f64::round),
                "memakai_izin_lokasi": izin_id.is_some(),
                "kode_sah": kode_sah,
                "dicek_acak": dicek_acak,
            })),
            alasan: None,
        },
    )
    .await?;
    // Tulis ke penyimpanan SEBELUM commit: bila gagal, baris presensi ikut batal dan tidak ada absen tanpa foto.
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &format!("presensi.{ekstensi}"))
        .await
    {
        tracing::error!(error = %e, "gagal menulis foto presensi ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await;
        return Err(e.into());
    }
    let (_, _, menit) = jadwal::waktu_wib(k.waktu);
    Ok((
        StatusCode::CREATED,
        Json(PresensiDto {
            id,
            tanggal: k.tanggal.to_string(),
            jenis: q.jenis.teks().into(),
            jam: jam(menit),
            hasil: nilai.hasil.sebagai_str().into(),
            konfirmasi: konfirmasi.into(),
            jarak_m: nilai.jarak_m.map(|j| (j * 10.0).round() / 10.0),
            akurasi_m: q.akurasi_m,
            sebab: sebab(nilai.sebab, kode_sah, dicek_acak),
            memakai_izin_lokasi: izin_id.is_some(),
            foto_tersedia: true,
            alasan: None,
        }),
    ))
}

// ---------------------------------------------------------------- baca

pub(super) fn wajib_baca(pengguna: &Pengguna, objek: &ObjekBerkas) -> Result<(), GalatApi> {
    let boleh = pengguna.peran.iter().any(|p| {
        PERAN_PEMBACA.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, objek)
    });
    if boleh {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Presensi ini di luar cakupan Anda. Presensi hanya dapat dibuka oleh mahasiswa pemiliknya, Mentor dan Dosen Pembimbingnya, Kaprodi, dan Biro Immersion.".into(),
        ))
    }
}

fn bulan_dari(teks: Option<&str>, hari_ini: NaiveDate) -> Result<NaiveDate, GalatApi> {
    match teks {
        None => Ok(hari_ini.with_day(1).unwrap_or(hari_ini)),
        Some(t) => NaiveDate::parse_from_str(&format!("{t}-01"), "%Y-%m-%d").map_err(|_| {
            GalatApi::DataTidakValid(
                "Bulan ditulis YYYY-MM, misalnya 2026-11. Perbaiki lalu muat ulang kalender."
                    .into(),
            )
        }),
    }
}

/// Kalender kehadiran satu bulan: presensi, izin, jadwal kerja, dan (untuk mahasiswa pemilik) keadaan absen hari ini.
#[utoipa::path(get, path = "/api/presensi/berkas/{id}", operation_id = "presensi_daftar",
    params(("id" = Uuid, Path, description = "ID berkas"), ParameterBulan), responses(
    (status = 200, body = DaftarPresensi),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 422, body = BodyGalat, description = "Bulan tidak valid"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
    Query(q): Query<ParameterBulan>,
) -> Result<Json<DaftarPresensi>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let mut db = status.db.acquire().await?;
    let k = muat_konteks(&mut db, berkas_id).await?;
    let awal = bulan_dari(q.bulan.as_deref(), k.tanggal)?;
    let akhir = if awal.month() == 12 {
        NaiveDate::from_ymd_opt(awal.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(awal.year(), awal.month() + 1, 1)
    }
    .unwrap_or(awal + Duration::days(31));

    let presensi = sqlx::query!(
        r#"SELECT p.id, to_char(p.tanggal, 'YYYY-MM-DD') AS "tanggal!", p.jenis::text AS "jenis!",
                  to_char(p.waktu AT TIME ZONE 'Asia/Jakarta', 'HH24:MI') AS "jam!",
                  p.hasil::text AS "hasil!", p.konfirmasi::text AS "konfirmasi!",
                  p.jarak_m::float8 AS "jarak_m?", p.akurasi_m::float8 AS "akurasi_m!",
                  COALESCE(t.radius_m, i.radius_m) AS "radius?", p.izin_id IS NOT NULL AS "izin!",
                  p.foto_dihapus_pada IS NULL AS "foto!", p.alasan, p.kode_sah, p.dicek_acak
           FROM presensi p
           LEFT JOIN titik_absen t ON t.id = p.titik_id
           LEFT JOIN izin_presensi i ON i.id = p.izin_id
           WHERE p.berkas_id = $1 AND p.tanggal >= $2 AND p.tanggal < $3
           ORDER BY p.tanggal, p.waktu"#,
        berkas_id,
        awal,
        akhir
    )
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .map(|p| PresensiDto {
        sebab: sebab(
            if p.hasil == "sesuai_titik" {
                None
            } else {
                geo::sebab_dari(p.jarak_m, p.radius, p.akurasi_m)
            },
            p.kode_sah,
            p.dicek_acak,
        ),
        id: p.id,
        tanggal: p.tanggal,
        jenis: p.jenis,
        jam: p.jam,
        hasil: p.hasil,
        konfirmasi: p.konfirmasi,
        jarak_m: p.jarak_m.map(|j| (j * 10.0).round() / 10.0),
        akurasi_m: p.akurasi_m,
        memakai_izin_lokasi: p.izin,
        foto_tersedia: p.foto,
        alasan: p.alasan,
    })
    .collect();
    let izin = sqlx::query!(
        r#"SELECT id, jenis::text AS "jenis!", to_char(tanggal, 'YYYY-MM-DD') AS "tanggal!",
                  status::text AS "status!", keterangan, lokasi_nama, alasan,
                  (kunci_bukti IS NOT NULL AND bukti_dihapus_pada IS NULL) AS "ada_bukti!"
           FROM izin_presensi WHERE berkas_id = $1 AND tanggal >= $2 AND tanggal < $3
           ORDER BY tanggal, diajukan_pada"#,
        berkas_id,
        awal,
        akhir
    )
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .map(|i| IzinDto {
        id: i.id,
        jenis: i.jenis,
        tanggal: i.tanggal,
        status: i.status,
        keterangan: i.keterangan,
        lokasi_nama: i.lokasi_nama,
        alasan: i.alasan,
        ada_bukti: i.ada_bukti,
    })
    .collect();

    let titik = match k.lowongan_id {
        Some(lowongan_id) => sqlx::query!(
            r#"SELECT nama, latitude::float8 AS "latitude!", longitude::float8 AS "longitude!", radius_m
               FROM titik_absen WHERE lowongan_id = $1 AND diverifikasi_pada IS NOT NULL ORDER BY nama, id"#,
            lowongan_id
        )
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .map(|t| TitikPresensi {
            nama: t.nama,
            latitude: t.latitude,
            longitude: t.longitude,
            radius_m: t.radius_m,
        })
        .collect(),
        None => Vec::new(),
    };
    let hari_ini = if wajib_pemilik(&pengguna, &objek, "absen").is_ok() {
        let masuk = k.periksa(JenisPresensi::Masuk);
        let pulang = k.periksa(JenisPresensi::Pulang);
        let alasan = if k.sudah_masuk && !k.sudah_pulang {
            pulang.as_ref().err()
        } else {
            masuk.as_ref().err()
        }
        .map(GalatApi::pesan);
        Some(HariIni {
            tanggal: k.tanggal.to_string(),
            jadwal_hari_ini: k
                .jadwal
                .as_deref()
                .map(|j| jadwal::ringkas_hari(j, k.hari))
                .unwrap_or_default(),
            dalam_jam_kerja: k.dalam_jam_kerja(),
            sudah_masuk: k.sudah_masuk,
            sudah_pulang: k.sudah_pulang,
            bisa_masuk: masuk.is_ok(),
            bisa_pulang: pulang.is_ok(),
            perlu_kode: k.perlu_kode(),
            alasan,
        })
    } else {
        None
    };
    Ok(Json(DaftarPresensi {
        berkas_id,
        bulan: format!("{:04}-{:02}", awal.year(), awal.month()),
        jadwal_kerja: k.jadwal,
        hari_ini,
        titik,
        presensi,
        izin,
    }))
}

// ---------------------------------------------------------------- foto

/// Tautan unduh foto presensi (5 menit), hanya untuk Mentor, Dosen Pembimbing, dan Biro Immersion dalam cakupannya.
/// Pembukaan dicatat di audit. Foto yang sudah melewati masa simpan dijawab 410.
#[utoipa::path(get, path = "/api/presensi/{id}/foto", operation_id = "presensi_foto",
    params(("id" = Uuid, Path, description = "ID presensi")), responses(
    (status = 200, body = TautanUnduh),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Peran atau cakupan tidak berhak melihat foto"),
    (status = 404, body = BodyGalat, description = "Presensi tidak ada"),
    (status = 410, body = BodyGalat, description = "Foto sudah dihapus setelah masa simpan"),
    (status = 503, body = BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn foto(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<TautanUnduh>, GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        return Err(GalatApi::LayananTidakTersedia);
    };
    let p = sqlx::query!(
        r#"SELECT berkas_id, kunci_foto, to_char(tanggal, 'YYYY-MM-DD') AS "tanggal!", jenis::text AS "jenis!",
                  foto_dihapus_pada IS NOT NULL AS "dihapus!"
           FROM presensi WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Presensi tidak ditemukan. Muat ulang kalender kehadiran.".into()))?;
    let objek = muat_objek_berkas(&status.db, p.berkas_id).await?;
    let peran = pengguna
        .peran
        .iter()
        .find(|x| PERAN_FOTO.contains(&x.peran) && peran_boleh_lihat_berkas(pengguna.id, x, &objek))
        .map(|x| x.peran)
        .ok_or_else(|| {
            GalatApi::Dilarang(
                "Foto presensi hanya dapat dilihat Mentor dan Dosen Pembimbing mahasiswa itu serta Biro Immersion. Foto wajah adalah data pribadi.".into(),
            )
        })?;
    if p.dihapus {
        return Err(GalatApi::SudahDihapus(
            "Foto ini sudah dihapus otomatis karena melewati masa simpan. Catatan presensinya (tanggal, jam, hasil) tetap ada.".into(),
        ));
    }
    let url = simpanan
        .url_unduh(&p.kunci_foto, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan foto presensi");
            GalatApi::LayananTidakTersedia
        })?;
    let ekstensi = p.kunci_foto.rsplit('.').next().unwrap_or("jpg");
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "lihat_foto_presensi",
            entitas: "presensi",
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
        nama: format!("presensi-{}-{}.{ekstensi}", p.tanggal, p.jenis),
    }))
}
