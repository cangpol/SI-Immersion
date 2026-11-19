//! Dashboard Operasional (Biro Layanan Immersion) dan Prodi (Kaprodi), M12. Hanya membaca, dihitung langsung dari data
//! operasional dan disaring cakupan: Operasional hanya untuk Biro Layanan Immersion, Prodi hanya untuk prodi Kaprodi itu.
//! Corong dihitung dari status berkas sekarang (berkas yang berhenti di jalur keluar seperti mundur tidak ikut
//! tahap berikutnya). "Tugas lewat tenggat per unit" belum ada karena tenggat per tahap masih usulan yang belum
//! disepakati unit (spesifikasi, "Rantai persetujuan harian"); tidak ada angka tenggat yang ditulis di kode.

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use super::indikator::{STATUS_PESERTA, STATUS_SELESAI};
use crate::{
    app::Status,
    auth::{wajib_peran, Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
};

const PERAN_OPERASIONAL: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];

/// Berkas yang sudah melewati eligibilitas, penempatan, dan rekognisi (berdasarkan status sekarang).
const STATUS_ELIGIBLE: &[&str] = &[
    "eligible",
    "matching",
    "diterima_mitra",
    "ditempatkan",
    "la_lengkap",
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
    "direkognisi",
    "ditutup",
];
const STATUS_DITEMPATKAN: &[&str] = &[
    "ditempatkan",
    "la_lengkap",
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
    "direkognisi",
    "ditutup",
];
const STATUS_DIREKOGNISI: &[&str] = &["direkognisi", "ditutup"];

