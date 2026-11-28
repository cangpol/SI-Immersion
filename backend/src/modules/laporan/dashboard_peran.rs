//! Dashboard Berkas Saya (mahasiswa), Bimbingan (Dosen Pembimbing, Mentor Mitra), Mitra (PIC Mitra, Biro Kerja Sama),
//! dan Keuangan (Biro Keuangan), M12. Hanya membaca dan disaring peran serta cakupan di server: mahasiswa hanya
//! berkasnya, dosen dan mentor hanya mahasiswa bimbingannya, PIC Mitra hanya mitranya. Aturan "lunas" dipakai ulang dari
//! modul Keuangan (`status_keuangan`) dan rekognisi dari tabel Rekognisi, sehingga tidak ada hitungan kedua.
//! Belum ada: skor evaluasi mitra (tidak ada tabelnya) dan tenggat tugas (tenggat per tahap belum disepakati).

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use super::indikator::STATUS_PESERTA;
use crate::{
    app::Status,
    auth::{wajib_peran, Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
    modules::{
        asesmen::rekognisi::TOTAL_SKS,
        keuangan::tagihan::{status_keuangan, StatusKeuangan},
    },
    workflow::StatusBerkas,
};

/// Status berkas yang masih dibimbing: dari LA lengkap sampai dinilai.
const STATUS_BIMBINGAN: &[&str] = &["la_lengkap", "berjalan", "intervensi", "selesai", "dinilai"];

fn teks(daftar: &[&str]) -> Vec<String> {
    daftar.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPeriode {
    /// Periode yang dilaporkan.
    pub periode_id: Uuid,
}

// ---------------------------------------------------------------------------------------------------------------
// Berkas Saya

#[derive(Debug, Serialize, ToSchema)]
pub struct LogbookSaya {
    pub draf: i64,
    pub diajukan: i64,
    pub dikonfirmasi_mentor: i64,
    pub divalidasi_pembimbing: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NilaiSemesterSaya {
    pub semester: i16,
    /// `dibuka`, `komponen_terisi`, `ditetapkan`, atau `terposting`.
    pub status: String,
    /// Kosong sampai Kaprodi menetapkan nilai semester.
    pub nilai: Option<f64>,
    pub huruf: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RingkasanBerkasSaya {
    pub berkas_id: Uuid,
    pub periode: String,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    /// Tahap 3 sampai 8; kosong pada status akhir.
    pub tahap: Option<i16>,
    pub logbook: LogbookSaya,
    pub nilai: Vec<NilaiSemesterSaya>,
    /// SKS yang sudah direkognisi (versi terbaru tiap mata kuliah).
    pub sks_direkognisi: i64,
    pub total_sks: i64,
    pub keuangan: StatusKeuangan,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardBerkasSaya {
    /// Kosong bila Anda belum punya berkas pada periode mana pun.
    pub berkas: Option<RingkasanBerkasSaya>,
}

/// Dashboard Berkas Saya: berkas terbaru milik mahasiswa yang masuk, dengan logbook, nilai semester, SKS, dan administrasi.
#[utoipa::path(get, path = "/api/laporan/berkas-saya", operation_id = "laporan_berkas_saya", responses(
    (status = 200, body = DashboardBerkasSaya),
    (status = 403, body = BodyGalat, description = "Hanya mahasiswa"),
))]
pub async fn berkas_saya(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<DashboardBerkasSaya>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Mahasiswa])?;
    let db = &status.db;
    let Some(b) = sqlx::query!(
        r#"SELECT b.id, pe.nama AS periode, b.status AS "status: StatusBerkas", b.tahap AS "tahap?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN periode pe ON pe.id = b.periode_id
           WHERE m.pengguna_id = $1
           ORDER BY pe.tanggal_buka DESC LIMIT 1"#,
        pengguna.id
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(Json(DashboardBerkasSaya { berkas: None }));
    };
    let lb = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE status = 'draf') AS "draf!",
                  count(*) FILTER (WHERE status = 'diajukan') AS "diajukan!",
                  count(*) FILTER (WHERE status = 'dikonfirmasi_mentor') AS "konfirmasi!",
                  count(*) FILTER (WHERE status = 'divalidasi_pembimbing') AS "valid!"
           FROM logbook WHERE berkas_id = $1"#,
        b.id
    )
    .fetch_one(db)
    .await?;
    let nilai = sqlx::query!(
        r#"SELECT semester, status::text AS "status!", nilai_semester::float8 AS "nilai?", nilai_huruf
           FROM penilaian WHERE berkas_id = $1 ORDER BY semester"#,
        b.id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| NilaiSemesterSaya {
        semester: r.semester,
        status: r.status,
        nilai: r.nilai,
        huruf: r.nilai_huruf,
    })
    .collect();
    let sks = sqlx::query_scalar!(
        r#"SELECT COALESCE(sum(x.sks), 0)::bigint AS "sks!" FROM (
               SELECT DISTINCT ON (kode_mk) sks FROM rekognisi WHERE berkas_id = $1 ORDER BY kode_mk, versi DESC) x"#,
        b.id
    )
    .fetch_one(db)
    .await?;
    let keuangan = status_keuangan(db, b.id).await?;
    Ok(Json(DashboardBerkasSaya {
        berkas: Some(RingkasanBerkasSaya {
            berkas_id: b.id,
            periode: b.periode,
            status_label: b.status.label(),
            status: b.status,
            tahap: b.tahap,
            logbook: LogbookSaya {
                draf: lb.draf,
                diajukan: lb.diajukan,
                dikonfirmasi_mentor: lb.konfirmasi,
                divalidasi_pembimbing: lb.valid,
            },
            nilai,
            sks_direkognisi: sks,
            total_sks: TOTAL_SKS,
            keuangan,
        }),
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Bimbingan

#[derive(Debug, Serialize, ToSchema)]
pub struct MahasiswaBimbingan {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    /// Logbook yang menunggu giliran Anda: Mentor Mitra mengonfirmasi, Dosen Pembimbing memvalidasi.
    pub logbook_menunggu: i64,
    /// Peringatan dini yang masih terbuka: `logbook_telat`, `nilai_formatif_rendah`, `kehadiran_rendah`.
    pub peringatan: Vec<String>,
    /// Semester penilaian yang masih terbuka (belum ditetapkan Kaprodi).
    pub penilaian_terbuka: Vec<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardBimbingan {
    pub mahasiswa: Vec<MahasiswaBimbingan>,
    pub logbook_menunggu: i64,
    pub dengan_peringatan: i64,
}

/// Dashboard Bimbingan: mahasiswa bimbingan Anda (Dosen Pembimbing) atau yang Anda dampingi di mitra (Mentor Mitra).
#[utoipa::path(get, path = "/api/laporan/bimbingan", operation_id = "laporan_bimbingan", responses(
    (status = 200, body = DashboardBimbingan),
    (status = 403, body = BodyGalat, description = "Hanya Dosen Pembimbing dan Mentor Mitra"),
))]
pub async fn bimbingan(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<DashboardBimbingan>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::DosenPembimbing, Peran::MentorMitra])?;
    let dosen = pengguna.punya_peran(Peran::DosenPembimbing);
    let mentor = pengguna.punya_peran(Peran::MentorMitra);
    let mahasiswa: Vec<MahasiswaBimbingan> = sqlx::query!(
        r#"SELECT b.id, m.nim, m.nama, b.status AS "status: StatusBerkas",
                  (SELECT count(*) FROM logbook l WHERE l.berkas_id = b.id
                      AND (($3::boolean AND l.status = 'diajukan') OR ($2::boolean AND l.status = 'dikonfirmasi_mentor'))) AS "menunggu!",
                  ARRAY(SELECT jenis FROM peringatan_tercatat p
                         WHERE p.berkas_id = b.id AND p.selesai_pada IS NULL ORDER BY jenis) AS "peringatan!",
                  ARRAY(SELECT semester::int FROM penilaian n
                         WHERE n.berkas_id = b.id AND n.status IN ('dibuka', 'komponen_terisi') ORDER BY semester) AS "penilaian!"
           FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.status::text = ANY($4::text[])
             AND (($2::boolean AND EXISTS (SELECT 1 FROM dosen d WHERE d.id = b.dosen_pembimbing_id AND d.pengguna_id = $1
                                              AND pembimbing_aktif(d.id, m.prodi_id)))
               OR ($3::boolean AND EXISTS (SELECT 1 FROM penempatan pe
                                            WHERE pe.berkas_id = b.id AND pe.status = 'aktif' AND pe.mentor_id = $1)))
           ORDER BY m.nama"#,
        pengguna.id,
        dosen,
        mentor,
        &teks(STATUS_BIMBINGAN)
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| MahasiswaBimbingan {
        berkas_id: r.id,
        nim: r.nim,
        mahasiswa: r.nama,
        status_label: r.status.label(),
        status: r.status,
        logbook_menunggu: r.menunggu,
        peringatan: r.peringatan,
        penilaian_terbuka: r.penilaian,
    })
    .collect();
    Ok(Json(DashboardBimbingan {
        logbook_menunggu: mahasiswa.iter().map(|m| m.logbook_menunggu).sum(),
        dengan_peringatan: mahasiswa
            .iter()
            .filter(|m| !m.peringatan.is_empty())
            .count() as i64,
        mahasiswa,
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Mitra

#[derive(Debug, Serialize, ToSchema)]
pub struct BarisMitra {
    pub mitra_id: Uuid,
    pub nama: String,
    pub kandidat_diajukan: i64,
    pub kandidat_diterima: i64,
    /// Mahasiswa yang sudah atau sedang menjalani pelaksanaan di mitra ini pada periode.
    pub peserta: i64,
    /// Kuota lowongan yang dipublikasikan untuk periode berikutnya.
    pub kapasitas_berikutnya: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardMitra {
    pub periode_id: Uuid,
    pub periode: String,
    /// Kosong bila periode berikutnya belum dijadwalkan.
    pub periode_berikutnya: Option<String>,
    pub mitra: Vec<BarisMitra>,
}

/// Dashboard Mitra: kandidat, peserta, dan kapasitas periode berikutnya. PIC Mitra hanya melihat mitranya; Biro Kerja Sama semua mitra aktif.
#[utoipa::path(get, path = "/api/laporan/mitra", operation_id = "laporan_mitra", params(ParameterPeriode), responses(
    (status = 200, body = DashboardMitra),
    (status = 403, body = BodyGalat, description = "Hanya PIC Mitra dan Biro Kerja Sama"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn mitra(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPeriode>,
) -> Result<Json<DashboardMitra>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::PicMitra, Peran::BiroKerjaSama])?;
    let semua = pengguna.punya_peran(Peran::BiroKerjaSama);
    let ids: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::PicMitra)
        .filter_map(|p| match p.cakupan {
            Cakupan::Mitra(id) => Some(id),
            _ => None,
        })
        .collect();
    let db = &status.db;
    let periode = sqlx::query_scalar!("SELECT nama FROM periode WHERE id = $1", q.periode_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
        })?;
    let berikutnya = sqlx::query!(
        "SELECT id, nama FROM periode
         WHERE tanggal_buka > (SELECT tanggal_buka FROM periode WHERE id = $1)
         ORDER BY tanggal_buka LIMIT 1",
        q.periode_id
    )
    .fetch_optional(db)
    .await?;
    let mitra = sqlx::query!(
        r#"SELECT mt.id, mt.nama,
                  (SELECT count(*) FROM kandidat k
                     JOIN lowongan l ON l.id = k.lowongan_id
                     JOIN berkas_immersion b ON b.id = k.berkas_id
                    WHERE l.mitra_id = mt.id AND b.periode_id = $1 AND k.status = 'diajukan') AS "diajukan!",
                  (SELECT count(*) FROM kandidat k
                     JOIN lowongan l ON l.id = k.lowongan_id
                     JOIN berkas_immersion b ON b.id = k.berkas_id
                    WHERE l.mitra_id = mt.id AND b.periode_id = $1 AND k.status = 'diterima') AS "diterima!",
                  (SELECT count(DISTINCT b.id) FROM penempatan pe
                     JOIN lowongan l ON l.id = pe.lowongan_id
                     JOIN berkas_immersion b ON b.id = pe.berkas_id
                    WHERE l.mitra_id = mt.id AND b.periode_id = $1 AND b.status::text = ANY($2::text[])) AS "peserta!",
                  (SELECT COALESCE(sum(l.kuota), 0) FROM lowongan l JOIN program p ON p.id = l.program_id
                    WHERE l.mitra_id = mt.id AND l.status = 'dipublikasikan' AND p.periode_id = $3) AS "kapasitas!"
           FROM mitra mt
           WHERE mt.status = 'aktif' AND ($4::boolean OR mt.id = ANY($5::uuid[]))
           ORDER BY mt.nama"#,
        q.periode_id,
        &teks(STATUS_PESERTA),
        berikutnya.as_ref().map(|b| b.id),
        semua,
        &ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| BarisMitra {
        mitra_id: r.id,
        nama: r.nama,
        kandidat_diajukan: r.diajukan,
        kandidat_diterima: r.diterima,
        peserta: r.peserta,
        kapasitas_berikutnya: r.kapasitas,
    })
    .collect();
    Ok(Json(DashboardMitra {
        periode_id: q.periode_id,
        periode,
        periode_berikutnya: berikutnya.map(|b| b.nama),
        mitra,
    }))
}

