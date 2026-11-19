//! Indikator utama per periode (M12). Semua angka dihitung langsung dari data operasional lewat SQL agregat; tidak ada
//! tabel ringkasan, jadi tidak ada angka yang bisa menyimpang dari datanya. Dashboard Pimpinan dan Mutu (dan ekspor
//! berikutnya) membaca fungsi yang sama. Kueri selalu disaring cakupan peran: Kaprodi prodinya, Dekan fakultasnya.
//! Indikator tanpa data bernilai kosong (bukan 0%), dan hasil survei memakai pagar anonimitas yang sama dengan rekap survei.

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{Cakupan, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
    modules::{asesmen::rekognisi::TOTAL_SKS, outcome::rekap::MINIMAL_RESPONDEN},
};

/// Peran yang membaca seluruh prodi. Kaprodi dan Dekan dibatasi prodi dan fakultasnya.
const PERAN_SEMUA: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Lpm,
    Peran::WrAkademik,
    Peran::Rektor,
];

/// Berkas yang sudah atau sedang menjalani pelaksanaan.
pub(crate) const STATUS_PESERTA: &[&str] = &[
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
    "direkognisi",
    "ditutup",
];
/// Berkas yang pelaksanaannya sudah selesai.
pub(crate) const STATUS_SELESAI: &[&str] = &["selesai", "dinilai", "direkognisi", "ditutup"];

fn teks(daftar: &[&str]) -> Vec<String> {
    daftar.iter().map(|s| s.to_string()).collect()
}

fn bulat(x: f64, desimal: f64) -> f64 {
    (x * desimal).round() / desimal
}

/// Cakupan baca seorang pengguna terhadap data berkas.
pub(crate) struct CakupanBaca {
    pub semua: bool,
    pub prodi: Vec<Uuid>,
    pub fakultas: Vec<String>,
}