fn teks(daftar: &[&str]) -> Vec<String> {
    daftar.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterDashboard {
    /// Periode yang dilaporkan.
    pub periode_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TahapCorong {
    /// `daftar`, `eligible`, `ditempatkan`, `berjalan`, `selesai`, atau `direkognisi`.
    pub kunci: String,
    pub label: String,
    pub jumlah: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KuotaProgram {
    pub skema: String,
    pub kuota: i64,
    pub terisi: i64,
    /// Terisi dibanding kuota.
    pub persen: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KesiapanGate {
    /// `eligibility` atau `placement`.
    pub jenis: String,
    /// Berkas yang memenuhi status gate dan belum masuk paket yang masih berjalan.
    pub siap_disusun: i64,
    /// Paket berstatus disusun, diajukan, atau direkomendasikan.
    pub paket_berjalan: i64,
    pub paket_ditetapkan: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KasusTerbuka {
    pub terbuka: i64,
    /// Sudah dieskalasi ke tingkat 2.
    pub eskalasi: i64,
    /// Belum ditriase (status dibuka).
    pub belum_ditriase: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardOperasional {
    pub periode_id: Uuid,
    pub periode: String,
    pub corong: Vec<TahapCorong>,
    pub kasus: KasusTerbuka,
    pub program: Vec<KuotaProgram>,
    pub gate: Vec<KesiapanGate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TahapProdi {
    /// Tahap 3 sampai 8.
    pub tahap: i16,
    pub jumlah: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JumlahPerNama {
    pub nama: String,
    pub jumlah: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardProdi {
    pub periode_id: Uuid,
    pub periode: String,
    pub corong: Vec<TahapCorong>,
    /// Berkas per tahap (3 sampai 8) di prodi Anda.
    pub per_tahap: Vec<TahapProdi>,
    /// Berkas berstatus terverifikasi: menunggu validasi akademik Kaprodi.
    pub validasi_menunggu: i64,
    pub skema: Vec<JumlahPerNama>,
    pub mitra: Vec<JumlahPerNama>,
}

async fn nama_periode(db: &sqlx::PgPool, id: Uuid) -> Result<String, GalatApi> {
    sqlx::query_scalar!("SELECT nama FROM periode WHERE id = $1", id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
        })
}

/// Corong enam tahap, dihitung satu kali untuk dua dashboard. `semua` membaca seluruh prodi; selain itu hanya `prodi`.
async fn corong(
    db: &sqlx::PgPool,
    periode_id: Uuid,
    semua: bool,
    prodi: &[Uuid],
) -> Result<Vec<TahapCorong>, GalatApi> {
    let r = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE b.status <> 'draf') AS "daftar!",
                  count(*) FILTER (WHERE b.status::text = ANY($2::text[])) AS "eligible!",
                  count(*) FILTER (WHERE b.status::text = ANY($3::text[])) AS "ditempatkan!",
                  count(*) FILTER (WHERE b.status::text = ANY($4::text[])) AS "berjalan!",
                  count(*) FILTER (WHERE b.status::text = ANY($5::text[])) AS "selesai!",
                  count(*) FILTER (WHERE b.status::text = ANY($6::text[])) AS "direkognisi!"
           FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.periode_id = $1 AND ($7::boolean OR m.prodi_id = ANY($8::uuid[]))"#,
        periode_id,
        &teks(STATUS_ELIGIBLE),
        &teks(STATUS_DITEMPATKAN),
        &teks(STATUS_PESERTA),
        &teks(STATUS_SELESAI),
        &teks(STATUS_DIREKOGNISI),
        semua,
        prodi
    )
    .fetch_one(db)
    .await?;
    let t = |kunci: &str, label: &str, jumlah: i64| TahapCorong {
        kunci: kunci.into(),
        label: label.into(),
        jumlah,
    };
    Ok(vec![
        t("daftar", "Mendaftar", r.daftar),
        t("eligible", "Eligible", r.eligible),
        t("ditempatkan", "Ditempatkan", r.ditempatkan),
        t("berjalan", "Berjalan", r.berjalan),
        t("selesai", "Selesai", r.selesai),
        t("direkognisi", "Direkognisi", r.direkognisi),
    ])
}

/// Dashboard Operasional: corong periode, kasus terbuka, kuota dan keterisian program, serta kesiapan paket gate.
#[utoipa::path(get, path = "/api/laporan/operasional", operation_id = "laporan_operasional", params(ParameterDashboard), responses(
    (status = 200, body = DashboardOperasional),
    (status = 403, body = BodyGalat, description = "Hanya Biro Layanan Immersion"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn operasional(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterDashboard>,
) -> Result<Json<DashboardOperasional>, GalatApi> {
    wajib_peran(&pengguna, PERAN_OPERASIONAL)?;
    let db = &status.db;
    let periode = nama_periode(db, q.periode_id).await?;
    let corong = corong(db, q.periode_id, true, &[]).await?;
    let k = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE k.status <> 'ditutup') AS "terbuka!",
                  count(*) FILTER (WHERE k.status <> 'ditutup' AND k.tingkat = 2) AS "eskalasi!",
                  count(*) FILTER (WHERE k.status = 'dibuka') AS "belum!"
           FROM kasus k JOIN berkas_immersion b ON b.id = k.berkas_id WHERE b.periode_id = $1"#,
        q.periode_id
    )
    .fetch_one(db)
    .await?;
    let program = sqlx::query!(
        r#"SELECT s.nama AS skema, p.kuota::bigint AS "kuota!",
                  count(b.id) FILTER (WHERE b.status::text = ANY($2::text[])) AS "terisi!"
           FROM program p
           JOIN skema s ON s.id = p.skema_id
           LEFT JOIN berkas_immersion b ON b.program_id = p.id
           WHERE p.periode_id = $1
           GROUP BY p.id, s.nama, p.kuota ORDER BY s.nama"#,
        q.periode_id,
        &teks(STATUS_DITEMPATKAN)
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| KuotaProgram {
        skema: r.skema,
        kuota: r.kuota,
        terisi: r.terisi,
        persen: (r.terisi as f64 * 1000.0 / r.kuota as f64).round() / 10.0,
    })
    .collect();
    let gate = sqlx::query!(
        r#"SELECT j.jenis::text AS "jenis!",
                  (SELECT count(*) FROM berkas_immersion b
                    WHERE b.periode_id = $1
                      AND b.status::text = CASE j.jenis WHEN 'eligibility' THEN 'eligible' ELSE 'la_lengkap' END
                      AND NOT EXISTS (SELECT 1 FROM paket_gate_berkas gb JOIN paket_gate g ON g.id = gb.paket_id
                                       WHERE gb.berkas_id = b.id AND g.jenis = j.jenis AND g.status <> 'dikembalikan')) AS "siap!",
                  (SELECT count(*) FROM paket_gate g WHERE g.periode_id = $1 AND g.jenis = j.jenis
                      AND g.status IN ('disusun', 'diajukan', 'direkomendasikan')) AS "berjalan!",
                  (SELECT count(*) FROM paket_gate g WHERE g.periode_id = $1 AND g.jenis = j.jenis
                      AND g.status = 'ditetapkan') AS "ditetapkan!"
           FROM unnest(ARRAY['eligibility', 'placement']::jenis_gate[]) AS j(jenis)"#,
        q.periode_id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| KesiapanGate {
        jenis: r.jenis,
        siap_disusun: r.siap,
        paket_berjalan: r.berjalan,
        paket_ditetapkan: r.ditetapkan,
    })
    .collect();
    Ok(Json(DashboardOperasional {
        periode_id: q.periode_id,
        periode,
        corong,
        kasus: KasusTerbuka {
            terbuka: k.terbuka,
            eskalasi: k.eskalasi,
            belum_ditriase: k.belum,
        },
        program,
        gate,
    }))
}

/// Dashboard Prodi: corong per tahap, validasi yang menunggu, serta sebaran skema dan mitra, hanya untuk prodi Kaprodi.
#[utoipa::path(get, path = "/api/laporan/prodi", operation_id = "laporan_prodi", params(ParameterDashboard), responses(
    (status = 200, body = DashboardProdi),
    (status = 403, body = BodyGalat, description = "Hanya Kaprodi"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn prodi(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterDashboard>,
) -> Result<Json<DashboardProdi>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Kaprodi])?;
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Kaprodi)
        .filter_map(|p| match p.cakupan {
            Cakupan::Prodi(id) => Some(id),
            _ => None,
        })
        .collect();
    let db = &status.db;
    let periode = nama_periode(db, q.periode_id).await?;
    let corong = corong(db, q.periode_id, false, &prodi).await?;
    let per_tahap = sqlx::query!(
        r#"SELECT b.tahap AS "tahap!", count(*) AS "jumlah!"
           FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.periode_id = $1 AND m.prodi_id = ANY($2::uuid[]) AND b.tahap IS NOT NULL
           GROUP BY b.tahap ORDER BY b.tahap"#,
        q.periode_id,
        &prodi
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| TahapProdi {
        tahap: r.tahap,
        jumlah: r.jumlah,
    })
    .collect();
    let validasi_menunggu = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!"
           FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.periode_id = $1 AND m.prodi_id = ANY($2::uuid[]) AND b.status = 'terverifikasi'"#,
        q.periode_id,
        &prodi
    )
    .fetch_one(db)
    .await?;
    let skema = sqlx::query!(
        r#"SELECT s.nama, count(*) AS "jumlah!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN program p ON p.id = b.program_id
           JOIN skema s ON s.id = p.skema_id
           WHERE b.periode_id = $1 AND m.prodi_id = ANY($2::uuid[]) AND b.status <> 'draf'
           GROUP BY s.nama ORDER BY s.nama"#,
        q.periode_id,
        &prodi
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| JumlahPerNama {
        nama: r.nama,
        jumlah: r.jumlah,
    })
    .collect();
    let mitra = sqlx::query!(
        r#"SELECT mt.nama, count(DISTINCT b.id) AS "jumlah!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN penempatan pe ON pe.berkas_id = b.id
           JOIN lowongan l ON l.id = pe.lowongan_id
           JOIN mitra mt ON mt.id = l.mitra_id
           WHERE b.periode_id = $1 AND m.prodi_id = ANY($2::uuid[])
           GROUP BY mt.nama ORDER BY count(DISTINCT b.id) DESC, mt.nama"#,
        q.periode_id,
        &prodi
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| JumlahPerNama {
        nama: r.nama,
        jumlah: r.jumlah,
    })
    .collect();
    Ok(Json(DashboardProdi {
        periode_id: q.periode_id,
        periode,
        corong,
        per_tahap,
        validasi_menunggu,
        skema,
        mitra,
    }))
}
