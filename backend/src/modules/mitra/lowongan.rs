//! Lowongan dan titik absen (M3). PIC Mitra menyusun lowongan dan menandai titik absen di peta untuk mitranya
//! sendiri; Staf Biro Immersion memverifikasi tiap titik lalu mempublikasikan. Tidak ada "input atas nama".
//! Lowongan hanya bisa dibuat, diajukan, dan dipublikasikan bila mitra punya PKS yang berlaku hari ini
//! (dijaga juga oleh trigger database `wajibkan_pks_aktif`; pemeriksaan di sini memberi pesan yang jelas).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::{IntoParams, ToSchema};

use super::{
    cakupan_mitra,
    transisi::{self, cari, label_status, Perpindahan, LOWONGAN},
    wajib_lihat_mitra,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::presensi::jadwal::{self, SlotJadwal},
};

const PERAN_PIC: [Peran; 1] = [Peran::PicMitra];
const PERAN_STAF: [Peran; 1] = [Peran::StafBiroImmersion];
const RADIUS_BAWAAN: i32 = 100;

// ---------------------------------------------------------------- DTO

#[derive(Serialize, ToSchema)]
pub struct TitikDto {
    pub id: Uuid,
    pub nama: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: i32,
    pub terverifikasi: bool,
    /// Waktu verifikasi (ISO 8601), kosong bila belum diverifikasi.
    pub diverifikasi_pada: Option<String>,
    /// Aksi yang boleh Anda lakukan pada titik ini: `verifikasi`, `ubah`, `hapus`.
    pub aksi_tersedia: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct RingkasanLowongan {
    pub id: Uuid,
    pub mitra_id: Uuid,
    pub mitra: String,
    pub skema: String,
    pub periode: String,
    pub judul: String,
    pub kuota: i32,
    pub status: String,
    pub status_label: String,
    pub jumlah_titik: i64,
    pub titik_terverifikasi: i64,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanLowongan {
    pub lowongan: Vec<RingkasanLowongan>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

#[derive(Serialize, ToSchema)]
pub struct DetailLowongan {
    pub id: Uuid,
    pub mitra_id: Uuid,
    pub mitra: String,
    pub program_id: Uuid,
    pub skema: String,
    pub periode: String,
    pub judul: String,
    pub deskripsi: Option<String>,
    pub kompetensi: Option<String>,
    pub kuota: i32,
    pub lokasi: Option<String>,
    /// Hari dan jam kerja (WIB) tempat mahasiswa boleh absen; kosong bila belum ditetapkan. Disalin beku ke
    /// Learning Agreement saat LA dibuat.
    pub jadwal_kerja: Option<Vec<SlotJadwal>>,
    /// Rupiah per bulan; kosong bila belum diumumkan.
    pub uang_saku: Option<i64>,
    /// Absen di tempat ini memakai kode yang berganti di layar; tanpa kode menunggu Mentor.
    pub wajib_kode_absen: bool,
    /// Boleh mengubah kewajiban kode absen (Staf Biro Immersion).
    pub boleh_atur_kode_absen: bool,
    pub status: String,
    pub status_label: String,
    /// Alasan pengembalian terakhir dari Staf Biro (hanya bila lowongan dikembalikan ke Draf).
    pub alasan_pengembalian: Option<String>,
    pub pks_berlaku: bool,
    pub titik: Vec<TitikDto>,
    /// Aksi yang boleh Anda lakukan sekarang. Hanya petunjuk tampilan; server memeriksa ulang.
    pub aksi_tersedia: Vec<String>,
    /// Boleh menambah atau mengubah isi dan titik (PIC mitra ini, status Draf).
    pub boleh_ubah: bool,
    pub mentor_id: Option<Uuid>,
    /// Nama Mentor lowongan; kosong bila belum ditautkan.
    pub mentor: Option<String>,
    pub mentor_aktif: bool,
    /// Boleh menautkan atau mengganti Mentor (PIC mitra ini, status apa pun).
    pub boleh_tautkan_mentor: bool,
}

// ---------------------------------------------------------------- akses

fn pic_dari(p: &Pengguna, mitra_id: Uuid) -> bool {
    p.peran
        .iter()
        .any(|x| x.peran == Peran::PicMitra && x.cakupan == Cakupan::Mitra(mitra_id))
}

fn wajib_pic(p: &Pengguna, mitra_id: Uuid) -> Result<(), GalatApi> {
    if pic_dari(p, mitra_id) {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Hanya PIC dari mitra pemilik lowongan ini yang dapat mengubahnya. Tidak ada input atas nama.".into(),
        ))
    }
}

async fn pks_berlaku(db: &mut PgConnection, mitra_id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT 1 FROM pks WHERE mitra_id = $1 AND status = 'berlaku'
               AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN tanggal_mulai AND tanggal_berakhir
           ) AS "ada!""#,
        mitra_id
    )
    .fetch_one(db)
    .await
}

