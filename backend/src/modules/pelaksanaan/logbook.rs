//! Logbook mingguan (Senin sampai Minggu). Satu entri per minggu per berkas, hanya mahasiswa pemilik yang membuat dan
//! mengisi. Waktu dan tenggat selalu dari server (zona WIB); jam kegiatan menunggu modul presensi.

use std::collections::BTreeSet;

use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::ToSchema;

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{
        cakupan::{peran_boleh_lihat_berkas, ObjekBerkas},
        muat_objek_berkas, Pengguna, Peran,
    },
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::berkas::pendaftaran::wajib_pemilik,
};

pub const MAKS_URAIAN: usize = 2000;
pub const MAKS_TEKS: usize = 3000;
pub const MAKS_CPL: usize = 20;

/// Peran yang boleh MEMBACA logbook sebuah berkas (cakupannya tetap diperiksa per berkas). PIC Mitra, Dekan, dan
/// peran lain tidak ikut: refleksi mahasiswa adalah data pribadi yang hanya perlu bagi pemeriksa dan pengelola.
pub(crate) const PERAN_PEMBACA: &[Peran] = &[
    Peran::Mahasiswa,
    Peran::DosenPembimbing,
    Peran::MentorMitra,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusLogbook {
    /// Tidak ada barisnya: minggu dalam masa penempatan yang belum pernah disimpan.
    BelumDiisi,
    Draf,
    Diajukan,
    DikonfirmasiMentor,
    DivalidasiPembimbing,
}

impl StatusLogbook {
    pub fn dari_str(s: &str) -> Option<Self> {
        Some(match s {
            "belum_diisi" => Self::BelumDiisi,
            "draf" => Self::Draf,
            "diajukan" => Self::Diajukan,
            "dikonfirmasi_mentor" => Self::DikonfirmasiMentor,
            "divalidasi_pembimbing" => Self::DivalidasiPembimbing,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BelumDiisi => "Belum diisi",
            Self::Draf => "Draf",
            Self::Diajukan => "Menunggu Mentor",
            Self::DikonfirmasiMentor => "Menunggu Dosen",
            Self::DivalidasiPembimbing => "Divalidasi",
        }
    }

    fn bisa_diisi(self) -> bool {
        matches!(self, Self::BelumDiisi | Self::Draf)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Konteks berkas: status berkas, penempatan aktif, dan tanggal hari ini (WIB). Semuanya dari basis data.

pub(super) struct KonteksBerkas {
    pub(super) berkas_berjalan: bool,
    /// (id, tanggal mulai, tanggal selesai) penempatan aktif.
    pub(super) penempatan: Option<(Uuid, NaiveDate, Option<NaiveDate>)>,
    pub(super) hari_ini: NaiveDate,
    mulai_pertama: Option<NaiveDate>,
}

pub(super) fn senin(d: NaiveDate) -> NaiveDate {
    d - Duration::days(i64::from(d.weekday().num_days_from_monday()))
}

pub(super) async fn muat_konteks(
    db: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<KonteksBerkas, GalatApi> {
    let b = sqlx::query!(
        r#"SELECT status::text AS "status!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  (SELECT min(tanggal_mulai) FROM penempatan WHERE berkas_id = $1) AS "mulai_pertama?"
           FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&mut *db)
    .await?;
    let p = sqlx::query!(
        "SELECT id, tanggal_mulai, tanggal_selesai FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
        berkas_id
    )
    .fetch_optional(&mut *db)
    .await?;
    Ok(KonteksBerkas {
        berkas_berjalan: matches!(b.status.as_str(), "berjalan" | "intervensi"),
        penempatan: p.map(|p| (p.id, p.tanggal_mulai, p.tanggal_selesai)),
        hari_ini: b.hari_ini,
        mulai_pertama: b.mulai_pertama,
    })
}

impl KonteksBerkas {
    /// Minggu terakhir yang boleh diisi: minggu berjalan, atau minggu terakhir penempatan bila sudah berakhir.
    fn minggu_terakhir(&self) -> Option<NaiveDate> {
        let (_, _, selesai) = self.penempatan?;
        let batas = selesai.map_or(self.hari_ini, |s| s.min(self.hari_ini));
        Some(senin(batas))
    }

    fn dalam_rentang(&self, minggu: NaiveDate) -> bool {
        match (self.penempatan, self.minggu_terakhir()) {
            (Some((_, mulai, _)), Some(akhir)) => minggu >= senin(mulai) && minggu <= akhir,
            _ => false,
        }
    }

    fn nomor(&self, minggu: NaiveDate) -> i32 {
        let awal = senin(self.mulai_pertama.unwrap_or(minggu));
        i32::try_from((minggu - awal).num_days().div_euclid(7) + 1).unwrap_or(0)
    }
}

/// Mentor pada penempatan aktif berkas ini (dibaca langsung dari penempatan, jadi ikut pindah bila PIC mengganti Mentor).
pub(crate) fn sebagai_mentor(pengguna: &Pengguna, objek: &ObjekBerkas) -> bool {
    objek.mentor_pengguna_id == Some(pengguna.id) && pengguna.punya_peran(Peran::MentorMitra)
}

/// Dosen Pembimbing yang ditunjuk pada berkas ini.
pub(super) fn sebagai_dosen(pengguna: &Pengguna, objek: &ObjekBerkas) -> bool {
    objek.dosen_pembimbing_pengguna_id == Some(pengguna.id)
        && pengguna.punya_peran(Peran::DosenPembimbing)
}

pub(super) fn pemilik(pengguna: &Pengguna, objek: &ObjekBerkas) -> bool {
    objek.mahasiswa_pengguna_id == Some(pengguna.id) && pengguna.punya_peran(Peran::Mahasiswa)
}

/// Menolak (403) bila tidak ada peran pembaca yang mencakup berkas ini.
pub(super) fn wajib_baca(pengguna: &Pengguna, objek: &ObjekBerkas) -> Result<(), GalatApi> {
    let boleh = pengguna.peran.iter().any(|p| {
        PERAN_PEMBACA.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, objek)
    });
    if boleh {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Logbook ini di luar cakupan Anda. Logbook hanya dapat dibuka oleh mahasiswa pemiliknya, Mentor dan Dosen Pembimbingnya, Kaprodi, dan Biro Immersion.".into(),
        ))
    }
}

/// Peran yang dicatat di audit bagi pembaca/pelaku non-pemilik.
pub(super) fn peran_pelaku(pengguna: &Pengguna, objek: &ObjekBerkas) -> Option<Peran> {
    pengguna
        .peran
        .iter()
        .find(|p| {
            PERAN_PEMBACA.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, objek)
        })
        .map(|p| p.peran)
}

fn parse_minggu(s: &str) -> Result<NaiveDate, GalatApi> {
    let d = NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
        GalatApi::DataTidakValid(
            "Tanggal minggu tidak valid. Tulis tanggal Senin dengan format TTTT-BB-HH, mis. 2026-11-16.".into(),
        )
    })?;
    if d.weekday().num_days_from_monday() != 0 {
        return Err(GalatApi::DataTidakValid(format!(
            "{d} bukan hari Senin. Logbook mingguan dimulai dari hari Senin; pakai tanggal {}.",
            senin(d)
        )));
    }
    Ok(d)
}

