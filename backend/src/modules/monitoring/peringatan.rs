//! Peringatan dini (M7): tiga aturan yang DITURUNKAN saat dibaca, bukan disalin ke tabel, jadi begitu logbook diajukan,
//! nilai dikoreksi, atau ambang diubah, peringatannya hilang sendiri. Hanya ambang per periode yang disimpan.
//!
//! - Logbook telat: jumlah minggu yang tenggatnya (Senin 23.59 WIB minggu berikutnya) sudah lewat dan logbooknya belum
//!   diajukan (tidak ada, atau masih draf). Peringatan bila jumlahnya mencapai ambang.
//! - Nilai formatif rendah: nilai progress report terbaru (bulan terakhir, versi terakhir) di bawah ambang.
//! - Kehadiran rendah: hari hadir tervalidasi dibagi hari kerja menurut jadwal LA, dari mulai penempatan sampai kemarin,
//!   di bawah ambang. Hari dengan izin sakit atau izin yang disetujui tidak dihitung sebagai hari wajib.
//!
//! Hanya berkas yang sedang berjalan atau dalam intervensi dinilai. Tenggat respons 2 hari kerja dan eskalasi ke Kepala
//! Biro dikerjakan pekerja notifikasi, karena butuh waktu "pertama terdeteksi".

use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran::Cakupan, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::presensi::jadwal::{self, SlotJadwal},
};

/// Usulan awal; Kepala Biro mengubahnya per periode. Logbook: dari spesifikasi ("2 logbook telat").
pub const BAWAAN_LOGBOOK_TELAT: i16 = 2;
pub const BAWAAN_NILAI_FORMATIF: i16 = 60;
pub const BAWAAN_KEHADIRAN_PERSEN: i16 = 75;
/// Persentase kehadiran baru dinilai setelah sekian hari kerja, supaya minggu pertama tidak memicu peringatan palsu.
pub const MIN_HARI_KERJA: i32 = 5;

const PERAN_LIHAT: &[Peran] = &[
    Peran::DosenPembimbing,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];
const PERAN_BACA_AMBANG: &[Peran] = &[
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

// ---------------------------------------------------------------------------------------------------------------
// Perhitungan murni

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kehadiran {
    pub hadir: i32,
    pub wajib: i32,
}

impl Kehadiran {
    /// Persen hadir; kosong bila belum ada hari wajib.
    pub fn persen(&self) -> Option<f64> {
        (self.wajib > 0).then(|| f64::from(self.hadir) * 100.0 / f64::from(self.wajib))
    }

    /// Di bawah ambang (persen bulat). Tepat di ambang masih lolos. Belum dinilai sebelum `MIN_HARI_KERJA`.
    pub fn rendah(&self, ambang_persen: i16) -> bool {
        self.wajib >= MIN_HARI_KERJA && self.hadir * 100 < i32::from(ambang_persen) * self.wajib
    }
}

/// Menghitung kehadiran dari `mulai` sampai KEMARIN (hari ini belum lengkap). Hari wajib = hari kerja menurut jadwal LA
/// yang bukan hari izin; hari hadir hanya dihitung pada hari wajib.
pub fn hitung_kehadiran(
    jadwal: &[SlotJadwal],
    mulai: NaiveDate,
    hari_ini: NaiveDate,
    hadir: &[NaiveDate],
    dikecualikan: &[NaiveDate],
) -> Kehadiran {
    let mut k = Kehadiran { hadir: 0, wajib: 0 };
    let mut hari = mulai;
    while hari < hari_ini {
        if jadwal::hari_kerja(jadwal, hari) && !dikecualikan.contains(&hari) {
            k.wajib += 1;
            if hadir.contains(&hari) {
                k.hadir += 1;
            }
        }
        hari += chrono::Duration::days(1);
    }
    k
}

fn persen_teks(nilai: f64) -> String {
    format!("{nilai:.1}").replace('.', ",")
}

// ---------------------------------------------------------------------------------------------------------------
// Ambang per periode

#[derive(Debug, Serialize, ToSchema)]
pub struct AmbangDto {
    pub periode_id: Uuid,
    /// Peringatan bila jumlah logbook yang lewat tenggat dan belum diajukan mencapai angka ini.
    pub logbook_telat_maks: i16,
    /// Peringatan bila nilai formatif terbaru di bawah angka ini (1 sampai 100).
    pub nilai_formatif_min: i16,
    /// Peringatan bila kehadiran tervalidasi di bawah angka ini (1 sampai 100).
    pub kehadiran_min_persen: i16,
    /// Belum diatur untuk periode ini: nilai bawaan yang berlaku.
    pub bawaan: bool,
    /// UTC, ISO 8601; kosong bila masih bawaan.
    pub diubah_pada: Option<String>,
}

async fn muat_ambang(db: &sqlx::PgPool, periode_id: Uuid) -> Result<AmbangDto, GalatApi> {
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM periode WHERE id = $1) AS "ada!""#,
        periode_id
    )
    .fetch_one(db)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan(
            "Periode tidak ditemukan. Pilih periode dari daftar periode.".into(),
        ));
    }
    let a = sqlx::query!(
        r#"SELECT logbook_telat_maks, nilai_formatif_min, kehadiran_min_persen,
                  to_char(diubah_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diubah_pada!"
           FROM ambang_peringatan WHERE periode_id = $1"#,
        periode_id
    )
    .fetch_optional(db)
    .await?;
    Ok(match a {
        Some(a) => AmbangDto {
            periode_id,
            logbook_telat_maks: a.logbook_telat_maks,
            nilai_formatif_min: a.nilai_formatif_min,
            kehadiran_min_persen: a.kehadiran_min_persen,
            bawaan: false,
            diubah_pada: Some(a.diubah_pada),
        },
        None => AmbangDto {
            periode_id,
            logbook_telat_maks: BAWAAN_LOGBOOK_TELAT,
            nilai_formatif_min: BAWAAN_NILAI_FORMATIF,
            kehadiran_min_persen: BAWAAN_KEHADIRAN_PERSEN,
            bawaan: true,
            diubah_pada: None,
        },
    })
}