const PESAN_PKS: &str = "mitra belum memiliki PKS yang berlaku hari ini; minta Biro Kerja Sama menerbitkan atau memperpanjang PKS";

// ---------------------------------------------------------------- baca

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterLowongan {
    pub halaman: Option<i64>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<i64>,
    /// Batasi pada satu mitra.
    pub mitra_id: Option<Uuid>,
    /// Batasi pada satu status (draf, diajukan, dipublikasikan, penuh, ditutup).
    pub status: Option<String>,
}

/// Daftar lowongan. PIC Mitra hanya melihat milik mitranya.
#[utoipa::path(get, path = "/api/lowongan", operation_id = "daftar_lowongan", params(ParameterLowongan), responses(
    (status = 200, body = HalamanLowongan),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterLowongan>,
) -> Result<Json<HalamanLowongan>, GalatApi> {
    let batas = cakupan_mitra(&pengguna)?;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(20).clamp(1, 50);
    let status_q = q.status.as_deref().filter(|s| !s.is_empty());
    if let Some(s) = status_q {
        if !["draf", "diajukan", "dipublikasikan", "penuh", "ditutup"].contains(&s) {
            return Err(GalatApi::DataTidakValid(format!(
                "Status \"{s}\" tidak dikenal. Pilih draf, diajukan, dipublikasikan, penuh, atau ditutup."
            )));
        }
    }

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM lowongan l
           WHERE ($1::uuid[] IS NULL OR l.mitra_id = ANY($1))
             AND ($2::uuid IS NULL OR l.mitra_id = $2)
             AND ($3::text IS NULL OR l.status::text = $3)"#,
        batas.as_deref(),
        q.mitra_id,
        status_q
    )
    .fetch_one(&status.db)
    .await?;
    let baris = sqlx::query!(
        r#"SELECT l.id, l.mitra_id, m.nama AS mitra, s.nama AS skema, pe.nama AS periode, l.judul, l.kuota,
                  l.status::text AS "status!",
                  (SELECT count(*) FROM titik_absen t WHERE t.lowongan_id = l.id) AS "titik!",
                  (SELECT count(*) FROM titik_absen t WHERE t.lowongan_id = l.id AND t.diverifikasi_pada IS NOT NULL) AS "terverifikasi!"
           FROM lowongan l
           JOIN mitra m ON m.id = l.mitra_id
           JOIN program pr ON pr.id = l.program_id
           JOIN skema s ON s.id = pr.skema_id
           JOIN periode pe ON pe.id = pr.periode_id
           WHERE ($1::uuid[] IS NULL OR l.mitra_id = ANY($1))
             AND ($2::uuid IS NULL OR l.mitra_id = $2)
             AND ($3::text IS NULL OR l.status::text = $3)
           ORDER BY l.dibuat_pada DESC, l.id
           LIMIT $4 OFFSET $5"#,
        batas.as_deref(),
        q.mitra_id,
        status_q,
        ukuran,
        (halaman - 1).saturating_mul(ukuran)
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(HalamanLowongan {
        lowongan: baris
            .into_iter()
            .map(|r| RingkasanLowongan {
                id: r.id,
                mitra_id: r.mitra_id,
                mitra: r.mitra,
                skema: r.skema,
                periode: r.periode,
                judul: r.judul,
                kuota: r.kuota,
                status_label: label_status(&r.status),
                status: r.status,
                jumlah_titik: r.titik,
                titik_terverifikasi: r.terverifikasi,
            })
            .collect(),
        total,
        halaman,
        ukuran,
    }))
}

