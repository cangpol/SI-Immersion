//! Laporan berkala sesuai Aturan Skema. Slot (jenis, nomor) DITURUNKAN dari `aturan_skema.jenis_laporan` dan penempatan
//! aktif, bukan di-hardcode per skema. Hanya mahasiswa pemilik yang mengunggah (unggah = pengajuan), Mentor memeriksa,
//! Dosen Pembimbing menerima. Aturan unggah sama dengan dokumen berkas; pemeriksaan isinya dipakai ulang dari
//! `berkas::dokumen`.

use std::collections::BTreeMap;

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgConnection};
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use super::logbook::{
    muat_konteks, pemilik, peran_pelaku, sebagai_dosen, sebagai_mentor, senin, wajib_baca,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::{
        berkas::{
            dokumen::{
                jenis_dari_isi, nama_tampil, nama_unduh, TautanUnduh, DETIK_TAUTAN, MAKS_BYTE,
            },
            pendaftaran::wajib_pemilik,
        },
        program::aturan::{Frekuensi, JenisLaporan},
    },
};

const UNGGAH_PER_MENIT: u32 = 20;
const MAKS_SLOT_PER_JENIS: i64 = 200;

pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/pelaksanaan/berkas/{id}/laporan", post(unggah))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

// ---------------------------------------------------------------------------------------------------------------
// Slot dari Aturan Skema

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotHitung {
    pub jenis: String,
    pub nomor: i32,
    pub mulai: NaiveDate,
    pub selesai: Option<NaiveDate>,
}

fn panjang_blok(f: Frekuensi) -> Option<i64> {
    match f {
        Frekuensi::Mingguan => Some(7),
        Frekuensi::DuaMingguan => Some(14),
        // Empat minggu berurutan, supaya batas blok tegas dan tidak bergantung panjang bulan kalender.
        Frekuensi::Bulanan => Some(28),
        Frekuensi::Sekali => None,
    }
}

/// Slot laporan yang sudah dimulai. Entri bernama "Logbook" dilewati karena logbook punya jalur sendiri (satu jalur).
/// Blok dihitung dari hari Senin pertama penempatan; slot baru muncul setelah periodenya dimulai.
pub fn hitung_slot(
    jenis: &[JenisLaporan],
    mulai: NaiveDate,
    selesai: Option<NaiveDate>,
    hari_ini: NaiveDate,
) -> Vec<SlotHitung> {
    let batas = selesai.map_or(hari_ini, |s| s.min(hari_ini));
    let awal = senin(mulai);
    let mut hasil: Vec<SlotHitung> = Vec::new();
    let mut dilihat: Vec<String> = Vec::new();
    for j in jenis {
        let nama = j.nama.trim();
        if nama.is_empty() || nama.to_lowercase().contains("logbook") {
            continue;
        }
        if dilihat.iter().any(|d| d == nama) {
            continue;
        }
        dilihat.push(nama.to_string());
        match panjang_blok(j.frekuensi) {
            None => {
                if mulai <= hari_ini {
                    hasil.push(SlotHitung {
                        jenis: nama.to_string(),
                        nomor: 1,
                        mulai,
                        selesai,
                    });
                }
            }
            Some(panjang) => {
                for n in 1..=MAKS_SLOT_PER_JENIS {
                    let start = awal + Duration::days((n - 1) * panjang);
                    if start > batas {
                        break;
                    }
                    hasil.push(SlotHitung {
                        jenis: nama.to_string(),
                        nomor: i32::try_from(n).unwrap_or(i32::MAX),
                        mulai: start,
                        selesai: Some(start + Duration::days(panjang - 1)),
                    });
                }
            }
        }
    }
    hasil
}

/// Tenggat: Senin 23.59 WIB sesudah periode berakhir. WIB = UTC+7, jadi 16:59:59 UTC pada hari Senin itu. Kosong bila
/// periode belum punya tanggal selesai.
fn tenggat(selesai: Option<NaiveDate>) -> Option<DateTime<Utc>> {
    let senin_berikut = senin(selesai?) + Duration::days(7);
    // `selesai` biasanya hari Minggu; bila tidak, tenggat tetap Senin setelah minggu yang memuat tanggal selesai.
    Some(senin_berikut.and_hms_opt(16, 59, 59)?.and_utc())
}