/// Ambang peringatan dini sebuah periode (nilai bawaan bila belum diatur). Staf, Kepala Biro, dan Kaprodi.
#[utoipa::path(get, path = "/api/monitoring/periode/{id}/ambang", operation_id = "monitoring_ambang",
    params(("id" = Uuid, Path, description = "ID periode")), responses(
    (status = 200, body = AmbangDto),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang membaca"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn ambang(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(periode_id): Path<Uuid>,
) -> Result<Json<AmbangDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA_AMBANG)?;
    Ok(Json(muat_ambang(&status.db, periode_id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAmbang {
    /// 1 sampai 10.
    pub logbook_telat_maks: i16,
    /// 1 sampai 100.
    pub nilai_formatif_min: i16,
    /// 1 sampai 100.
    pub kehadiran_min_persen: i16,
}

/// Kepala Biro mengatur ambang untuk satu periode. Berlaku langsung pada peringatan yang dibaca sesudahnya; perubahan
/// tercatat di audit dengan nilai lama dan baru.
#[utoipa::path(put, path = "/api/monitoring/periode/{id}/ambang", operation_id = "monitoring_atur_ambang",
    params(("id" = Uuid, Path, description = "ID periode")), request_body = BodyAmbang, responses(
    (status = 200, body = AmbangDto),
    (status = 403, body = BodyGalat, description = "Hanya Kepala Biro Immersion"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
    (status = 422, body = BodyGalat, description = "Angka di luar rentang"),
))]
pub async fn atur_ambang(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(periode_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAmbang>,
) -> Result<Json<AmbangDto>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::KepalaBiroImmersion])?;
    for (nilai, nama, maks) in [
        (b.logbook_telat_maks, "Batas logbook telat", 10),
        (b.nilai_formatif_min, "Batas nilai formatif", 100),
        (b.kehadiran_min_persen, "Batas kehadiran", 100),
    ] {
        if !(1..=maks).contains(&nilai) {
            return Err(GalatApi::DataTidakValid(format!(
                "{nama} harus berupa angka bulat 1 sampai {maks}. Perbaiki angkanya lalu simpan lagi."
            )));
        }
    }
    let lama = muat_ambang(&status.db, periode_id).await?;
    let mut tx = status.db.begin().await?;
    sqlx::query!(
        "INSERT INTO ambang_peringatan (periode_id, logbook_telat_maks, nilai_formatif_min, kehadiran_min_persen, diubah_oleh)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (periode_id) DO UPDATE SET logbook_telat_maks = EXCLUDED.logbook_telat_maks,
             nilai_formatif_min = EXCLUDED.nilai_formatif_min,
             kehadiran_min_persen = EXCLUDED.kehadiran_min_persen,
             diubah_oleh = EXCLUDED.diubah_oleh, diubah_pada = now()",
        periode_id,
        b.logbook_telat_maks,
        b.nilai_formatif_min,
        b.kehadiran_min_persen,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "atur_ambang_peringatan",
            entitas: "ambang_peringatan",
            entitas_id: Some(periode_id),
            peran: Some(Peran::KepalaBiroImmersion),
            nilai_lama: Some(json!({
                "logbook_telat_maks": lama.logbook_telat_maks,
                "nilai_formatif_min": lama.nilai_formatif_min,
                "kehadiran_min_persen": lama.kehadiran_min_persen,
                "bawaan": lama.bawaan,
            })),
            nilai_baru: Some(json!({
                "logbook_telat_maks": b.logbook_telat_maks,
                "nilai_formatif_min": b.nilai_formatif_min,
                "kehadiran_min_persen": b.kehadiran_min_persen,
            })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_ambang(&status.db, periode_id).await?))
}