async fn muat_detail(
    db: &PgPool,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<DetailLowongan, GalatApi> {
    let l = sqlx::query!(
        r#"SELECT l.id, l.mitra_id, m.nama AS mitra, l.program_id, s.nama AS skema, pe.nama AS periode,
                  l.judul, l.deskripsi, l.kompetensi, l.kuota, l.lokasi, l.uang_saku::int8 AS "uang_saku?", l.wajib_kode_absen, l.jadwal_kerja AS "jadwal_kerja?", l.status::text AS "status!",
                  l.mentor_id, men.nama AS "mentor?", mentor_aktif(l.mentor_id, l.mitra_id) AS "mentor_aktif!"
           FROM lowongan l
           LEFT JOIN pengguna men ON men.id = l.mentor_id
           JOIN mitra m ON m.id = l.mitra_id
           JOIN program pr ON pr.id = l.program_id
           JOIN skema s ON s.id = pr.skema_id
           JOIN periode pe ON pe.id = pr.periode_id
           WHERE l.id = $1"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Lowongan tidak ditemukan.".into()))?;
    wajib_lihat_mitra(pengguna, l.mitra_id)?;

    let pic = pic_dari(pengguna, l.mitra_id);
    let staf = pengguna
        .peran
        .iter()
        .any(|p| p.peran == Peran::StafBiroImmersion);
    let boleh_ubah = pic && l.status == "draf";

    let titik = sqlx::query!(
        r#"SELECT id, nama, latitude::float8 AS "latitude!", longitude::float8 AS "longitude!", radius_m,
                  diverifikasi_pada IS NOT NULL AS "terverifikasi!",
                  to_char(diverifikasi_pada AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD"T"HH24:MI:SS') AS diverifikasi_pada
           FROM titik_absen WHERE lowongan_id = $1 ORDER BY nama, id"#,
        id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|t| {
        let mut aksi = Vec::new();
        if boleh_ubah {
            aksi.push("ubah".to_string());
            aksi.push("hapus".to_string());
        }
        if staf && l.status == "diajukan" && !t.terverifikasi {
            aksi.push("verifikasi".to_string());
        }
        TitikDto {
            id: t.id,
            nama: t.nama,
            latitude: t.latitude,
            longitude: t.longitude,
            radius_m: t.radius_m,
            terverifikasi: t.terverifikasi,
            diverifikasi_pada: t.diverifikasi_pada,
            aksi_tersedia: aksi,
        }
    })
    .collect();

    let alasan_pengembalian = if l.status == "draf" {
        sqlx::query_scalar!(
            "SELECT CASE WHEN aksi = 'kembalikan' THEN alasan END FROM riwayat_status
             WHERE entitas = 'lowongan' AND entitas_id = $1 AND aksi NOT IN ('tautkan_mentor', 'lepas_mentor')
             ORDER BY id DESC LIMIT 1",
            id
        )
        .fetch_optional(db)
        .await?
        .flatten()
    } else {
        None
    };

    let mut aksi_tersedia: Vec<String> = Vec::new();
    for peran in [Peran::PicMitra, Peran::StafBiroImmersion] {
        let punya = if peran == Peran::PicMitra { pic } else { staf };
        if punya {
            aksi_tersedia.extend(
                transisi::aksi_untuk(LOWONGAN, &l.status, peran)
                    .into_iter()
                    .map(String::from),
            );
        }
    }
    let pks_ok = pks_berlaku(&mut *db.acquire().await?, l.mitra_id).await?;

    Ok(DetailLowongan {
        id: l.id,
        mitra_id: l.mitra_id,
        mitra: l.mitra,
        program_id: l.program_id,
        skema: l.skema,
        periode: l.periode,
        judul: l.judul,
        deskripsi: l.deskripsi,
        kompetensi: l.kompetensi,
        kuota: l.kuota,
        lokasi: l.lokasi,
        jadwal_kerja: l.jadwal_kerja.as_ref().and_then(jadwal::dari_json),
        uang_saku: l.uang_saku,
        wajib_kode_absen: l.wajib_kode_absen,
        boleh_atur_kode_absen: pengguna.punya_peran(Peran::StafBiroImmersion),
        status_label: label_status(&l.status),
        status: l.status,
        alasan_pengembalian,
        pks_berlaku: pks_ok,
        titik,
        aksi_tersedia,
        boleh_ubah,
        mentor_id: l.mentor_id,
        mentor: l.mentor,
        mentor_aktif: l.mentor_aktif,
        boleh_tautkan_mentor: pic,
    })
}

/// Satu lowongan beserta titik absennya.
#[utoipa::path(get, path = "/api/lowongan/{id}", operation_id = "lihat_lowongan", params(("id" = Uuid, Path)), responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

// ---------------------------------------------------------------- buat dan ubah

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyBuatLowongan {
    pub program_id: Uuid,
    pub judul: String,
    pub deskripsi: Option<String>,
    pub kompetensi: Option<String>,
    pub kuota: i32,
    pub lokasi: Option<String>,
    /// Hari dan jam kerja WIB; kosongkan (null) bila belum ditetapkan.
    pub jadwal_kerja: Option<Vec<SlotJadwal>>,
    /// Uang saku dalam rupiah per bulan; null bila belum diumumkan, 0 bila tidak ada.
    pub uang_saku: Option<i64>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyUbahLowongan {
    pub judul: String,
    pub deskripsi: Option<String>,
    pub kompetensi: Option<String>,
    pub kuota: i32,
    pub lokasi: Option<String>,
    /// Hari dan jam kerja WIB; null menghapus jadwal.
    pub jadwal_kerja: Option<Vec<SlotJadwal>>,
    /// Uang saku dalam rupiah per bulan; null bila belum diumumkan, 0 bila tidak ada.
    pub uang_saku: Option<i64>,
}

fn opsional(t: &Option<String>, nama: &str, maks: usize) -> Result<Option<String>, GalatApi> {
    let v = t.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if v.is_some_and(|s| s.chars().count() > maks) {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} terlalu panjang (maksimal {maks} karakter). Ringkas isiannya."
        )));
    }
    Ok(v.map(String::from))
}