// ---------------------------------------------------------------------------------------------------------------
// Keuangan

#[derive(Debug, Serialize, ToSchema)]
pub struct KeuanganProgram {
    pub skema: String,
    pub komponen: i64,
    /// Jumlah tagihan yang sudah terbit, dalam rupiah.
    pub ditagih: i64,
    pub lunas: i64,
    pub belum_lunas: i64,
    /// Lunas dibanding ditagih; kosong bila belum ada tagihan.
    pub persen_lunas: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BerkasTertahan {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub belum_lunas: i64,
    pub belum_terbit: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardKeuangan {
    pub periode_id: Uuid,
    pub periode: String,
    pub program: Vec<KeuanganProgram>,
    /// Berkas sudah dinilai tetapi administrasinya belum lunas, jadi rekognisi belum bisa diposting.
    pub tertahan: Vec<BerkasTertahan>,
}

/// Dashboard Keuangan: tagihan dan pelunasan per program, serta berkas yang tertahan karena administrasi.
#[utoipa::path(get, path = "/api/laporan/keuangan", operation_id = "laporan_keuangan", params(ParameterPeriode), responses(
    (status = 200, body = DashboardKeuangan),
    (status = 403, body = BodyGalat, description = "Hanya Biro Keuangan"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn keuangan(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPeriode>,
) -> Result<Json<DashboardKeuangan>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroKeuangan])?;
    let db = &status.db;
    let periode = sqlx::query_scalar!("SELECT nama FROM periode WHERE id = $1", q.periode_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
        })?;
    let program: Vec<KeuanganProgram> = sqlx::query!(
        r#"SELECT s.nama AS skema,
                  (SELECT count(*) FROM komponen_biaya k WHERE k.program_id = p.id) AS "komponen!",
                  COALESCE(sum(t.jumlah), 0)::bigint AS "ditagih!",
                  COALESCE(sum(t.jumlah) FILTER (WHERE t.status = 'lunas'), 0)::bigint AS "lunas!"
           FROM program p
           JOIN skema s ON s.id = p.skema_id
           LEFT JOIN berkas_immersion b ON b.program_id = p.id
           LEFT JOIN tagihan t ON t.berkas_id = b.id
           WHERE p.periode_id = $1
           GROUP BY p.id, s.nama ORDER BY s.nama"#,
        q.periode_id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| KeuanganProgram {
        skema: r.skema,
        komponen: r.komponen,
        ditagih: r.ditagih,
        lunas: r.lunas,
        belum_lunas: r.ditagih - r.lunas,
        persen_lunas: (r.ditagih > 0)
            .then(|| (r.lunas as f64 * 1000.0 / r.ditagih as f64).round() / 10.0),
    })
    .collect();
    let dinilai = sqlx::query!(
        r#"SELECT b.id, m.nim, m.nama
           FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.periode_id = $1 AND b.status = 'dinilai' ORDER BY m.nim"#,
        q.periode_id
    )
    .fetch_all(db)
    .await?;
    let mut tertahan = Vec::new();
    for b in dinilai {
        let k = status_keuangan(db, b.id).await?;
        if !k.lunas {
            tertahan.push(BerkasTertahan {
                berkas_id: b.id,
                nim: b.nim,
                mahasiswa: b.nama,
                belum_lunas: k.belum_lunas,
                belum_terbit: k.belum_terbit,
            });
        }
    }
    Ok(Json(DashboardKeuangan {
        periode_id: q.periode_id,
        periode,
        program,
        tertahan,
    }))
}