// ---------------------------------------------------------------------------------------------------------------
// Bentuk keluaran

#[derive(Serialize, ToSchema)]
pub struct MingguLogbook {
    /// Tanggal Senin, TTTT-BB-HH.
    pub minggu_mulai: String,
    /// Tanggal Minggu.
    pub minggu_selesai: String,
    /// Minggu ke-n sejak penempatan dimulai (mulai dari 1).
    pub nomor: i32,
    pub logbook_id: Option<Uuid>,
    pub status: StatusLogbook,
    pub status_label: &'static str,
    /// Batas pengajuan: Senin 23.59 WIB minggu berikutnya (UTC, ISO 8601).
    pub tenggat: String,
    /// Lewat tenggat. Hanya penanda: logbook terlambat tetap bisa diisi.
    pub terlambat: bool,
    pub jumlah_hari_terisi: i32,
    /// Minggu ini boleh diisi pemilik (belum diajukan dan dalam masa penempatan).
    pub bisa_diisi: bool,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarLogbook {
    pub berkas_id: Uuid,
    /// Anda adalah mahasiswa pemilik berkas ini dan berkasnya sedang dalam pelaksanaan.
    pub boleh_mengisi: bool,
    pub penempatan_mulai: Option<String>,
    pub penempatan_selesai: Option<String>,
    /// Terbaru lebih dulu.
    pub minggu: Vec<MingguLogbook>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct KegiatanHarian {
    /// Tanggal kegiatan, TTTT-BB-HH, di dalam minggu logbook.
    pub tanggal: String,
    pub uraian: String,
}

#[derive(Serialize, ToSchema)]
pub struct BuktiLogbook {
    pub id: Uuid,
    pub nama_asli: String,
    pub jenis_isi: String,
    pub ukuran_byte: i32,
}

#[derive(Serialize, ToSchema)]
pub struct PilihanCpl {
    pub id: Uuid,
    pub kode: String,
    pub deskripsi: String,
}

#[derive(Serialize, ToSchema)]
pub struct DetailLogbook {
    pub berkas_id: Uuid,
    /// Kosong selama minggu ini belum pernah disimpan.
    pub logbook_id: Option<Uuid>,
    pub minggu_mulai: String,
    pub minggu_selesai: String,
    pub nomor: i32,
    pub status: StatusLogbook,
    pub status_label: &'static str,
    pub tenggat: String,
    pub terlambat: bool,
    /// Nomor versi untuk penguncian optimistis; kirim kembali saat menyimpan. Kosong bila belum pernah disimpan.
    pub versi: Option<i32>,
    pub kegiatan: Vec<KegiatanHarian>,
    pub cpl_id: Vec<Uuid>,
    pub kendala: String,
    pub refleksi: String,
    pub bukti: Vec<BuktiLogbook>,
    /// Jam hadir tervalidasi minggu ini (jumlah selisih absen pulang dan masuk per hari, istirahat tidak dipotong),
    /// dihitung saat dibaca dari presensi yang sesuai titik atau dikonfirmasi Mentor. Kosong bila belum ada hari
    /// yang lengkap (masuk dan pulang) dan tervalidasi.
    pub jam: Option<f64>,
    pub jam_tersedia: bool,
    /// CPL milik prodi mahasiswa yang bisa dipilih.
    pub pilihan_cpl: Vec<PilihanCpl>,
    /// Anda pemilik logbook dan masih boleh mengisi atau menyimpan draf.
    pub boleh_diisi: bool,
    /// Anda pemilik logbook dan boleh mengajukannya sekarang (status draf yang sudah ada).
    pub boleh_diajukan: bool,
    /// Anda Mentor pada penempatan aktif berkas ini dan logbook menunggu konfirmasi Anda.
    pub boleh_konfirmasi: bool,
    /// Anda Dosen Pembimbing berkas ini, logbook sudah dikonfirmasi Mentor, dan Anda bukan yang mengonfirmasinya.
    pub boleh_validasi: bool,
    /// Anda pemeriksa yang sedang giliran (Mentor saat diajukan, Dosen saat dikonfirmasi); alasan wajib.
    pub boleh_kembalikan: bool,
    /// Alasan pengembalian terakhir; tampil selagi logbook berstatus draf setelah dikembalikan.
    pub alasan_kembali: Option<String>,
    /// Peran pengembali: `mentor_mitra` atau `dosen_pembimbing`.
    pub dikembalikan_oleh: Option<String>,
    /// Waktu pengembalian (UTC, ISO 8601).
    pub dikembalikan_pada: Option<String>,
}

// ---------------------------------------------------------------------------------------------------------------
// Daftar minggu

/// Daftar minggu logbook sebuah berkas: seluruh minggu dalam masa penempatan aktif sampai minggu ini, ditambah
/// minggu yang sudah punya logbook. Minggu tanpa baris berstatus `belum_diisi` (diturunkan, bukan disimpan).
#[utoipa::path(get, path = "/api/pelaksanaan/berkas/{id}/logbook", operation_id = "logbook_daftar",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DaftarLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DaftarLogbook>, GalatApi> {
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let mut koneksi = status.db.acquire().await?;
    let ctx = muat_konteks(&mut koneksi, berkas_id).await?;

    let baris = sqlx::query!(
        r#"WITH pe AS (
               SELECT tanggal_mulai, tanggal_selesai FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'
           ), hari AS (
               SELECT (now() AT TIME ZONE 'Asia/Jakarta')::date AS d
           ), rentang AS (
               SELECT generate_series(
                          date_trunc('week', pe.tanggal_mulai::timestamp),
                          date_trunc('week', LEAST(COALESCE(pe.tanggal_selesai, hari.d), hari.d)::timestamp),
                          interval '7 days')::date AS minggu
               FROM pe, hari
           ), semua AS (
               SELECT minggu FROM rentang UNION SELECT minggu_mulai FROM logbook WHERE berkas_id = $1
           )
           SELECT s.minggu AS "minggu!", l.id AS "logbook_id?",
                  COALESCE(l.status::text, 'belum_diisi') AS "status!",
                  (SELECT count(*) FROM logbook_kegiatan k WHERE k.logbook_id = l.id)::int AS "hari!",
                  to_char(((s.minggu + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second') AT TIME ZONE 'UTC',
                          'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "tenggat!",
                  (COALESCE(l.pertama_diajukan_pada, now())
                       > ((s.minggu + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second')) AS "terlambat!"
           FROM semua s LEFT JOIN logbook l ON l.berkas_id = $1 AND l.minggu_mulai = s.minggu
           ORDER BY s.minggu DESC"#,
        berkas_id
    )
    .fetch_all(&mut *koneksi)
    .await?;

    let boleh_mengisi =
        pemilik(&pengguna, &objek) && ctx.berkas_berjalan && ctx.penempatan.is_some();
    let minggu = baris
        .into_iter()
        .filter_map(|b| {
            let st = StatusLogbook::dari_str(&b.status)?;
            Some(MingguLogbook {
                minggu_mulai: b.minggu.to_string(),
                minggu_selesai: (b.minggu + Duration::days(6)).to_string(),
                nomor: ctx.nomor(b.minggu),
                logbook_id: b.logbook_id,
                status: st,
                status_label: st.label(),
                tenggat: b.tenggat,
                terlambat: b.terlambat,
                jumlah_hari_terisi: b.hari,
                bisa_diisi: boleh_mengisi && st.bisa_diisi() && ctx.dalam_rentang(b.minggu),
            })
        })
        .collect();
    Ok(Json(DaftarLogbook {
        berkas_id,
        boleh_mengisi,
        penempatan_mulai: ctx.penempatan.map(|p| p.1.to_string()),
        penempatan_selesai: ctx.penempatan.and_then(|p| p.2).map(|d| d.to_string()),
        minggu,
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Detail satu minggu

async fn muat_detail(
    koneksi: &mut PgConnection,
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
    minggu: NaiveDate,
) -> Result<DetailLogbook, GalatApi> {
    let ctx = muat_konteks(koneksi, objek.berkas_id).await?;
    let l = sqlx::query!(
        r#"SELECT id, status::text AS "status!", kendala, refleksi, versi, pertama_diajukan_pada, dikonfirmasi_oleh
           FROM logbook WHERE berkas_id = $1 AND minggu_mulai = $2"#,
        objek.berkas_id,
        minggu
    )
    .fetch_optional(&mut *koneksi)
    .await?;

    let (logbook_id, st, kendala, refleksi, versi, pertama) = match &l {
        Some(l) => (
            Some(l.id),
            StatusLogbook::dari_str(&l.status).ok_or(GalatApi::Internal)?,
            l.kendala.clone(),
            l.refleksi.clone(),
            Some(l.versi),
            l.pertama_diajukan_pada,
        ),
        None => (
            None,
            StatusLogbook::BelumDiisi,
            String::new(),
            String::new(),
            None,
            None::<DateTime<Utc>>,
        ),
    };

    let (kegiatan, cpl_id, bukti) = if let Some(id) = logbook_id {
        let kegiatan = sqlx::query!(
            "SELECT tanggal, uraian FROM logbook_kegiatan WHERE logbook_id = $1 ORDER BY tanggal",
            id
        )
        .fetch_all(&mut *koneksi)
        .await?
        .into_iter()
        .map(|k| KegiatanHarian {
            tanggal: k.tanggal.to_string(),
            uraian: k.uraian,
        })
        .collect();
        let cpl_id =
            sqlx::query_scalar!("SELECT cpl_id FROM logbook_cpl WHERE logbook_id = $1", id)
                .fetch_all(&mut *koneksi)
                .await?;
        let bukti = sqlx::query!(
            "SELECT id, nama_asli, jenis_isi, ukuran_byte FROM logbook_bukti WHERE logbook_id = $1 ORDER BY dibuat_pada",
            id
        )
        .fetch_all(&mut *koneksi)
        .await?
        .into_iter()
        .map(|b| BuktiLogbook {
            id: b.id,
            nama_asli: b.nama_asli,
            jenis_isi: b.jenis_isi,
            ukuran_byte: b.ukuran_byte,
        })
        .collect();
        (kegiatan, cpl_id, bukti)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };

    let dikonfirmasi_oleh = l.as_ref().and_then(|l| l.dikonfirmasi_oleh);
    let kembali = match logbook_id {
        Some(id) if st == StatusLogbook::Draf => {
            sqlx::query!(
                r#"SELECT alasan, peran::text AS "peran?",
                          to_char(waktu AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "waktu!"
                   FROM riwayat_status
                   WHERE entitas = 'logbook' AND entitas_id = $1 AND aksi = 'kembalikan'
                   ORDER BY id DESC LIMIT 1"#,
                id
            )
            .fetch_optional(&mut *koneksi)
            .await?
        }
        _ => None,
    };

    // Jam hadir dari presensi tervalidasi: hanya hari yang punya masuk dan pulang sama-sama sesuai titik atau dikonfirmasi.
    let jam = sqlx::query_scalar!(
        r#"SELECT (SUM(EXTRACT(EPOCH FROM (pulang.waktu - masuk.waktu))) / 3600.0)::float8 AS "jam?"
           FROM presensi masuk
           JOIN presensi pulang ON pulang.penempatan_id = masuk.penempatan_id
                               AND pulang.tanggal = masuk.tanggal AND pulang.jenis = 'pulang'
           WHERE masuk.berkas_id = $1 AND masuk.jenis = 'masuk' AND masuk.tanggal BETWEEN $2 AND $2 + 6
             AND masuk.konfirmasi IN ('tidak_perlu', 'dikonfirmasi')
             AND pulang.konfirmasi IN ('tidak_perlu', 'dikonfirmasi')"#,
        objek.berkas_id,
        minggu
    )
    .fetch_one(&mut *koneksi)
    .await?
    .map(|j| (j * 10.0).round() / 10.0);

    let pilihan_cpl = sqlx::query_as!(
        PilihanCpl,
        "SELECT id, kode, deskripsi FROM cpl WHERE prodi_id = $1 ORDER BY kode",
        objek.prodi_id
    )
    .fetch_all(&mut *koneksi)
    .await?;

    let t = sqlx::query!(
        r#"SELECT to_char(x.tenggat AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "tenggat!",
                  (COALESCE($2::timestamptz, now()) > x.tenggat) AS "terlambat!"
           FROM (SELECT (($1::date + 8)::timestamp AT TIME ZONE 'Asia/Jakarta') - interval '1 second' AS tenggat) x"#,
        minggu,
        pertama
    )
    .fetch_one(&mut *koneksi)
    .await?;

    let boleh_isi = pemilik(pengguna, objek)
        && ctx.berkas_berjalan
        && st.bisa_diisi()
        && ctx.dalam_rentang(minggu);
    Ok(DetailLogbook {
        berkas_id: objek.berkas_id,
        logbook_id,
        minggu_mulai: minggu.to_string(),
        minggu_selesai: (minggu + Duration::days(6)).to_string(),
        nomor: ctx.nomor(minggu),
        status: st,
        status_label: st.label(),
        tenggat: t.tenggat,
        terlambat: t.terlambat,
        versi,
        kegiatan,
        cpl_id,
        kendala,
        refleksi,
        bukti,
        jam_tersedia: jam.is_some(),
        jam,
        pilihan_cpl,
        boleh_diisi: boleh_isi,
        boleh_diajukan: boleh_isi && st == StatusLogbook::Draf,
        boleh_konfirmasi: sebagai_mentor(pengguna, objek) && st == StatusLogbook::Diajukan,
        boleh_validasi: sebagai_dosen(pengguna, objek)
            && st == StatusLogbook::DikonfirmasiMentor
            && dikonfirmasi_oleh != Some(pengguna.id),
        boleh_kembalikan: (sebagai_mentor(pengguna, objek) && st == StatusLogbook::Diajukan)
            || (sebagai_dosen(pengguna, objek) && st == StatusLogbook::DikonfirmasiMentor),
        alasan_kembali: kembali.as_ref().and_then(|k| k.alasan.clone()),
        dikembalikan_oleh: kembali.as_ref().and_then(|k| k.peran.clone()),
        dikembalikan_pada: kembali.map(|k| k.waktu),
    })
}

/// Membuka logbook satu minggu (`minggu` = tanggal Senin). Minggu yang belum pernah disimpan dikembalikan sebagai
/// kerangka kosong berstatus `belum_diisi`.
#[utoipa::path(get, path = "/api/pelaksanaan/berkas/{id}/logbook/{minggu}", operation_id = "logbook_detail",
    params(("id" = Uuid, Path, description = "ID berkas"), ("minggu" = String, Path, description = "Tanggal Senin, TTTT-BB-HH")),
    responses(
    (status = 200, body = DetailLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Di luar cakupan Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 422, body = crate::error::BodyGalat, description = "Tanggal bukan hari Senin"),
))]
pub async fn detail(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path((berkas_id, minggu)): Path<(Uuid, String)>,
) -> Result<Json<DetailLogbook>, GalatApi> {
    let minggu = parse_minggu(&minggu)?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_baca(&pengguna, &objek)?;
    let mut koneksi = status.db.acquire().await?;
    Ok(Json(
        muat_detail(&mut koneksi, &pengguna, &objek, minggu).await?,
    ))
}

// ---------------------------------------------------------------------------------------------------------------
// Simpan draf

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyLogbook {
    /// Versi yang Anda terima terakhir kali; kosongkan untuk minggu yang belum pernah disimpan. Bila tidak cocok,
    /// penyimpanan ditolak 409 supaya isian dari perangkat lain tidak tertimpa diam-diam.
    pub versi: Option<i32>,
    #[serde(default)]
    pub kegiatan: Vec<KegiatanHarian>,
    #[serde(default)]
    pub cpl_id: Vec<Uuid>,
    #[serde(default)]
    pub kendala: String,
    #[serde(default)]
    pub refleksi: String,
}

struct IsiBersih {
    kegiatan: Vec<(NaiveDate, String)>,
    cpl: Vec<Uuid>,
    kendala: String,
    refleksi: String,
}

fn bersihkan(b: &BodyLogbook, minggu: NaiveDate) -> Result<IsiBersih, GalatApi> {
    let mut masalah: Vec<String> = Vec::new();
    let mut kegiatan: Vec<(NaiveDate, String)> = Vec::new();
    let mut dilihat = BTreeSet::new();
    for k in &b.kegiatan {
        let uraian = k.uraian.trim();
        let Ok(tanggal) = NaiveDate::parse_from_str(&k.tanggal, "%Y-%m-%d") else {
            masalah.push(format!(
                "tanggal kegiatan \"{}\" tidak valid (pakai TTTT-BB-HH)",
                k.tanggal
            ));
            continue;
        };
        if tanggal < minggu || tanggal > minggu + Duration::days(6) {
            masalah.push(format!(
                "tanggal {tanggal} di luar minggu {minggu} s.d. {}",
                minggu + Duration::days(6)
            ));
            continue;
        }
        if !dilihat.insert(tanggal) {
            masalah.push(format!(
                "tanggal {tanggal} diisi dua kali; gabungkan uraiannya"
            ));
            continue;
        }
        if uraian.is_empty() {
            continue; // hari tanpa uraian tidak disimpan
        }
        if uraian.chars().count() > MAKS_URAIAN {
            masalah.push(format!(
                "uraian tanggal {tanggal} lebih dari {MAKS_URAIAN} karakter"
            ));
            continue;
        }
        kegiatan.push((tanggal, uraian.to_string()));
    }
    kegiatan.sort();
    let kendala = b.kendala.trim().to_string();
    let refleksi = b.refleksi.trim().to_string();
    if kendala.chars().count() > MAKS_TEKS {
        masalah.push(format!("kendala lebih dari {MAKS_TEKS} karakter"));
    }
    if refleksi.chars().count() > MAKS_TEKS {
        masalah.push(format!("refleksi lebih dari {MAKS_TEKS} karakter"));
    }
    let cpl: Vec<Uuid> = b
        .cpl_id
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if cpl.len() > MAKS_CPL {
        masalah.push(format!("CPL dipilih lebih dari {MAKS_CPL}"));
    }
    if masalah.is_empty() {
        Ok(IsiBersih {
            kegiatan,
            cpl,
            kendala,
            refleksi,
        })
    } else {
        Err(GalatApi::DataTidakValid(format!(
            "Isian logbook belum sah: {}. Perbaiki lalu simpan kembali.",
            masalah.join("; ")
        )))
    }
}

/// Menyimpan draf logbook satu minggu. Hanya mahasiswa pemilik berkas, hanya saat berkas dalam pelaksanaan, hanya
/// untuk minggu dalam masa penempatan, dan hanya selagi logbook belum diajukan.
#[utoipa::path(put, path = "/api/pelaksanaan/berkas/{id}/logbook/{minggu}", operation_id = "logbook_simpan",
    params(("id" = Uuid, Path, description = "ID berkas"), ("minggu" = String, Path, description = "Tanggal Senin, TTTT-BB-HH")),
    request_body = BodyLogbook, responses(
    (status = 200, body = DetailLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan mahasiswa pemilik berkas"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Sudah diajukan, versi tidak cocok, atau berkas tidak sedang berjalan"),
    (status = 422, body = crate::error::BodyGalat, description = "Isian atau minggu tidak sah"),
))]
pub async fn simpan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path((berkas_id, minggu)): Path<(Uuid, String)>,
    JsonAman(b): JsonAman<BodyLogbook>,
) -> Result<Json<DetailLogbook>, GalatApi> {
    let minggu = parse_minggu(&minggu)?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    // Satu-satunya jalur pembuatan logbook: pemilik berkas. Peran lain, termasuk pengelola, ditolak di sini.
    wajib_pemilik(&pengguna, &objek, "mengisi logbook")?;
    let isi = bersihkan(&b, minggu)?;

    let mut tx = status.db.begin().await?;
    // Kunci berkas supaya dua perangkat tidak membuat logbook minggu yang sama bersamaan.
    sqlx::query!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let ctx = muat_konteks(&mut tx, berkas_id).await?;
    if !ctx.berkas_berjalan {
        return Err(GalatApi::UrutanTidakSah(
            "Logbook diisi selama berkas Anda dalam pelaksanaan (Tahap 5 sampai 6). Berkas Anda belum atau tidak lagi berada di tahap itu.".into(),
        ));
    }
    let Some((penempatan_id, _, _)) = ctx.penempatan else {
        return Err(GalatApi::UrutanTidakSah(
            "Belum ada penempatan aktif untuk berkas Anda, sehingga belum ada minggu yang bisa diisi. Hubungi Biro Immersion.".into(),
        ));
    };
    if !ctx.dalam_rentang(minggu) {
        return Err(GalatApi::DataTidakValid(format!(
            "Minggu {minggu} di luar masa penempatan Anda atau belum tiba. Pilih minggu dari daftar logbook."
        )));
    }
    if !isi.cpl.is_empty() {
        let sah = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM cpl WHERE prodi_id = $1 AND id = ANY($2)"#,
            objek.prodi_id,
            &isi.cpl
        )
        .fetch_one(&mut *tx)
        .await?;
        if usize::try_from(sah).unwrap_or(0) != isi.cpl.len() {
            return Err(GalatApi::DataTidakValid(
                "Ada CPL yang bukan milik program studi Anda. Pilih CPL dari daftar yang tersedia."
                    .into(),
            ));
        }
    }

    let ada = sqlx::query!(
        r#"SELECT id, status::text AS "status!", versi FROM logbook
           WHERE berkas_id = $1 AND minggu_mulai = $2 FOR UPDATE"#,
        berkas_id,
        minggu
    )
    .fetch_optional(&mut *tx)
    .await?;

    let (logbook_id, baru) = match ada {
        Some(l) => {
            if l.status != "draf" {
                return Err(GalatApi::UrutanTidakSah(
                    "Logbook minggu ini sudah diajukan sehingga isinya tidak bisa diubah. Bila perlu revisi, tunggu sampai Mentor atau Dosen mengembalikannya kepada Anda.".into(),
                ));
            }
            if b.versi != Some(l.versi) {
                return Err(GalatApi::Konflik(
                    "Logbook minggu ini sudah diubah dari perangkat atau tab lain. Muat ulang halaman untuk melihat isi terbarunya, lalu gabungkan perubahan Anda.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE logbook SET kendala = $2, refleksi = $3, versi = versi + 1, diperbarui_pada = now() WHERE id = $1",
                l.id,
                isi.kendala,
                isi.refleksi
            )
            .execute(&mut *tx)
            .await?;
            (l.id, false)
        }
        None => {
            let id = sqlx::query_scalar!(
                "INSERT INTO logbook (berkas_id, penempatan_id, minggu_mulai, kendala, refleksi)
                 VALUES ($1, $2, $3, $4, $5) RETURNING id",
                berkas_id,
                penempatan_id,
                minggu,
                isi.kendala,
                isi.refleksi
            )
            .fetch_one(&mut *tx)
            .await?;
            (id, true)
        }
    };

    sqlx::query!(
        "DELETE FROM logbook_kegiatan WHERE logbook_id = $1",
        logbook_id
    )
    .execute(&mut *tx)
    .await?;
    for (tanggal, uraian) in &isi.kegiatan {
        sqlx::query!(
            "INSERT INTO logbook_kegiatan (logbook_id, tanggal, uraian) VALUES ($1, $2, $3)",
            logbook_id,
            tanggal,
            uraian
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!("DELETE FROM logbook_cpl WHERE logbook_id = $1", logbook_id)
        .execute(&mut *tx)
        .await?;
    for cpl in &isi.cpl {
        sqlx::query!(
            "INSERT INTO logbook_cpl (logbook_id, cpl_id) VALUES ($1, $2)",
            logbook_id,
            cpl
        )
        .execute(&mut *tx)
        .await?;
    }

    if baru {
        catat_riwayat(
            &mut tx,
            logbook_id,
            None,
            "draf",
            "simpan",
            pengguna.id,
            Some(Peran::Mahasiswa),
            None,
        )
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: if baru {
                "buat_logbook"
            } else {
                "simpan_logbook"
            },
            entitas: "logbook",
            entitas_id: Some(logbook_id),
            peran: Some(Peran::Mahasiswa),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "berkas_id": berkas_id,
                "minggu_mulai": minggu.to_string(),
                "jumlah_hari": isi.kegiatan.len(),
                "jumlah_cpl": isi.cpl.len(),
            })),
            alasan: None,
        },
    )
    .await?;
    let hasil = muat_detail(&mut tx, &pengguna, &objek, minggu).await?;
    tx.commit().await?;
    Ok(Json(hasil))
}

// ---------------------------------------------------------------------------------------------------------------
// Aksi

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiLogbook {
    /// Mahasiswa pemilik mengajukan draf ke Mentor Mitra.
    Ajukan,
    /// Mentor Mitra berwenang mengonfirmasi kegiatan.
    Konfirmasi,
    /// Dosen Pembimbing memvalidasi secara akademik; logbook lalu terkunci.
    Validasi,
    /// Mentor (saat diajukan) atau Dosen (saat dikonfirmasi) mengembalikan ke mahasiswa; alasan wajib.
    Kembalikan,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiLogbook {
    pub aksi: AksiLogbook,
    pub alasan: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn catat_riwayat(
    tx: &mut PgConnection,
    logbook_id: Uuid,
    dari: Option<&str>,
    ke: &str,
    aksi: &str,
    pelaku: Uuid,
    peran: Option<Peran>,
    alasan: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('logbook', $1, $2, $3, $4, $5, $6::text::peran, $7)",
        logbook_id,
        dari,
        ke,
        aksi,
        pelaku,
        peran.map(Peran::sebagai_str),
        alasan
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Riwayat dan audit satu perpindahan status oleh pemeriksa, di transaksi pemanggil.
#[allow(clippy::too_many_arguments)]
async fn catat_perpindahan(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    id: Uuid,
    dari: &str,
    ke: &str,
    aksi: &str,
    peran: Peran,
    alasan: Option<&str>,
) -> Result<(), sqlx::Error> {
    catat_riwayat(
        tx,
        id,
        Some(dari),
        ke,
        aksi,
        pengguna.id,
        Some(peran),
        alasan,
    )
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: &format!("{aksi}_logbook"),
            entitas: "logbook",
            entitas_id: Some(id),
            peran: Some(peran),
            nilai_lama: Some(json!({ "status": dari })),
            nilai_baru: Some(json!({ "status": ke })),
            alasan,
        },
    )
    .await
}

/// Menjalankan satu aksi pada logbook. Aksi divalidasi terhadap status saat ini, peran, dan cakupan; status tidak
/// pernah dikirim klien. Mahasiswa pemilik mengajukan; Mentor mengonfirmasi; Dosen memvalidasi; Mentor atau Dosen (sesuai giliran) mengembalikan dengan alasan.
#[utoipa::path(post, path = "/api/pelaksanaan/logbook/{id}/aksi", operation_id = "logbook_aksi",
    params(("id" = Uuid, Path, description = "ID logbook")), request_body = BodyAksiLogbook, responses(
    (status = 200, body = DetailLogbook),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran bukan pemilik langkah ini atau di luar cakupan"),
    (status = 404, body = crate::error::BodyGalat, description = "Logbook tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sesuai status logbook"),
    (status = 422, body = crate::error::BodyGalat, description = "Isian belum lengkap"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiLogbook>,
) -> Result<Json<DetailLogbook>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let l = sqlx::query!(
        r#"SELECT berkas_id, minggu_mulai, status::text AS "status!", refleksi, dikonfirmasi_oleh FROM logbook WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Logbook tidak ditemukan. Muat ulang daftar logbook.".into()))?;
    let objek = muat_objek_berkas(&mut *tx, l.berkas_id).await?;
    // Cakupan dulu: orang di luar cakupan menerima 403 apa pun aksinya.
    wajib_baca(&pengguna, &objek)?;

    match b.aksi {
        AksiLogbook::Ajukan => {
            wajib_pemilik(&pengguna, &objek, "mengajukan logbook")?;
            if l.status != "draf" {
                return Err(GalatApi::UrutanTidakSah(
                    "Logbook ini sudah diajukan. Pengajuan hanya bisa dilakukan dari status draf; bila perlu revisi, tunggu logbook dikembalikan.".into(),
                ));
            }
            let ctx = muat_konteks(&mut tx, l.berkas_id).await?;
            if !ctx.berkas_berjalan {
                return Err(GalatApi::UrutanTidakSah(
                    "Logbook hanya bisa diajukan selama berkas Anda dalam pelaksanaan.".into(),
                ));
            }
            let mut kurang: Vec<String> = Vec::new();
            let hari = sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM logbook_kegiatan WHERE logbook_id = $1"#,
                id
            )
            .fetch_one(&mut *tx)
            .await?;
            if hari == 0 {
                kurang.push("uraian kegiatan minimal satu hari".into());
            }
            let cpl = sqlx::query_scalar!(
                r#"SELECT count(*) AS "n!" FROM logbook_cpl WHERE logbook_id = $1"#,
                id
            )
            .fetch_one(&mut *tx)
            .await?;
            if cpl == 0 {
                kurang.push("minimal satu CPL yang dilatih".into());
            }
            if l.refleksi.trim().is_empty() {
                kurang.push("refleksi".into());
            }
            if !kurang.is_empty() {
                return Err(GalatApi::PrasyaratBelumTerpenuhi(kurang));
            }
            sqlx::query!(
                "UPDATE logbook SET status = 'diajukan', diajukan_pada = now(),
                        pertama_diajukan_pada = COALESCE(pertama_diajukan_pada, now()),
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id
            )
            .execute(&mut *tx)
            .await?;
            catat_riwayat(
                &mut tx,
                id,
                Some("draf"),
                "diajukan",
                "ajukan",
                pengguna.id,
                Some(Peran::Mahasiswa),
                None,
            )
            .await?;
            audit::catat(
                &mut tx,
                &konteks,
                Entri {
                    aksi: "ajukan_logbook",
                    entitas: "logbook",
                    entitas_id: Some(id),
                    peran: Some(Peran::Mahasiswa),
                    nilai_lama: Some(json!({ "status": "draf" })),
                    nilai_baru: Some(
                        json!({ "status": "diajukan", "minggu_mulai": l.minggu_mulai.to_string() }),
                    ),
                    alasan: None,
                },
            )
            .await?;
        }
        AksiLogbook::Konfirmasi => {
            if !sebagai_mentor(&pengguna, &objek) {
                return Err(GalatApi::Dilarang(
                    "Hanya Mentor Mitra yang membimbing mahasiswa ini yang dapat mengonfirmasi logbook. Konfirmasi tidak bisa dilakukan atas nama Mentor.".into(),
                ));
            }
            if l.status != "diajukan" {
                return Err(GalatApi::UrutanTidakSah(
                    "Logbook ini tidak sedang menunggu konfirmasi Mentor. Muat ulang antrean untuk melihat status terbarunya.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE logbook SET status = 'dikonfirmasi_mentor', dikonfirmasi_pada = now(), dikonfirmasi_oleh = $2,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id,
                pengguna.id
            )
            .execute(&mut *tx)
            .await?;
            catat_perpindahan(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                "diajukan",
                "dikonfirmasi_mentor",
                "konfirmasi",
                Peran::MentorMitra,
                None,
            )
            .await?;
        }
        AksiLogbook::Validasi => {
            if !sebagai_dosen(&pengguna, &objek) {
                return Err(GalatApi::Dilarang(
                    "Hanya Dosen Pembimbing mahasiswa ini yang dapat memvalidasi logbook. Validasi tidak bisa dilakukan atas nama Dosen.".into(),
                ));
            }
            if l.status != "dikonfirmasi_mentor" {
                return Err(GalatApi::UrutanTidakSah(
                    "Logbook ini belum dikonfirmasi Mentor atau sudah divalidasi. Dosen baru dapat memvalidasi setelah Mentor mengonfirmasi.".into(),
                ));
            }
            if l.dikonfirmasi_oleh == Some(pengguna.id) {
                return Err(GalatApi::Dilarang(
                    "Anda sendiri yang mengonfirmasi logbook ini sebagai Mentor, sehingga tidak boleh memvalidasinya juga. Minta Dosen Pembimbing lain atau pihak yang berwenang.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE logbook SET status = 'divalidasi_pembimbing', divalidasi_pada = now(), divalidasi_oleh = $2,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id,
                pengguna.id
            )
            .execute(&mut *tx)
            .await?;
            catat_perpindahan(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                "dikonfirmasi_mentor",
                "divalidasi_pembimbing",
                "validasi",
                Peran::DosenPembimbing,
                None,
            )
            .await?;
        }
        AksiLogbook::Kembalikan => {
            let mentor = sebagai_mentor(&pengguna, &objek);
            let dosen = sebagai_dosen(&pengguna, &objek);
            if !mentor && !dosen {
                return Err(GalatApi::Dilarang(
                    "Hanya Mentor atau Dosen Pembimbing mahasiswa ini yang dapat mengembalikan logbook.".into(),
                ));
            }
            let (peran, dari) = match l.status.as_str() {
                "diajukan" if mentor => (Peran::MentorMitra, "diajukan"),
                "dikonfirmasi_mentor" if dosen => (Peran::DosenPembimbing, "dikonfirmasi_mentor"),
                "diajukan" | "dikonfirmasi_mentor" => {
                    return Err(GalatApi::Dilarang(
                        "Pada tahap ini giliran pemeriksa lain: Mentor memeriksa logbook yang baru diajukan, Dosen memeriksa yang sudah dikonfirmasi Mentor.".into(),
                    ))
                }
                _ => {
                    return Err(GalatApi::UrutanTidakSah(
                        "Logbook ini tidak sedang menunggu pemeriksaan sehingga tidak bisa dikembalikan. Logbook yang sudah divalidasi terkunci.".into(),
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
                "UPDATE logbook SET status = 'draf', diajukan_pada = NULL, dikonfirmasi_pada = NULL, dikonfirmasi_oleh = NULL,
                        status_sejak = now(), versi = versi + 1, diperbarui_pada = now()
                 WHERE id = $1",
                id
            )
            .execute(&mut *tx)
            .await?;
            catat_perpindahan(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                dari,
                "draf",
                "kembalikan",
                peran,
                Some(alasan),
            )
            .await?;
        }
    }
    let hasil = muat_detail(&mut tx, &pengguna, &objek, l.minggu_mulai).await?;
    tx.commit().await?;
    Ok(Json(hasil))
}

/// Dipakai modul bukti: memuat logbook dan objek berkasnya dalam satu langkah.
pub(super) async fn muat_logbook_dan_objek(
    db: &PgPool,
    logbook_id: Uuid,
) -> Result<(Uuid, String, ObjekBerkas), GalatApi> {
    let l = sqlx::query!(
        r#"SELECT berkas_id, status::text AS "status!" FROM logbook WHERE id = $1"#,
        logbook_id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Logbook tidak ditemukan. Muat ulang daftar logbook.".into())
    })?;
    let objek = muat_objek_berkas(db, l.berkas_id).await?;
    Ok((l.berkas_id, l.status, objek))
}