struct Isi {
    judul: String,
    deskripsi: Option<String>,
    kompetensi: Option<String>,
    kuota: i32,
    lokasi: Option<String>,
    jadwal_kerja: Option<serde_json::Value>,
    uang_saku: Option<i64>,
}

fn periksa_isi(
    judul: &str,
    deskripsi: &Option<String>,
    kompetensi: &Option<String>,
    kuota: i32,
    lokasi: &Option<String>,
    jadwal_kerja: &Option<Vec<SlotJadwal>>,
    uang_saku: Option<i64>,
) -> Result<Isi, GalatApi> {
    let judul = judul.trim();
    if judul.is_empty() || judul.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Judul lowongan wajib diisi (maksimal 150 karakter).".into(),
        ));
    }
    if !(1..=1000).contains(&kuota) {
        return Err(GalatApi::DataTidakValid(
            "Kuota harus antara 1 dan 1000 mahasiswa.".into(),
        ));
    }
    if uang_saku.is_some_and(|u| !(0..=100_000_000).contains(&u)) {
        return Err(GalatApi::DataTidakValid(
            "Uang saku per bulan harus antara Rp0 dan Rp100.000.000. Kosongkan bila belum diumumkan.".into(),
        ));
    }
    if let Some(j) = jadwal_kerja {
        jadwal::validasi(j).map_err(GalatApi::DataTidakValid)?;
    }
    Ok(Isi {
        judul: judul.to_string(),
        deskripsi: opsional(deskripsi, "Deskripsi", 4000)?,
        kompetensi: opsional(kompetensi, "Kompetensi", 2000)?,
        kuota,
        lokasi: opsional(lokasi, "Lokasi", 300)?,
        jadwal_kerja: jadwal_kerja.as_ref().map(|j| json!(j)),
        uang_saku,
    })
}

/// PIC Mitra membuat lowongan Draf untuk mitranya sendiri. Ditolak 422 bila PKS mitra tidak berlaku.
#[utoipa::path(post, path = "/api/mitra/{id}/lowongan", operation_id = "buat_lowongan", params(("id" = Uuid, Path)), request_body = BodyBuatLowongan, responses(
    (status = 201, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 422, body = crate::error::BodyGalat, description = "Isian tidak valid atau PKS mitra tidak berlaku"),
))]
pub async fn buat(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(mitra_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyBuatLowongan>,
) -> Result<(StatusCode, Json<DetailLowongan>), GalatApi> {
    wajib_pic(&pengguna, mitra_id)?;
    let isi = periksa_isi(
        &b.judul,
        &b.deskripsi,
        &b.kompetensi,
        b.kuota,
        &b.lokasi,
        &b.jadwal_kerja,
        b.uang_saku,
    )?;

    let mut tx = status.db.begin().await?;
    let program = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM program WHERE id = $1"#,
        b.program_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::DataTidakValid("Program tidak ditemukan. Pilih program dari daftar.".into())
    })?;
    if matches!(program.as_str(), "selesai" | "dievaluasi" | "tidak_dibuka") {
        return Err(GalatApi::DataTidakValid(
            "Program ini sudah tidak menerima lowongan baru. Pilih program yang masih berjalan atau akan dibuka.".into(),
        ));
    }
    if !pks_berlaku(&mut tx, mitra_id).await? {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(vec![PESAN_PKS.into()]));
    }
    let id = sqlx::query_scalar!(
        "INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, jadwal_kerja, uang_saku)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::int8) RETURNING id",
        mitra_id,
        b.program_id,
        isi.judul,
        isi.deskripsi,
        isi.kompetensi,
        isi.kuota,
        isi.lokasi,
        isi.jadwal_kerja,
        isi.uang_saku
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "buat_lowongan",
            entitas: "lowongan",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_PIC),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "mitra_id": mitra_id, "program_id": b.program_id, "judul": isi.judul, "kuota": isi.kuota }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(muat_detail(&status.db, &pengguna, id).await?),
    ))
}