// ---------------------------------------------------------------------------------------------------------------
// Peringatan

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisPeringatan {
    LogbookTelat,
    NilaiFormatifRendah,
    KehadiranRendah,
}

impl JenisPeringatan {
    /// Nama yang sama dengan nilai JSON dan kolom `peringatan_tercatat.jenis`.
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::LogbookTelat => "logbook_telat",
            Self::NilaiFormatifRendah => "nilai_formatif_rendah",
            Self::KehadiranRendah => "kehadiran_rendah",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LogbookTelat => "logbook telat",
            Self::NilaiFormatifRendah => "nilai formatif rendah",
            Self::KehadiranRendah => "kehadiran rendah",
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PeringatanDto {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub jenis: JenisPeringatan,
    /// Angka terukur: jumlah logbook, nilai formatif, atau persen kehadiran (satu desimal).
    pub nilai: f64,
    /// Ambang periode yang dilampaui.
    pub ambang: i16,
    /// Penjelasan dan langkah tindak lanjut.
    pub keterangan: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPeringatan {
    /// Batasi pada satu berkas.
    pub berkas_id: Option<Uuid>,
}

struct Kandidat {
    berkas_id: Uuid,
    mahasiswa: String,
    nim: String,
    prodi: String,
    mulai: NaiveDate,
    hari_ini: NaiveDate,
    jadwal: Option<serde_json::Value>,
    logbook_belum: i64,
    nilai_formatif: Option<i16>,
    hadir: Vec<NaiveDate>,
    dikecualikan: Vec<NaiveDate>,
    program_id: Option<Uuid>,
    ambang_logbook: Option<i16>,
    ambang_nilai: Option<i16>,
    ambang_kehadiran: Option<i16>,
}

impl Kandidat {
    /// Kosong bila LA belum punya jadwal kerja.
    fn kehadiran(&self) -> Option<Kehadiran> {
        let slot = self.jadwal.as_ref().and_then(jadwal::dari_json)?;
        Some(hitung_kehadiran(
            &slot,
            self.mulai,
            self.hari_ini,
            &self.hadir,
            &self.dikecualikan,
        ))
    }
}

fn periksa(k: &Kandidat) -> Vec<PeringatanDto> {
    let dasar = |jenis, nilai: f64, ambang: i16, keterangan: String| PeringatanDto {
        berkas_id: k.berkas_id,
        mahasiswa: k.mahasiswa.clone(),
        nim: k.nim.clone(),
        prodi: k.prodi.clone(),
        jenis,
        nilai,
        ambang,
        keterangan,
    };
    let mut hasil = Vec::new();
    let a_logbook = k.ambang_logbook.unwrap_or(BAWAAN_LOGBOOK_TELAT);
    if k.logbook_belum >= i64::from(a_logbook) {
        hasil.push(dasar(
            JenisPeringatan::LogbookTelat,
            k.logbook_belum as f64,
            a_logbook,
            format!(
                "{} logbook sudah lewat tenggat dan belum diajukan (ambang {a_logbook}). Hubungi mahasiswa dan Mentor untuk mengetahui kendalanya; buka kasus bila perlu pendampingan.",
                k.logbook_belum
            ),
        ));
    }
    let a_nilai = k.ambang_nilai.unwrap_or(BAWAAN_NILAI_FORMATIF);
    if let Some(n) = k.nilai_formatif.filter(|n| *n < a_nilai) {
        hasil.push(dasar(
            JenisPeringatan::NilaiFormatifRendah,
            f64::from(n),
            a_nilai,
            format!(
                "Nilai formatif terbaru dari Mentor {n}, di bawah ambang {a_nilai}. Bicarakan catatan perbaikan Mentor dengan mahasiswa dan jadwalkan bimbingan."
            ),
        ));
    }
    let a_hadir = k.ambang_kehadiran.unwrap_or(BAWAAN_KEHADIRAN_PERSEN);
    if let Some(h) = k.kehadiran() {
        if h.rendah(a_hadir) {
            let persen = h.persen().unwrap_or(0.0);
            hasil.push(dasar(
                JenisPeringatan::KehadiranRendah,
                (persen * 10.0).round() / 10.0,
                a_hadir,
                format!(
                    "Kehadiran tervalidasi {}% ({} dari {} hari kerja), di bawah ambang {a_hadir}%. Tanyakan kendalanya; absen di luar titik yang belum diputuskan Mentor tidak dihitung hadir.",
                    persen_teks(persen),
                    h.hadir,
                    h.wajib
                ),
            ));
        }
    }
    hasil
}

/// Peringatan dini yang berlaku sekarang. Dosen Pembimbing melihat berkas bimbingannya, Kaprodi berkas prodinya, Staf
/// dan Kepala Biro semuanya. Mahasiswa, Mentor, dan PIC Mitra tidak melihatnya.
#[utoipa::path(get, path = "/api/monitoring/peringatan", operation_id = "monitoring_peringatan",
    params(ParameterPeringatan), responses(
    (status = 200, body = Vec<PeringatanDto>),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
))]
pub async fn peringatan(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPeringatan>,
) -> Result<Json<Vec<PeringatanDto>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    let semua = pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion);
    let prodi_kaprodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Kaprodi)
        .filter_map(|p| match &p.cakupan {
            Cakupan::Prodi(id) => Some(*id),
            _ => None,
        })
        .collect();
    Ok(Json(
        hitung(
            &status.db,
            q.berkas_id,
            semua,
            pengguna.id,
            &prodi_kaprodi,
            1000,
        )
        .await?,
    ))
}