/// Menentukan cakupan baca, atau 403 bila peran tidak berwenang membaca indikator.
pub(crate) fn cakupan_baca(pengguna: &Pengguna) -> Result<CakupanBaca, GalatApi> {
    let semua = pengguna
        .peran
        .iter()
        .any(|p| PERAN_SEMUA.contains(&p.peran));
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Kaprodi)
        .filter_map(|p| match p.cakupan {
            Cakupan::Prodi(id) => Some(id),
            _ => None,
        })
        .collect();
    let fakultas: Vec<String> = pengguna
        .peran
        .iter()
        .filter(|p| p.peran == Peran::Dekan)
        .filter_map(|p| match &p.cakupan {
            Cakupan::Fakultas(f) => Some(f.clone()),
            _ => None,
        })
        .collect();
    if !semua && prodi.is_empty() && fakultas.is_empty() {
        return Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki izin melihat indikator periode. Hubungi Biro IT bila seharusnya Anda memilikinya."
                .into(),
        ));
    }
    Ok(CakupanBaca {
        semua,
        prodi,
        fakultas,
    })
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterIndikator {
    /// Periode yang dilaporkan.
    pub periode_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Rasio {
    pub pembilang: i64,
    pub penyebut: i64,
    /// Kosong bila penyebut 0 (belum ada data), bukan 0%.
    pub persen: Option<f64>,
}

impl Rasio {
    fn dari(pembilang: i64, penyebut: i64) -> Self {
        Self {
            pembilang,
            penyebut,
            persen: (penyebut > 0).then(|| bulat(pembilang as f64 * 100.0 / penyebut as f64, 10.0)),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PesertaSkema {
    pub skema: String,
    pub fakultas: String,
    pub jumlah: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IndikatorGate {
    /// `eligibility` atau `placement`.
    pub jenis: String,
    /// Paket yang sudah ditetapkan pada periode ini.
    pub paket: i64,
    /// Berkas lolos = masuk paket yang ditetapkan dan tidak dicoret.
    pub lolos: Rasio,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MedianHari {
    /// Median hari dari pengajuan berkas sampai LA ditandatangani; kosong bila belum ada berkas yang mencapainya.
    pub hari: Option<f64>,
    /// Jumlah berkas yang menjadi dasar median.
    pub berkas: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IndikatorKasus {
    pub dibuka: i64,
    pub selesai: i64,
    /// Rata-rata hari dari kasus dibuka sampai selesai; kosong bila belum ada yang selesai.
    pub rata_hari_selesai: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Kepuasan {
    pub responden: i64,
    pub minimal: i64,
    /// Angka disembunyikan bila responden kurang dari minimal (pagar anonimitas).
    pub cukup: bool,
    /// Rata-rata skala 1 sampai 5.
    pub rata: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IndikatorTracer {
    pub responden: i64,
    pub minimal: i64,
    pub cukup: bool,
    /// Persen yang bekerja atau melanjutkan studi.
    pub persen: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RingkasTindakan {
    pub terbuka: i64,
    pub dikerjakan: i64,
    pub selesai: i64,
    pub ditolak: i64,
    pub lewat_tenggat: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IndikatorPeriode {
    pub periode_id: Uuid,
    pub periode: String,
    /// `semua` atau `terbatas` (Kaprodi, Dekan): angka hanya untuk prodi atau fakultas Anda.
    pub cakupan: String,
    pub total_peserta: i64,
    pub peserta: Vec<PesertaSkema>,
    /// Pelaksanaan selesai dibanding peserta.
    pub penyelesaian: Rasio,
    pub gate: Vec<IndikatorGate>,
    pub median_hari_ke_la: MedianHari,
    pub logbook_tepat_waktu: Rasio,
    pub kasus: IndikatorKasus,
    /// Peserta yang rekognisinya penuh {TOTAL_SKS} SKS dibanding peserta yang pelaksanaannya selesai.
    pub rekognisi_penuh: Rasio,
    pub kepuasan_mahasiswa: Kepuasan,
    pub kepuasan_mitra: Kepuasan,
    pub tracer: IndikatorTracer,
    /// Hanya untuk peran yang membaca seluruh prodi.
    pub tindakan: Option<RingkasTindakan>,
}

/// Menghitung semua indikator satu periode. Dipakai bersama oleh dashboard dan ekspor.
pub(crate) async fn hitung(
    db: &sqlx::PgPool,
    c: &CakupanBaca,
    periode_id: Uuid,
) -> Result<IndikatorPeriode, GalatApi> {
    let periode = sqlx::query_scalar!("SELECT nama FROM periode WHERE id = $1", periode_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| {
            GalatApi::TidakDitemukan("Periode tidak ditemukan. Pilih periode dari daftar.".into())
        })?;
    let (sem, prodi, fak) = (c.semua, &c.prodi, &c.fakultas);
    let peserta_status = teks(STATUS_PESERTA);
    let selesai_status = teks(STATUS_SELESAI);

    let peserta: Vec<PesertaSkema> = sqlx::query!(
        r#"SELECT s.nama AS skema, pr.fakultas, count(*) AS "jumlah!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           JOIN program p ON p.id = b.program_id
           JOIN skema s ON s.id = p.skema_id
           WHERE b.periode_id = $1 AND b.status::text = ANY($2::text[])
             AND ($3::boolean OR m.prodi_id = ANY($4::uuid[]) OR pr.fakultas = ANY($5::text[]))
           GROUP BY s.nama, pr.fakultas ORDER BY s.nama, pr.fakultas"#,
        periode_id,
        &peserta_status,
        sem,
        prodi,
        fak
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| PesertaSkema {
        skema: r.skema,
        fakultas: r.fakultas,
        jumlah: r.jumlah,
    })
    .collect();
    let total_peserta: i64 = peserta.iter().map(|p| p.jumlah).sum();

    let selesai = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.periode_id = $1 AND b.status::text = ANY($2::text[])
             AND ($3::boolean OR m.prodi_id = ANY($4::uuid[]) OR pr.fakultas = ANY($5::text[]))"#,
        periode_id,
        &selesai_status,
        sem,
        prodi,
        fak
    )
    .fetch_one(db)
    .await?;

    let baris_gate = sqlx::query!(
        r#"SELECT g.jenis::text AS "jenis!", count(DISTINCT g.id) AS "paket!", count(*) AS "total!",
                  count(*) FILTER (WHERE NOT gb.dicoret) AS "lolos!"
           FROM paket_gate g
           JOIN paket_gate_berkas gb ON gb.paket_id = g.id
           JOIN berkas_immersion b ON b.id = gb.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE g.periode_id = $1 AND g.status = 'ditetapkan'
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))
           GROUP BY g.jenis"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_all(db)
    .await?;
    let gate = ["eligibility", "placement"]
        .into_iter()
        .map(|jenis| {
            let b = baris_gate.iter().find(|b| b.jenis == jenis);
            IndikatorGate {
                jenis: jenis.to_string(),
                paket: b.map_or(0, |b| b.paket),
                lolos: Rasio::dari(b.map_or(0, |b| b.lolos), b.map_or(0, |b| b.total)),
            }
        })
        .collect();

    let la = sqlx::query!(
        r#"WITH aj AS (
               SELECT entitas_id, min(waktu) AS w FROM riwayat_status
               WHERE entitas = 'berkas_immersion' AND ke_status = 'diajukan' GROUP BY entitas_id),
           la AS (
               SELECT entitas_id, min(waktu) AS w FROM riwayat_status
               WHERE entitas = 'berkas_immersion' AND ke_status = 'la_lengkap' GROUP BY entitas_id)
           SELECT count(*) AS "n!",
                  (percentile_cont(0.5) WITHIN GROUP (ORDER BY EXTRACT(EPOCH FROM (la.w - aj.w)) / 86400))::float8 AS "median"
           FROM berkas_immersion b
           JOIN aj ON aj.entitas_id = b.id
           JOIN la ON la.entitas_id = b.id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.periode_id = $1
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_one(db)
    .await?;

    let lb = sqlx::query!(
        r#"SELECT count(*) AS "total!",
                  count(*) FILTER (WHERE l.pertama_diajukan_pada
                      <= ((l.minggu_mulai + 8)::timestamp AT TIME ZONE 'Asia/Jakarta' - interval '1 second')) AS "tepat!"
           FROM logbook l
           JOIN berkas_immersion b ON b.id = l.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.periode_id = $1 AND l.pertama_diajukan_pada IS NOT NULL
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_one(db)
    .await?;

    let ks = sqlx::query!(
        r#"SELECT count(*) AS "dibuka!", count(sel.w) AS "selesai!",
                  (avg(EXTRACT(EPOCH FROM (sel.w - k.dibuka_pada)) / 86400))::float8 AS "rata"
           FROM kasus k
           JOIN berkas_immersion b ON b.id = k.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN LATERAL (
               SELECT min(r.waktu) AS w FROM riwayat_status r
               WHERE r.entitas = 'kasus' AND r.entitas_id = k.id AND r.ke_status IN ('selesai', 'ditutup')) sel ON true
           WHERE b.periode_id = $1
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_one(db)
    .await?;

    let rk = sqlx::query!(
        r#"SELECT count(*) AS "dasar!",
                  count(*) FILTER (WHERE COALESCE((
                      SELECT sum(x.sks) FROM (
                          SELECT DISTINCT ON (r.kode_mk) r.sks FROM rekognisi r
                          WHERE r.berkas_id = b.id ORDER BY r.kode_mk, r.versi DESC) x), 0) = $6) AS "penuh!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.periode_id = $1 AND b.status::text = ANY($2::text[])
             AND ($3::boolean OR m.prodi_id = ANY($4::uuid[]) OR pr.fakultas = ANY($5::text[]))"#,
        periode_id,
        &selesai_status,
        sem,
        prodi,
        fak,
        TOTAL_SKS
    )
    .fetch_one(db)
    .await?;

    let sv = sqlx::query!(
        r#"SELECT i.jenis::text AS "jenis!", count(DISTINCT j.id) AS "responden!",
                  (avg(bt.skala))::float8 AS "rata"
           FROM instrumen_survei i
           JOIN jawaban_survei j ON j.instrumen_id = i.id
           JOIN berkas_immersion b ON b.id = j.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN jawaban_butir bt ON bt.jawaban_id = j.id AND bt.skala IS NOT NULL
           WHERE i.periode_id = $1 AND i.jenis IN ('mahasiswa', 'mitra')
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))
           GROUP BY i.jenis"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_all(db)
    .await?;
    let kepuasan = |jenis: &str| {
        let b = sv.iter().find(|b| b.jenis == jenis);
        let responden = b.map_or(0, |b| b.responden);
        let cukup = responden >= MINIMAL_RESPONDEN;
        Kepuasan {
            responden,
            minimal: MINIMAL_RESPONDEN,
            cukup,
            rata: if cukup {
                b.and_then(|b| b.rata).map(|r| bulat(r, 100.0))
            } else {
                None
            },
        }
    };

    let tr = sqlx::query!(
        r#"SELECT count(DISTINCT j.id) AS "responden!", count(*) AS "n!",
                  count(*) FILTER (WHERE bt.pilihan = ANY(q.opsi_positif)) AS "positif!"
           FROM instrumen_survei i
           JOIN pertanyaan_survei q ON q.instrumen_id = i.id AND q.opsi_positif IS NOT NULL
           JOIN jawaban_butir bt ON bt.pertanyaan_id = q.id
           JOIN jawaban_survei j ON j.id = bt.jawaban_id
           JOIN berkas_immersion b ON b.id = j.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE i.periode_id = $1 AND i.jenis = 'tracer'
             AND ($2::boolean OR m.prodi_id = ANY($3::uuid[]) OR pr.fakultas = ANY($4::text[]))"#,
        periode_id,
        sem,
        prodi,
        fak
    )
    .fetch_one(db)
    .await?;
    let tracer_cukup = tr.responden >= MINIMAL_RESPONDEN;

    let tindakan = if c.semua {
        let t = sqlx::query!(
            r#"SELECT count(*) FILTER (WHERE status = 'terbuka') AS "terbuka!",
                      count(*) FILTER (WHERE status = 'dikerjakan') AS "dikerjakan!",
                      count(*) FILTER (WHERE status = 'selesai') AS "selesai!",
                      count(*) FILTER (WHERE status = 'ditolak') AS "ditolak!",
                      count(*) FILTER (WHERE tenggat < current_date AND status IN ('terbuka', 'dikerjakan')) AS "lewat!"
               FROM tindakan_perbaikan WHERE periode_id = $1"#,
            periode_id
        )
        .fetch_one(db)
        .await?;
        Some(RingkasTindakan {
            terbuka: t.terbuka,
            dikerjakan: t.dikerjakan,
            selesai: t.selesai,
            ditolak: t.ditolak,
            lewat_tenggat: t.lewat,
        })
    } else {
        None
    };

    Ok(IndikatorPeriode {
        periode_id,
        periode,
        cakupan: if c.semua { "semua" } else { "terbatas" }.to_string(),
        total_peserta,
        peserta,
        penyelesaian: Rasio::dari(selesai, total_peserta),
        gate,
        median_hari_ke_la: MedianHari {
            hari: la.median.map(|m| bulat(m, 10.0)),
            berkas: la.n,
        },
        logbook_tepat_waktu: Rasio::dari(lb.tepat, lb.total),
        kasus: IndikatorKasus {
            dibuka: ks.dibuka,
            selesai: ks.selesai,
            rata_hari_selesai: ks.rata.map(|r| bulat(r, 10.0)),
        },
        rekognisi_penuh: Rasio::dari(rk.penuh, rk.dasar),
        kepuasan_mahasiswa: kepuasan("mahasiswa"),
        kepuasan_mitra: kepuasan("mitra"),
        tracer: IndikatorTracer {
            responden: tr.responden,
            minimal: MINIMAL_RESPONDEN,
            cukup: tracer_cukup,
            persen: (tracer_cukup && tr.n > 0)
                .then(|| bulat(tr.positif as f64 * 100.0 / tr.n as f64, 10.0)),
        },
        tindakan,
    })
}

/// Indikator utama satu periode, disaring cakupan Anda: kepuasan, tracer, rekognisi 40 SKS, logbook tepat waktu, kasus, gate, dan peserta per skema.
#[utoipa::path(get, path = "/api/laporan/indikator", operation_id = "laporan_indikator", params(ParameterIndikator), responses(
    (status = 200, body = IndikatorPeriode),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = BodyGalat, description = "Periode tidak ada"),
))]
pub async fn indikator(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterIndikator>,
) -> Result<Json<IndikatorPeriode>, GalatApi> {
    let c = cakupan_baca(&pengguna)?;
    Ok(Json(hitung(&status.db, &c, q.periode_id).await?))
}