/// Mengunci baris lowongan dan memastikan PIC pemiliknya serta statusnya Draf.
async fn kunci_draf(
    tx: &mut PgConnection,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<Uuid, GalatApi> {
    let l = sqlx::query!(
        r#"SELECT mitra_id, status::text AS "status!" FROM lowongan WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Lowongan tidak ditemukan.".into()))?;
    wajib_lihat_mitra(pengguna, l.mitra_id)?;
    wajib_pic(pengguna, l.mitra_id)?;
    if l.status != "draf" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Lowongan berstatus \"{}\" dan tidak dapat diubah. Hanya lowongan Draf yang bisa diubah; bila sudah diajukan, tunggu Staf Biro Immersion mengembalikannya.",
            label_status(&l.status)
        )));
    }
    Ok(l.mitra_id)
}

/// PIC mengubah isi lowongan selama masih Draf.
#[utoipa::path(put, path = "/api/lowongan/{id}", operation_id = "ubah_lowongan", params(("id" = Uuid, Path)), request_body = BodyUbahLowongan, responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Lowongan bukan Draf"),
))]
pub async fn ubah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyUbahLowongan>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    let isi = periksa_isi(
        &b.judul,
        &b.deskripsi,
        &b.kompetensi,
        b.kuota,
        &b.lokasi,
        &b.jadwal_kerja,
        b.uang_saku,
    )?;
    let mut tx = status.db.begin().await?;
    kunci_draf(&mut tx, &pengguna, id).await?;
    sqlx::query!(
        "UPDATE lowongan SET judul = $2, deskripsi = $3, kompetensi = $4, kuota = $5, lokasi = $6, jadwal_kerja = $7, uang_saku = $8::int8 WHERE id = $1",
        id,
        isi.judul,
        isi.deskripsi,
        isi.kompetensi,
        isi.kuota,
        isi.lokasi,
        isi.jadwal_kerja,
        isi.uang_saku
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_lowongan",
            entitas: "lowongan",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_PIC),
            nilai_lama: None,
            nilai_baru: Some(json!({ "judul": isi.judul, "kuota": isi.kuota })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

// ---------------------------------------------------------------- titik absen

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyTitik {
    pub nama: String,
    /// -90 sampai 90
    pub latitude: f64,
    /// -180 sampai 180
    pub longitude: f64,
    /// 10 sampai 5000 meter; bawaan 100.
    pub radius_m: Option<i32>,
}

fn periksa_titik(b: &BodyTitik) -> Result<(String, i32), GalatApi> {
    let nama = b.nama.trim();
    if nama.is_empty() || nama.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Nama titik absen wajib diisi (maksimal 150 karakter), mis. \"Gerbang utama\".".into(),
        ));
    }
    if !b.latitude.is_finite()
        || !b.longitude.is_finite()
        || !(-90.0..=90.0).contains(&b.latitude)
        || !(-180.0..=180.0).contains(&b.longitude)
    {
        return Err(GalatApi::DataTidakValid(
            "Koordinat tidak valid. Klik lokasi di peta, atau isi lintang -90 sampai 90 dan bujur -180 sampai 180.".into(),
        ));
    }
    let radius = b.radius_m.unwrap_or(RADIUS_BAWAAN);
    if !(10..=5000).contains(&radius) {
        return Err(GalatApi::DataTidakValid(
            "Radius harus antara 10 dan 5000 meter. Usulan awal 100 meter.".into(),
        ));
    }
    Ok((nama.to_string(), radius))
}

/// PIC menandai titik absen baru pada lowongan Draf miliknya.
#[utoipa::path(post, path = "/api/lowongan/{id}/titik", operation_id = "tambah_titik_absen", params(("id" = Uuid, Path)), request_body = BodyTitik, responses(
    (status = 201, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Lowongan bukan Draf"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn tambah_titik(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyTitik>,
) -> Result<(StatusCode, Json<DetailLowongan>), GalatApi> {
    let (nama, radius) = periksa_titik(&b)?;
    let mut tx = status.db.begin().await?;
    kunci_draf(&mut tx, &pengguna, id).await?;
    let titik_id = sqlx::query_scalar!(
        "INSERT INTO titik_absen (lowongan_id, nama, latitude, longitude, radius_m)
         VALUES ($1, $2, $3::float8::numeric, $4::float8::numeric, $5) RETURNING id",
        id,
        nama,
        b.latitude,
        b.longitude,
        radius
    )
    .fetch_one(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "tambah_titik_absen",
            entitas: "titik_absen",
            entitas_id: Some(titik_id),
            peran: peran_pemakai(&pengguna, &PERAN_PIC),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "lowongan_id": id, "nama": nama, "latitude": b.latitude, "longitude": b.longitude, "radius_m": radius }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(muat_detail(&status.db, &pengguna, id).await?),
    ))
}