/// Berkas Berjalan atau Intervensi dengan penempatan aktif, beserta fakta untuk peringatan dan kehadiran.
/// `semua` = tanpa penyaringan peran; selain itu hanya berkas bimbingan `pengguna_id` atau prodi dalam `prodi`.
async fn muat_kandidat(
    db: &sqlx::PgPool,
    berkas_ids: Option<&[Uuid]>,
    semua: bool,
    pengguna_id: Uuid,
    prodi: &[Uuid],
    batas: i64,
) -> Result<Vec<Kandidat>, sqlx::Error> {
    sqlx::query_as!(
        Kandidat,
        r#"SELECT b.id AS berkas_id, m.nama AS mahasiswa, m.nim, pr.nama AS prodi, b.program_id AS "program_id?",
                  pe.tanggal_mulai AS mulai,
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  la.jadwal_kerja AS "jadwal?: serde_json::Value",
                  (SELECT count(*) FROM generate_series(
                        date_trunc('week', pe.tanggal_mulai::timestamp)::date,
                        LEAST(date_trunc('week', now() AT TIME ZONE 'Asia/Jakarta')::date,
                              COALESCE(pe.tanggal_selesai, 'infinity'::date)),
                        interval '7 days') AS w(senin)
                    WHERE ((w.senin::date + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second') < now()
                      AND NOT EXISTS (SELECT 1 FROM logbook l
                                       WHERE l.penempatan_id = pe.id AND l.minggu_mulai = w.senin::date
                                         AND l.status <> 'draf')) AS "logbook_belum!",
                  (SELECT r.nilai_formatif FROM progress_report r WHERE r.penempatan_id = pe.id
                    ORDER BY r.bulan DESC, r.versi DESC LIMIT 1) AS "nilai_formatif?",
                  COALESCE((SELECT array_agg(DISTINCT p.tanggal) FROM presensi p
                             WHERE p.penempatan_id = pe.id AND p.jenis = 'masuk'
                               AND p.konfirmasi IN ('tidak_perlu', 'dikonfirmasi')), '{}') AS "hadir!: Vec<NaiveDate>",
                  COALESCE((SELECT array_agg(DISTINCT i.tanggal) FROM izin_presensi i
                             WHERE i.penempatan_id = pe.id AND i.jenis IN ('sakit', 'izin')
                               AND i.status = 'disetujui'), '{}') AS "dikecualikan!: Vec<NaiveDate>",
                  a.logbook_telat_maks AS "ambang_logbook?", a.nilai_formatif_min AS "ambang_nilai?",
                  a.kehadiran_min_persen AS "ambang_kehadiran?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN learning_agreement la ON la.penempatan_id = pe.id AND la.status = 'berlaku'
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN ambang_peringatan a ON a.periode_id = b.periode_id
           WHERE b.status IN ('berjalan', 'intervensi')
             AND ($1::uuid[] IS NULL OR b.id = ANY($1))
             AND ($2::bool OR d.pengguna_id = $3 OR m.prodi_id = ANY($4))
           ORDER BY m.nama, b.id
           LIMIT $5"#,
        berkas_ids as Option<&[Uuid]>,
        semua,
        pengguna_id,
        prodi,
        batas
    )
    .fetch_all(db)
    .await
}

/// Menghitung peringatan yang berlaku sekarang. Dipakai endpoint (disaring menurut peran) dan pembangkit (semua berkas).
/// Penyaringan `semua`, `pengguna_id`, dan `prodi` sama dengan `muat_kandidat`.
pub(crate) async fn hitung(
    db: &sqlx::PgPool,
    berkas_id: Option<Uuid>,
    semua: bool,
    pengguna_id: Uuid,
    prodi: &[Uuid],
    batas: i64,
) -> Result<Vec<PeringatanDto>, sqlx::Error> {
    let ids = berkas_id.map(|id| [id]);
    let kandidat = muat_kandidat(
        db,
        ids.as_ref().map(|i| i.as_slice()),
        semua,
        pengguna_id,
        prodi,
        batas,
    )
    .await?;
    Ok(kandidat.iter().flat_map(periksa).collect())
}

/// Kehadiran tervalidasi tiap berkas, dengan perhitungan yang sama dengan peringatan dini. Pemanggil sudah menyaring
/// cakupannya. Berkas tanpa jadwal kerja di LA tidak ikut.
pub(crate) async fn kehadiran_berkas(
    db: &sqlx::PgPool,
    berkas_ids: &[Uuid],
) -> Result<HashMap<Uuid, Kehadiran>, sqlx::Error> {
    Ok(
        muat_kandidat(db, Some(berkas_ids), true, Uuid::nil(), &[], i64::MAX)
            .await?
            .iter()
            .filter_map(|k| Some((k.berkas_id, k.kehadiran()?)))
            .collect(),
    )
}

/// Kehadiran seluruh peserta satu program.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct KehadiranProgram {
    pub peserta: i64,
    pub hadir: i32,
    pub wajib: i32,
}

/// Kehadiran per program yang punya peserta sedang berjalan, dari seluruh berkas.
pub(crate) async fn kehadiran_per_program(
    db: &sqlx::PgPool,
) -> Result<HashMap<Uuid, KehadiranProgram>, sqlx::Error> {
    let mut hasil: HashMap<Uuid, KehadiranProgram> = HashMap::new();
    for k in muat_kandidat(db, None, true, Uuid::nil(), &[], i64::MAX).await? {
        let Some(program) = k.program_id else {
            continue;
        };
        let h = hasil.entry(program).or_default();
        h.peserta += 1;
        if let Some(x) = k.kehadiran() {
            h.hadir += x.hadir;
            h.wajib += x.wajib;
        }
    }
    Ok(hasil)
}

#[cfg(test)]
mod tes {
    use super::*;

    fn tgl(h: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, h).unwrap()
    }

    /// Senin sampai Jumat.
    fn senin_jumat() -> Vec<SlotJadwal> {
        (1..=5)
            .map(|h| SlotJadwal {
                hari: h,
                mulai: "08:00".into(),
                selesai: "17:00".into(),
            })
            .collect()
    }

    // 2 Nov 2026 adalah Senin.
    fn hari_kerja_dua_minggu() -> Vec<NaiveDate> {
        [2, 3, 4, 5, 6, 9, 10, 11, 12, 13]
            .iter()
            .map(|d| tgl(*d))
            .collect()
    }

    #[test]
    fn hari_wajib_hanya_hari_kerja_jadwal_dan_hari_ini_tidak_dihitung() {
        // Mulai Senin 2 Nov, hari ini Senin 16 Nov: dua minggu penuh (10 hari kerja), akhir pekan dilewati.
        let k = hitung_kehadiran(&senin_jumat(), tgl(2), tgl(16), &[], &[]);
        assert_eq!(
            k,
            Kehadiran {
                hadir: 0,
                wajib: 10
            }
        );
        // Hari ini sendiri tidak ikut: hari ini Selasa 17 Nov menambah Senin 16 Nov saja.
        let k = hitung_kehadiran(&senin_jumat(), tgl(2), tgl(17), &[], &[]);
        assert_eq!(k.wajib, 11);
    }

    #[test]
    fn hadir_dihitung_hanya_pada_hari_wajib_dan_izin_dikeluarkan_dari_penyebut() {
        let hadir: Vec<NaiveDate> = hari_kerja_dua_minggu().into_iter().take(8).collect();
        let mut dengan_akhir_pekan = hadir.clone();
        dengan_akhir_pekan.push(tgl(7)); // Sabtu, bukan hari kerja: tidak menambah
        let k = hitung_kehadiran(&senin_jumat(), tgl(2), tgl(16), &dengan_akhir_pekan, &[]);
        assert_eq!(
            k,
            Kehadiran {
                hadir: 8,
                wajib: 10
            }
        );
        // Dua hari izin disetujui keluar dari penyebut: 8 dari 8.
        let k = hitung_kehadiran(&senin_jumat(), tgl(2), tgl(16), &hadir, &[tgl(12), tgl(13)]);
        assert_eq!(k, Kehadiran { hadir: 8, wajib: 8 });
        assert_eq!(k.persen(), Some(100.0));
    }

    #[test]
    fn jadwal_kosong_atau_mulai_hari_ini_tidak_punya_hari_wajib() {
        let k = hitung_kehadiran(&[], tgl(2), tgl(16), &[], &[]);
        assert_eq!(k, Kehadiran { hadir: 0, wajib: 0 });
        assert_eq!(k.persen(), None);
        assert!(!k.rendah(75));
        let k = hitung_kehadiran(&senin_jumat(), tgl(16), tgl(16), &[], &[]);
        assert_eq!(k.wajib, 0);
    }

    #[test]
    fn belum_dinilai_sebelum_lima_hari_kerja() {
        // 4 hari kerja tanpa hadir sama sekali: belum dinilai. Hari kelima: sudah.
        let empat = Kehadiran { hadir: 0, wajib: 4 };
        assert!(!empat.rendah(75));
        let lima = Kehadiran { hadir: 0, wajib: 5 };
        assert!(lima.rendah(75));
    }

    #[test]
    fn tepat_di_ambang_lolos_dan_satu_di_bawahnya_tidak() {
        // 15 dari 20 = 75% persis.
        assert!(!Kehadiran {
            hadir: 15,
            wajib: 20
        }
        .rendah(75));
        assert!(Kehadiran {
            hadir: 14,
            wajib: 20
        }
        .rendah(75));
        // Perbandingan bulat tanpa pembulatan desimal: 74,9% tetap di bawah 75.
        assert!(Kehadiran {
            hadir: 749,
            wajib: 1000
        }
        .rendah(75));
        assert!(!Kehadiran {
            hadir: 100,
            wajib: 100
        }
        .rendah(100));
        assert!(Kehadiran {
            hadir: 99,
            wajib: 100
        }
        .rendah(100));
    }

    #[test]
    fn persen_ditulis_dengan_koma_desimal() {
        assert_eq!(persen_teks(71.428), "71,4");
        assert_eq!(persen_teks(100.0), "100,0");
    }
}