fn iso(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

// ---------------------------------------------------------------------------------------------------------------
// Bentuk keluaran

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusLaporan {
    /// Tidak ada barisnya: slot yang sudah dimulai tetapi belum pernah diunggah.
    BelumDiunggah,
    Diunggah,
    DiperiksaMentor,
    DiterimaPembimbing,
    Dikembalikan,
}

impl StatusLaporan {
    pub fn dari_str(s: &str) -> Option<Self> {
        Some(match s {
            "belum_diunggah" => Self::BelumDiunggah,
            "diunggah" => Self::Diunggah,
            "diperiksa_mentor" => Self::DiperiksaMentor,
            "diterima_pembimbing" => Self::DiterimaPembimbing,
            "dikembalikan" => Self::Dikembalikan,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BelumDiunggah => "Belum diunggah",
            Self::Diunggah => "Menunggu Mentor",
            Self::DiperiksaMentor => "Menunggu Dosen",
            Self::DiterimaPembimbing => "Diterima",
            Self::Dikembalikan => "Dikembalikan",
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct DokumenLaporan {
    pub versi: i32,
    pub nama_asli: String,
    pub jenis_isi: String,
    pub ukuran_byte: i32,
}

#[derive(Serialize, ToSchema)]
pub struct SlotLaporan {
    pub jenis: String,
    pub nomor: i32,
    pub periode_mulai: String,
    pub periode_selesai: Option<String>,
    pub laporan_id: Option<Uuid>,
    pub status: StatusLaporan,
    pub status_label: &'static str,
    /// Senin 23.59 WIB sesudah periode berakhir (UTC, ISO 8601); kosong bila periode belum punya tanggal selesai.
    pub tenggat: Option<String>,
    /// Lewat tenggat. Hanya penanda: laporan terlambat tetap bisa diunggah.
    pub terlambat: bool,
    /// Dokumen versi terbaru.
    pub dokumen: Option<DokumenLaporan>,
    pub alasan_kembali: Option<String>,
    /// `mentor_mitra` atau `dosen_pembimbing`.
    pub dikembalikan_oleh: Option<String>,
    /// Anda pemilik berkas dan boleh mengunggah (atau mengunggah ulang) sekarang.
    pub boleh_unggah: bool,
    pub boleh_periksa: bool,
    pub boleh_terima: bool,
    pub boleh_kembalikan: bool,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarLaporan {
    pub berkas_id: Uuid,
    /// Terbaru lebih dulu.
    pub slot: Vec<SlotLaporan>,
}

struct BarisLaporan {
    id: Uuid,
    status: StatusLaporan,
    selesai: Option<NaiveDate>,
    mulai: NaiveDate,
    pertama: DateTime<Utc>,
    diperiksa_oleh: Option<Uuid>,
    dokumen: DokumenLaporan,
    alasan: Option<String>,
    peran_kembali: Option<String>,
}

async fn muat_jenis(db: &mut PgConnection, berkas_id: Uuid) -> Result<Vec<JenisLaporan>, GalatApi> {
    let nilai = sqlx::query_scalar!(
        "SELECT a.jenis_laporan FROM berkas_immersion b
         JOIN program p ON p.id = b.program_id JOIN aturan_skema a ON a.id = p.aturan_skema_id
         WHERE b.id = $1",
        berkas_id
    )
    .fetch_optional(&mut *db)
    .await?;
    Ok(nilai
        .and_then(|v| serde_json::from_value::<Vec<JenisLaporan>>(v).ok())
        .unwrap_or_default())
}

async fn muat_daftar(
    koneksi: &mut PgConnection,
    pengguna: &Pengguna,
    berkas_id: Uuid,
    objek: &crate::auth::ObjekBerkas,
) -> Result<Vec<SlotLaporan>, GalatApi> {
    let ctx = muat_konteks(koneksi, berkas_id).await?;
    let sekarang = sqlx::query_scalar!(r#"SELECT now() AS "n!""#)
        .fetch_one(&mut *koneksi)
        .await?;
    let jenis = muat_jenis(koneksi, berkas_id).await?;
    let dihitung = match ctx.penempatan {
        Some((_, mulai, selesai)) => hitung_slot(&jenis, mulai, selesai, ctx.hari_ini),
        None => Vec::new(),
    };

    let baris = sqlx::query!(
        r#"SELECT l.id, l.jenis, l.nomor, l.periode_mulai, l.periode_selesai, l.status::text AS "status!",
                  l.pertama_diunggah_pada, l.diperiksa_oleh,
                  d.versi AS "versi!", d.nama_asli AS "nama_asli!", d.jenis_isi AS "jenis_isi!",
                  d.ukuran_byte AS "ukuran_byte!",
                  (SELECT r.alasan FROM riwayat_status r
                    WHERE r.entitas = 'laporan' AND r.entitas_id = l.id AND r.aksi = 'kembalikan'
                    ORDER BY r.id DESC LIMIT 1) AS "alasan?",
                  (SELECT r.peran::text FROM riwayat_status r
                    WHERE r.entitas = 'laporan' AND r.entitas_id = l.id AND r.aksi = 'kembalikan'
                    ORDER BY r.id DESC LIMIT 1) AS "peran_kembali?"
           FROM laporan l
           JOIN LATERAL (SELECT versi, nama_asli, jenis_isi, ukuran_byte FROM laporan_dokumen
                          WHERE laporan_id = l.id ORDER BY versi DESC LIMIT 1) d ON true
           WHERE l.berkas_id = $1"#,
        berkas_id
    )
    .fetch_all(&mut *koneksi)
    .await?;

    let mut ada: BTreeMap<(String, i32), BarisLaporan> = BTreeMap::new();
    for b in baris {
        let Some(status) = StatusLaporan::dari_str(&b.status) else {
            continue;
        };
        ada.insert(
            (b.jenis.clone(), b.nomor),
            BarisLaporan {
                id: b.id,
                status,
                selesai: b.periode_selesai,
                mulai: b.periode_mulai,
                pertama: b.pertama_diunggah_pada,
                diperiksa_oleh: b.diperiksa_oleh,
                dokumen: DokumenLaporan {
                    versi: b.versi,
                    nama_asli: b.nama_asli,
                    jenis_isi: b.jenis_isi,
                    ukuran_byte: b.ukuran_byte,
                },
                alasan: b.alasan,
                peran_kembali: b.peran_kembali,
            },
        );
    }

    // Slot hitungan ditambah baris yang sudah ada (mis. Aturan Skema berubah sesudah laporan dibuat).
    let mut kunci: BTreeMap<(String, i32), (NaiveDate, Option<NaiveDate>)> = BTreeMap::new();
    for s in &dihitung {
        kunci.insert((s.jenis.clone(), s.nomor), (s.mulai, s.selesai));
    }
    for ((j, n), b) in &ada {
        kunci.insert((j.clone(), *n), (b.mulai, b.selesai));
    }
    let mut slot: Vec<SlotLaporan> = Vec::new();
    let mentor = sebagai_mentor(pengguna, objek);
    let dosen = sebagai_dosen(pengguna, objek);
    let boleh_isi = pemilik(pengguna, objek) && ctx.berkas_berjalan && ctx.penempatan.is_some();
    for ((j, n), (mulai, selesai)) in kunci {
        let batas = tenggat(selesai);
        let baris = ada.remove(&(j.clone(), n));
        let (laporan_id, status, terlambat, dokumen, alasan, peran_kembali, diperiksa_oleh) =
            match baris {
                Some(b) => (
                    Some(b.id),
                    b.status,
                    batas.is_some_and(|t| b.pertama > t),
                    Some(b.dokumen),
                    if b.status == StatusLaporan::Dikembalikan {
                        b.alasan
                    } else {
                        None
                    },
                    if b.status == StatusLaporan::Dikembalikan {
                        b.peran_kembali
                    } else {
                        None
                    },
                    b.diperiksa_oleh,
                ),
                None => (
                    None,
                    StatusLaporan::BelumDiunggah,
                    batas.is_some_and(|t| sekarang > t),
                    None,
                    None,
                    None,
                    None,
                ),
            };
        slot.push(SlotLaporan {
            jenis: j,
            nomor: n,
            periode_mulai: mulai.to_string(),
            periode_selesai: selesai.map(|d| d.to_string()),
            laporan_id,
            status,
            status_label: status.label(),
            tenggat: batas.map(iso),
            terlambat,
            dokumen,
            alasan_kembali: alasan,
            dikembalikan_oleh: peran_kembali,
            boleh_unggah: boleh_isi
                && matches!(
                    status,
                    StatusLaporan::BelumDiunggah | StatusLaporan::Dikembalikan
                ),
            boleh_periksa: mentor && status == StatusLaporan::Diunggah,
            boleh_terima: dosen
                && status == StatusLaporan::DiperiksaMentor
                && diperiksa_oleh != Some(pengguna.id),
            boleh_kembalikan: (mentor && status == StatusLaporan::Diunggah)
                || (dosen && status == StatusLaporan::DiperiksaMentor),
        });
    }
    slot.sort_by(|a, b| {
        b.periode_mulai
            .cmp(&a.periode_mulai)
            .then_with(|| a.jenis.cmp(&b.jenis))
    });
    Ok(slot)
}

/// Daftar slot laporan sebuah berkas menurut Aturan Skema programnya: yang belum diunggah, yang sedang diperiksa, dan
/// yang sudah diterima, lengkap dengan tenggat dan aksi yang boleh Anda lakukan.
#[utoipa::path(get, path = "/api/pelaksanaan/berkas/{id}/laporan", operation_id = "laporan_daftar",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DaftarLaporan),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DaftarLaporan>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let mut koneksi = status.db.acquire().await?;
    Ok(Json(DaftarLaporan {
        berkas_id,
        slot: muat_daftar(&mut koneksi, &pengguna, berkas_id, &objek).await?,
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Riwayat dan audit

#[allow(clippy::too_many_arguments)]
async fn catat(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    id: Uuid,
    dari: Option<&str>,
    ke: &str,
    aksi: &str,
    peran: Peran,
    alasan: Option<&str>,
    rincian: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('laporan', $1, $2, $3, $4, $5, $6::text::peran, $7)",
        id,
        dari,
        ke,
        aksi,
        pengguna.id,
        peran.sebagai_str(),
        alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: &format!("{aksi}_laporan"),
            entitas: "laporan",
            entitas_id: Some(id),
            peran: Some(peran),
            nilai_lama: dari.map(|d| json!({ "status": d })),
            nilai_baru: Some(rincian),
            alasan,
        },
    )
    .await
}

// ---------------------------------------------------------------------------------------------------------------
// Unggah

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterLaporan {
    /// Nama jenis laporan persis seperti pada daftar slot, mis. `Laporan Riset`.
    pub jenis: String,
    /// Nomor slot (mulai dari 1).
    pub nomor: i32,
    /// Nama berkas asli untuk ditampilkan (opsional).
    pub nama: Option<String>,
}

/// Mengunggah laporan sebagai isi mentah permintaan; unggahan inilah pengajuannya. Hanya mahasiswa pemilik, hanya saat
/// berkas dalam pelaksanaan, hanya untuk slot menurut Aturan Skema yang sudah dimulai, dan hanya bila slot belum pernah
/// diunggah atau sedang dikembalikan (unggah ulang membuat versi baru dan mulai lagi dari Mentor).
#[utoipa::path(post, path = "/api/pelaksanaan/berkas/{id}/laporan", operation_id = "laporan_unggah",
    params(("id" = Uuid, Path, description = "ID berkas"), ParameterLaporan),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses(
    (status = 201, body = SlotLaporan),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Laporan sudah diunggah atau berkas tidak sedang berjalan"),
    (status = 413, body = crate::error::BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = crate::error::BodyGalat, description = "Slot atau isi berkas tidak valid"),
    (status = 503, body = crate::error::BodyGalat, description = "Penyimpanan berkas belum tersedia"),
))]
pub async fn unggah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    Query(q): Query<ParameterLaporan>,
    isi: Bytes,
) -> Result<(StatusCode, Json<SlotLaporan>), GalatApi> {
    let Some(simpanan) = status.penyimpanan.clone() else {
        tracing::error!("unggah laporan ditolak: penyimpanan S3 belum dikonfigurasi");
        return Err(GalatApi::LayananTidakTersedia);
    };
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_pemilik(&pengguna, &objek, "mengunggah laporan")?;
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
            "Jenis berkas tidak didukung. Unggah laporan sebagai PDF, PNG, atau JPEG (maksimal 5 MB).".into(),
        ));
    };
    let jenis = q.jenis.trim().to_string();
    let nama_asli = nama_tampil(q.nama.as_deref(), &format!("laporan.{ekstensi}"));
    let sha = Sha256::digest(&isi).to_vec();
    let ukuran = i32::try_from(isi.len()).map_err(|_| GalatApi::IsiTerlaluBesar)?;

    let mut tx = status.db.begin().await?;
    // Kunci berkas supaya dua perangkat tidak mengunggah slot yang sama bersamaan.
    sqlx::query!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let ctx = muat_konteks(&mut tx, berkas_id).await?;
    if !ctx.berkas_berjalan {
        return Err(GalatApi::UrutanTidakSah(
            "Laporan diunggah selama berkas Anda dalam pelaksanaan (Tahap 5 sampai 6). Berkas Anda belum atau tidak lagi berada di tahap itu.".into(),
        ));
    }
    let Some((penempatan_id, mulai, selesai)) = ctx.penempatan else {
        return Err(GalatApi::UrutanTidakSah(
            "Belum ada penempatan aktif untuk berkas Anda, sehingga belum ada laporan yang bisa diunggah. Hubungi Biro Immersion.".into(),
        ));
    };

    let ada = sqlx::query!(
        r#"SELECT id, status::text AS "status!" FROM laporan WHERE berkas_id = $1 AND jenis = $2 AND nomor = $3 FOR UPDATE"#,
        berkas_id,
        jenis,
        q.nomor
    )
    .fetch_optional(&mut *tx)
    .await?;
    let (laporan_id, dari) = match ada {
        Some(l) => {
            if l.status != "dikembalikan" {
                return Err(GalatApi::UrutanTidakSah(
                    "Laporan ini sudah diunggah dan sedang diperiksa atau sudah diterima, sehingga tidak bisa diunggah lagi. Unggah ulang hanya bisa dilakukan setelah laporan dikembalikan kepada Anda.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE laporan SET status = 'diunggah', diperiksa_pada = NULL, diperiksa_oleh = NULL,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                l.id
            )
            .execute(&mut *tx)
            .await?;
            (l.id, Some("dikembalikan"))
        }
        None => {
            let jenis_aturan = muat_jenis(&mut tx, berkas_id).await?;
            let slot = hitung_slot(&jenis_aturan, mulai, selesai, ctx.hari_ini)
                .into_iter()
                .find(|s| s.jenis == jenis && s.nomor == q.nomor)
                .ok_or_else(|| {
                    GalatApi::DataTidakValid(format!(
                        "Laporan \"{jenis}\" nomor {} tidak ada pada Aturan Skema program Anda atau periodenya belum dimulai. Pilih slot dari daftar laporan.",
                        q.nomor
                    ))
                })?;
            let id = sqlx::query_scalar!(
                "INSERT INTO laporan (berkas_id, penempatan_id, jenis, nomor, periode_mulai, periode_selesai)
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
                berkas_id,
                penempatan_id,
                slot.jenis,
                slot.nomor,
                slot.mulai,
                slot.selesai
            )
            .fetch_one(&mut *tx)
            .await?;
            (id, None)
        }
    };

    let versi_dok = sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(versi), 0) + 1 AS "v!" FROM laporan_dokumen WHERE laporan_id = $1"#,
        laporan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let kunci = format!("laporan/{berkas_id}/{}", Uuid::new_v4());
    sqlx::query!(
        "INSERT INTO laporan_dokumen (laporan_id, versi, kunci_objek, nama_asli, jenis_isi, ukuran_byte, sha256, diunggah_oleh)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        laporan_id,
        versi_dok,
        kunci,
        nama_asli,
        jenis_isi,
        ukuran,
        sha,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    catat(
        &mut tx,
        &konteks,
        &pengguna,
        laporan_id,
        dari,
        "diunggah",
        "unggah",
        Peran::Mahasiswa,
        None,
        json!({ "status": "diunggah", "jenis": jenis, "nomor": q.nomor, "versi_dokumen": versi_dok,
                "jenis_isi": jenis_isi, "ukuran_byte": ukuran }),
    )
    .await?;
    let slot = muat_daftar(&mut tx, &pengguna, berkas_id, &objek)
        .await?
        .into_iter()
        .find(|s| s.laporan_id == Some(laporan_id))
        .ok_or(GalatApi::Internal)?;

    // Tulis ke penyimpanan SEBELUM commit: bila gagal, baris metadata ikut batal dan tidak ada dokumen "hantu".
    if let Err(e) = simpanan
        .simpan(&kunci, isi, jenis_isi, &nama_unduh(&nama_asli))
        .await
    {
        tracing::error!(error = %e, "gagal menulis laporan ke penyimpanan");
        return Err(GalatApi::LayananTidakTersedia);
    }
    if let Err(e) = tx.commit().await {
        let _ = simpanan.hapus(&kunci).await;
        return Err(e.into());
    }
    Ok((StatusCode::CREATED, Json(slot)))
}

// ---------------------------------------------------------------------------------------------------------------
// Aksi pemeriksa

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiLaporan {
    /// Mentor Mitra memeriksa laporan yang diunggah.
    Periksa,
    /// Dosen Pembimbing menerima laporan yang sudah diperiksa Mentor; laporan lalu terkunci.
    Terima,
    /// Mentor (saat diunggah) atau Dosen (saat diperiksa) mengembalikan ke mahasiswa; alasan wajib.
    Kembalikan,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiLaporan {
    pub aksi: AksiLaporan,
    pub alasan: Option<String>,
}

/// Menjalankan satu aksi pemeriksa pada laporan. Aksi divalidasi terhadap status, peran, dan cakupan.
#[utoipa::path(post, path = "/api/pelaksanaan/laporan/{id}/aksi", operation_id = "laporan_aksi",
    params(("id" = Uuid, Path, description = "ID laporan")), request_body = BodyAksiLaporan, responses(
    (status = 200, body = SlotLaporan),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran bukan pemilik langkah ini atau di luar cakupan"),
    (status = 404, body = crate::error::BodyGalat, description = "Laporan tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sesuai status laporan"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan pengembalian belum ditulis"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiLaporan>,
) -> Result<Json<SlotLaporan>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let l = sqlx::query!(
        r#"SELECT berkas_id, status::text AS "status!", diperiksa_oleh FROM laporan WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Laporan tidak ditemukan. Muat ulang daftar laporan.".into()))?;
    let objek = muat_objek_berkas(&mut *tx, l.berkas_id).await?;
    // Cakupan dulu: orang di luar cakupan menerima 403 apa pun aksinya.
    wajib_baca(&pengguna, &objek)?;
    let mentor = sebagai_mentor(&pengguna, &objek);
    let dosen = sebagai_dosen(&pengguna, &objek);

    match b.aksi {
        AksiLaporan::Periksa => {
            if !mentor {
                return Err(GalatApi::Dilarang(
                    "Hanya Mentor Mitra yang membimbing mahasiswa ini yang dapat memeriksa laporan. Pemeriksaan tidak bisa dilakukan atas nama Mentor.".into(),
                ));
            }
            if l.status != "diunggah" {
                return Err(GalatApi::UrutanTidakSah(
                    "Laporan ini tidak sedang menunggu pemeriksaan Mentor. Muat ulang antrean untuk melihat status terbarunya.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE laporan SET status = 'diperiksa_mentor', diperiksa_pada = now(), diperiksa_oleh = $2,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id,
                pengguna.id
            )
            .execute(&mut *tx)
            .await?;
            catat(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                Some("diunggah"),
                "diperiksa_mentor",
                "periksa",
                Peran::MentorMitra,
                None,
                json!({ "status": "diperiksa_mentor" }),
            )
            .await?;
        }
        AksiLaporan::Terima => {
            if !dosen {
                return Err(GalatApi::Dilarang(
                    "Hanya Dosen Pembimbing mahasiswa ini yang dapat menerima laporan. Penerimaan tidak bisa dilakukan atas nama Dosen.".into(),
                ));
            }
            if l.status != "diperiksa_mentor" {
                return Err(GalatApi::UrutanTidakSah(
                    "Laporan ini belum diperiksa Mentor atau sudah diterima. Dosen baru dapat menerima setelah Mentor memeriksa.".into(),
                ));
            }
            if l.diperiksa_oleh == Some(pengguna.id) {
                return Err(GalatApi::Dilarang(
                    "Anda sendiri yang memeriksa laporan ini sebagai Mentor, sehingga tidak boleh menerimanya juga. Minta Dosen Pembimbing lain atau pihak yang berwenang.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE laporan SET status = 'diterima_pembimbing', diterima_pada = now(), diterima_oleh = $2,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id,
                pengguna.id
            )
            .execute(&mut *tx)
            .await?;
            catat(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                Some("diperiksa_mentor"),
                "diterima_pembimbing",
                "terima",
                Peran::DosenPembimbing,
                None,
                json!({ "status": "diterima_pembimbing" }),
            )
            .await?;
        }
        AksiLaporan::Kembalikan => {
            if !mentor && !dosen {
                return Err(GalatApi::Dilarang(
                    "Hanya Mentor atau Dosen Pembimbing mahasiswa ini yang dapat mengembalikan laporan.".into(),
                ));
            }
            let (peran, dari) = match l.status.as_str() {
                "diunggah" if mentor => (Peran::MentorMitra, "diunggah"),
                "diperiksa_mentor" if dosen => (Peran::DosenPembimbing, "diperiksa_mentor"),
                "diunggah" | "diperiksa_mentor" => {
                    return Err(GalatApi::Dilarang(
                        "Pada tahap ini giliran pemeriksa lain: Mentor memeriksa laporan yang baru diunggah, Dosen memeriksa yang sudah diperiksa Mentor.".into(),
                    ))
                }
                _ => {
                    return Err(GalatApi::UrutanTidakSah(
                        "Laporan ini tidak sedang menunggu pemeriksaan sehingga tidak bisa dikembalikan. Laporan yang sudah diterima terkunci.".into(),
                    ))
                }
            };
            let alasan = b.alasan.as_deref().map(str::trim).unwrap_or("");
            if alasan.is_empty() || alasan.chars().count() > 1000 {
                return Err(GalatApi::DataTidakValid(
                    "Tulis alasan pengembalian (1 sampai 1000 karakter) agar mahasiswa tahu bagian mana yang perlu diperbaiki.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE laporan SET status = 'dikembalikan', diperiksa_pada = NULL, diperiksa_oleh = NULL,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id
            )
            .execute(&mut *tx)
            .await?;
            catat(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                Some(dari),
                "dikembalikan",
                "kembalikan",
                peran,
                Some(alasan),
                json!({ "status": "dikembalikan" }),
            )
            .await?;
        }
    }
    let slot = muat_daftar(&mut tx, &pengguna, l.berkas_id, &objek)
        .await?
        .into_iter()
        .find(|s| s.laporan_id == Some(id))
        .ok_or(GalatApi::Internal)?;
    tx.commit().await?;
    Ok(Json(slot))
}

// ---------------------------------------------------------------------------------------------------------------
// Unduh

/// Memberi tautan unduh bertanda tangan (5 menit) untuk dokumen terbaru laporan, setelah cakupan diperiksa.
/// Pembukaan dicatat di audit.
#[utoipa::path(get, path = "/api/pelaksanaan/laporan/{id}/unduh", operation_id = "laporan_unduh",
    params(("id" = Uuid, Path, description = "ID laporan")), responses(
    (status = 200, body = TautanUnduh),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Laporan tidak ada"),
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
        "SELECT l.berkas_id, d.kunci_objek, d.nama_asli, d.versi
         FROM laporan l
         JOIN LATERAL (SELECT kunci_objek, nama_asli, versi FROM laporan_dokumen
                        WHERE laporan_id = l.id ORDER BY versi DESC LIMIT 1) d ON true
         WHERE l.id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Laporan tidak ditemukan. Muat ulang daftar laporan.".into())
    })?;
    let objek = muat_objek_berkas(&status.db, d.berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let url = simpanan
        .url_unduh(&d.kunci_objek, DETIK_TAUTAN)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "gagal membuat tautan unduh laporan");
            GalatApi::LayananTidakTersedia
        })?;
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unduh_laporan",
            entitas: "laporan",
            entitas_id: Some(id),
            peran: peran_pelaku(&pengguna, &objek),
            nilai_lama: None,
            nilai_baru: Some(json!({ "versi_dokumen": d.versi })),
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

    fn tgl(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn jenis(nama: &str, f: Frekuensi) -> JenisLaporan {
        JenisLaporan {
            nama: nama.into(),
            frekuensi: f,
        }
    }

    #[test]
    fn slot_mengikuti_frekuensi_dan_baru_muncul_setelah_dimulai() {
        // Penempatan mulai Rabu 2026-10-07; Senin pertamanya 2026-10-05. Hari ini Rabu 2026-11-04 (5 minggu kemudian).
        let aturan = [
            jenis("Laporan Mingguan", Frekuensi::Mingguan),
            jenis("Progress", Frekuensi::DuaMingguan),
            jenis("Laporan Bulanan", Frekuensi::Bulanan),
            jenis("Laporan Akhir", Frekuensi::Sekali),
        ];
        let s = hitung_slot(
            &aturan,
            tgl("2026-10-07"),
            Some(tgl("2027-03-31")),
            tgl("2026-11-04"),
        );
        let per = |nama: &str| s.iter().filter(|x| x.jenis == nama).collect::<Vec<_>>();
        assert_eq!(per("Laporan Mingguan").len(), 5); // 5, 12, 19, 26 Okt dan 2 Nov
        assert_eq!(per("Progress").len(), 3); // 5 Okt, 19 Okt, 2 Nov
        let bulanan = per("Laporan Bulanan");
        assert_eq!(bulanan.len(), 2); // 5 Okt dan 2 Nov
        assert_eq!(bulanan[0].selesai, Some(tgl("2026-11-01")));
        let akhir = per("Laporan Akhir");
        assert_eq!(akhir.len(), 1);
        assert_eq!(
            (akhir[0].nomor, akhir[0].mulai, akhir[0].selesai),
            (1, tgl("2026-10-07"), Some(tgl("2027-03-31")))
        );
        // Belum dimulai: tidak ada slot sama sekali.
        assert!(hitung_slot(&aturan, tgl("2026-10-07"), None, tgl("2026-10-01")).is_empty());
    }

    #[test]
    fn logbook_dan_nama_ganda_dilewati_dan_penempatan_berakhir_membatasi_slot() {
        let aturan = [
            jenis("Logbook", Frekuensi::Mingguan),
            jenis("logbook mingguan", Frekuensi::Mingguan),
            jenis("Laporan", Frekuensi::Mingguan),
            jenis("Laporan", Frekuensi::Bulanan),
            jenis("  ", Frekuensi::Sekali),
        ];
        // Penempatan berakhir 2026-10-18 padahal hari ini jauh sesudahnya: slot berhenti di minggu terakhir penempatan.
        let s = hitung_slot(
            &aturan,
            tgl("2026-10-05"),
            Some(tgl("2026-10-18")),
            tgl("2027-01-01"),
        );
        assert_eq!(s.len(), 2);
        assert!(s
            .iter()
            .all(|x| x.jenis == "Laporan" && x.selesai.is_some()));
    }

    #[test]
    fn tenggat_adalah_senin_2359_wib_setelah_periode_berakhir() {
        // Periode berakhir Minggu 2026-11-01 -> tenggat Senin 2026-11-02 23:59:59 WIB = 16:59:59 UTC.
        assert_eq!(
            iso(tenggat(Some(tgl("2026-11-01"))).unwrap()),
            "2026-11-02T16:59:59Z"
        );
        assert!(tenggat(None).is_none());
    }
}