/// Mengunci titik beserta lowongannya; hasil: (lowongan_id, mitra_id, status lowongan).
async fn kunci_titik(tx: &mut PgConnection, id: Uuid) -> Result<(Uuid, Uuid, String), GalatApi> {
    let t = sqlx::query!(
        r#"SELECT t.lowongan_id, l.mitra_id, l.status::text AS "status!"
           FROM titik_absen t JOIN lowongan l ON l.id = t.lowongan_id
           WHERE t.id = $1 FOR UPDATE OF l"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Titik absen tidak ditemukan.".into()))?;
    Ok((t.lowongan_id, t.mitra_id, t.status))
}

/// PIC mengubah titik absen (lowongan Draf). Mengubah titik membatalkan verifikasi sebelumnya.
#[utoipa::path(put, path = "/api/titik-absen/{id}", operation_id = "ubah_titik_absen", params(("id" = Uuid, Path)), request_body = BodyTitik, responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn ubah_titik(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyTitik>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    let (nama, radius) = periksa_titik(&b)?;
    let mut tx = status.db.begin().await?;
    let (lowongan_id, mitra_id, st) = kunci_titik(&mut tx, id).await?;
    wajib_lihat_mitra(&pengguna, mitra_id)?;
    wajib_pic(&pengguna, mitra_id)?;
    if st != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Titik absen hanya dapat diubah saat lowongan berstatus Draf.".into(),
        ));
    }
    sqlx::query!(
        "UPDATE titik_absen SET nama = $2, latitude = $3::float8::numeric, longitude = $4::float8::numeric,
                radius_m = $5, diverifikasi_oleh = NULL, diverifikasi_pada = NULL WHERE id = $1",
        id,
        nama,
        b.latitude,
        b.longitude,
        radius
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ubah_titik_absen",
            entitas: "titik_absen",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_PIC),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "nama": nama, "latitude": b.latitude, "longitude": b.longitude, "radius_m": radius }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, lowongan_id).await?))
}

/// PIC menghapus titik absen (lowongan Draf).
#[utoipa::path(delete, path = "/api/titik-absen/{id}", operation_id = "hapus_titik_absen", params(("id" = Uuid, Path)), responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat),
))]
pub async fn hapus_titik(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let (lowongan_id, mitra_id, st) = kunci_titik(&mut tx, id).await?;
    wajib_lihat_mitra(&pengguna, mitra_id)?;
    wajib_pic(&pengguna, mitra_id)?;
    if st != "draf" {
        return Err(GalatApi::UrutanTidakSah(
            "Titik absen hanya dapat dihapus saat lowongan berstatus Draf.".into(),
        ));
    }
    sqlx::query!("DELETE FROM titik_absen WHERE id = $1", id)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "hapus_titik_absen",
            entitas: "titik_absen",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_PIC),
            nilai_lama: Some(json!({ "lowongan_id": lowongan_id })),
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, lowongan_id).await?))
}

/// Pelaku `ajukan` terakhir pada lowongan ini; pengaju tidak boleh menyetujui item yang sama.
async fn pengaju(tx: &mut PgConnection, id: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    Ok(sqlx::query_scalar!(
        "SELECT pelaku_id FROM riwayat_status
         WHERE entitas = 'lowongan' AND entitas_id = $1 AND aksi = 'ajukan' ORDER BY id DESC LIMIT 1",
        id
    )
    .fetch_optional(tx)
    .await?
    .flatten())
}

/// Staf Biro Immersion memverifikasi satu titik absen. Hanya saat lowongan Diajukan.
#[utoipa::path(post, path = "/api/titik-absen/{id}/verifikasi", operation_id = "verifikasi_titik_absen", params(("id" = Uuid, Path)), responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Lowongan belum diajukan atau titik sudah diverifikasi"),
))]
pub async fn verifikasi_titik(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_STAF)?;
    let mut tx = status.db.begin().await?;
    let (lowongan_id, _mitra, st) = kunci_titik(&mut tx, id).await?;
    if st != "diajukan" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Titik hanya dapat diverifikasi saat lowongan berstatus \"Diajukan\" (sekarang \"{}\").",
            label_status(&st)
        )));
    }
    if pengaju(&mut tx, lowongan_id).await? == Some(pengguna.id) {
        return Err(GalatApi::Dilarang(
            "Anda yang mengajukan lowongan ini sehingga tidak dapat memverifikasi titiknya. Minta Staf Biro Immersion lain.".into(),
        ));
    }
    let sudah = sqlx::query_scalar!(
        r#"SELECT diverifikasi_pada IS NOT NULL AS "sudah!" FROM titik_absen WHERE id = $1"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if sudah {
        return Err(GalatApi::UrutanTidakSah(
            "Titik ini sudah diverifikasi. Muat ulang halaman untuk melihat status terbaru.".into(),
        ));
    }
    sqlx::query!(
        "UPDATE titik_absen SET diverifikasi_oleh = $2, diverifikasi_pada = now() WHERE id = $1",
        id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "verifikasi_titik_absen",
            entitas: "titik_absen",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_STAF),
            nilai_lama: None,
            nilai_baru: Some(json!({ "lowongan_id": lowongan_id })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, lowongan_id).await?))
}

// ---------------------------------------------------------------- kode absen

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyKodeAbsen {
    pub wajib: bool,
    /// Wajib diisi, misalnya "Lokasi berpindah antar desa, tidak ada layar".
    pub alasan: String,
}

/// Staf Biro Immersion mewajibkan atau membebaskan kode absen untuk satu lowongan, status apa pun. Berlaku untuk absen
/// berikutnya; absen yang sudah tercatat tidak berubah.
#[utoipa::path(put, path = "/api/lowongan/{id}/kode-absen", operation_id = "atur_kode_absen", params(("id" = Uuid, Path)),
    request_body = BodyKodeAbsen, responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Pengaturannya sudah seperti itu"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan belum diisi"),
))]
pub async fn atur_kode_absen(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyKodeAbsen>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    wajib_peran(&pengguna, &PERAN_STAF)?;
    let alasan = b.alasan.trim();
    if alasan.is_empty() || alasan.chars().count() > 500 {
        return Err(GalatApi::DataTidakValid(
            "Isi alasan (maksimal 500 karakter) mengapa kode absen diwajibkan atau dibebaskan di tempat ini.".into(),
        ));
    }
    let mut tx = status.db.begin().await?;
    let lama = sqlx::query_scalar!(
        "SELECT wajib_kode_absen FROM lowongan WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Lowongan tidak ditemukan.".into()))?;
    if lama == b.wajib {
        return Err(GalatApi::UrutanTidakSah(
            "Pengaturan kode absen sudah seperti itu. Muat ulang halaman untuk melihat yang terbaru.".into(),
        ));
    }
    sqlx::query!(
        "UPDATE lowongan SET wajib_kode_absen = $2 WHERE id = $1",
        id,
        b.wajib
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "atur_kode_absen",
            entitas: "lowongan",
            entitas_id: Some(id),
            peran: peran_pemakai(&pengguna, &PERAN_STAF),
            nilai_lama: Some(json!({ "wajib_kode_absen": lama })),
            nilai_baru: Some(json!({ "wajib_kode_absen": b.wajib })),
            alasan: Some(alasan),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

// ---------------------------------------------------------------- aksi status

#[derive(Deserialize, ToSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum AksiLowongan {
    Ajukan,
    Publikasikan,
    Kembalikan,
    Tutup,
}

impl AksiLowongan {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Ajukan => "ajukan",
            Self::Publikasikan => "publikasikan",
            Self::Kembalikan => "kembalikan",
            Self::Tutup => "tutup",
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiLowongan {
    pub aksi: AksiLowongan,
    /// Wajib untuk `kembalikan`: jelaskan apa yang harus diperbaiki PIC.
    pub alasan: Option<String>,
}

/// Mengajukan, mempublikasikan, mengembalikan, atau menutup lowongan. Status tidak pernah dikirim klien.
#[utoipa::path(post, path = "/api/lowongan/{id}/aksi", operation_id = "aksi_lowongan", params(("id" = Uuid, Path)), request_body = BodyAksiLowongan, responses(
    (status = 200, body = DetailLowongan),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sah dari status saat ini"),
    (status = 422, body = crate::error::BodyGalat, description = "Prasyarat belum terpenuhi"),
))]
pub async fn jalankan_aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiLowongan>,
) -> Result<Json<DetailLowongan>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let l = sqlx::query!(
        r#"SELECT mitra_id, status::text AS "status!", deskripsi FROM lowongan WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Lowongan tidak ditemukan.".into()))?;
    wajib_lihat_mitra(&pengguna, l.mitra_id)?;

    let aksi = b.aksi.sebagai_str();
    let t = cari(LOWONGAN, &l.status, aksi).ok_or_else(|| {
        GalatApi::UrutanTidakSah(format!(
            "Aksi \"{aksi}\" tidak dapat dilakukan saat lowongan berstatus \"{}\". Muat ulang halaman untuk melihat aksi yang tersedia.",
            label_status(&l.status)
        ))
    })?;
    let peran = t.peran.ok_or(GalatApi::Internal)?;
    wajib_peran(&pengguna, &[peran]).map_err(|_| {
        GalatApi::Dilarang(format!(
            "Aksi \"{aksi}\" hanya dapat dilakukan oleh {}.",
            peran.label()
        ))
    })?;
    // PIC hanya untuk mitranya sendiri (cakupan), bukan sekadar berperan PIC.
    if peran == Peran::PicMitra {
        wajib_pic(&pengguna, l.mitra_id)?;
    }

    let alasan = b.alasan.as_deref().map(str::trim).filter(|a| !a.is_empty());
    let mut belum: Vec<String> = Vec::new();
    match b.aksi {
        AksiLowongan::Ajukan | AksiLowongan::Publikasikan => {
            if !pks_berlaku(&mut tx, l.mitra_id).await? {
                belum.push(PESAN_PKS.into());
            }
            let (jumlah, belum_verifikasi) = {
                let r = sqlx::query!(
                    r#"SELECT count(*) AS "jumlah!",
                              count(*) FILTER (WHERE diverifikasi_pada IS NULL) AS "belum!"
                       FROM titik_absen WHERE lowongan_id = $1"#,
                    id
                )
                .fetch_one(&mut *tx)
                .await?;
                (r.jumlah, r.belum)
            };
            if jumlah == 0 {
                belum.push("belum ada titik absen; tandai minimal satu titik di peta".into());
            }
            if matches!(b.aksi, AksiLowongan::Ajukan) {
                if l.deskripsi.as_deref().is_none_or(|d| d.trim().is_empty()) {
                    belum.push("deskripsi lowongan belum diisi".into());
                }
            } else {
                if belum_verifikasi > 0 {
                    belum.push(format!(
                        "{belum_verifikasi} titik absen belum diverifikasi; verifikasi semua titik dulu"
                    ));
                }
                if pengaju(&mut tx, id).await? == Some(pengguna.id) {
                    return Err(GalatApi::Dilarang(
                        "Anda yang mengajukan lowongan ini sehingga tidak dapat mempublikasikannya. Minta Staf Biro Immersion lain.".into(),
                    ));
                }
            }
        }
        AksiLowongan::Kembalikan => {
            if alasan.is_none() {
                belum.push(
                    "alasan pengembalian wajib diisi agar PIC tahu apa yang harus diperbaiki"
                        .into(),
                );
            }
            if pengaju(&mut tx, id).await? == Some(pengguna.id) {
                return Err(GalatApi::Dilarang(
                    "Anda yang mengajukan lowongan ini sehingga tidak dapat memprosesnya sebagai pemeriksa.".into(),
                ));
            }
        }
        AksiLowongan::Tutup => {}
    }
    if !belum.is_empty() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(belum));
    }

    sqlx::query!(
        "UPDATE lowongan SET status = $2::text::status_lowongan WHERE id = $1",
        id,
        t.ke
    )
    .execute(&mut *tx)
    .await?;
    // Dikembalikan ke Draf: verifikasi titik lama tidak berlaku lagi untuk isi yang akan direvisi.
    if matches!(b.aksi, AksiLowongan::Kembalikan) {
        sqlx::query!(
            "UPDATE titik_absen SET diverifikasi_oleh = NULL, diverifikasi_pada = NULL WHERE lowongan_id = $1",
            id
        )
        .execute(&mut *tx)
        .await?;
    }
    transisi::catat(
        &mut tx,
        &konteks,
        Perpindahan {
            entitas: "lowongan",
            id,
            dari: &l.status,
            ke: t.ke,
            aksi,
            pelaku_id: Some(pengguna.id),
            peran: Some(peran),
            alasan: if matches!(b.aksi, AksiLowongan::Kembalikan) {
                alasan
            } else {
                None
            },
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

// ---------------------------------------------------------------- pilihan program

#[derive(Serialize, ToSchema)]
pub struct ProgramPilihan {
    pub id: Uuid,
    pub skema: String,
    pub periode: String,
}

/// Program yang masih dapat diberi lowongan (bahan dropdown pada formulir lowongan). Hanya nama skema dan
/// periode; aturan dan kuota program tetap hanya terlihat oleh peran yang berwenang di modul Program.
#[utoipa::path(get, path = "/api/lowongan/program-tersedia", operation_id = "program_untuk_lowongan", responses(
    (status = 200, body = Vec<ProgramPilihan>),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn program_tersedia(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<ProgramPilihan>>, GalatApi> {
    cakupan_mitra(&pengguna)?;
    let baris = sqlx::query!(
        r#"SELECT pr.id, s.nama AS skema, pe.nama AS periode
           FROM program pr
           JOIN skema s ON s.id = pr.skema_id
           JOIN periode pe ON pe.id = pr.periode_id
           WHERE pr.status NOT IN ('selesai', 'dievaluasi', 'tidak_dibuka')
           ORDER BY pe.tanggal_buka DESC, s.nama"#
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| ProgramPilihan {
                id: r.id,
                skema: r.skema,
                periode: r.periode,
            })
            .collect(),
    ))
}
