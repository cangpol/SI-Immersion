//! Penilaian per semester (M8). Status: Dibuka -> Komponen Terisi (otomatis saat semua komponen rubrik punya skor) ->
//! Ditetapkan (Kaprodi, dengan nilai berbobot yang dihitung server) -> Terposting (BAA, irisan berikutnya). Skor bersifat
//! append-only: koreksi = versi baru, dan hanya sebelum ditetapkan. Mahasiswa tidak melihat rincian komponen.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{types::Uuid, PgConnection};
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{
        cakupan::peran_boleh_lihat_berkas, muat_objek_berkas, peran::Cakupan, wajib_dalam_cakupan,
        wajib_peran, ObjekBerkas, Pengguna, Peran,
    },
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::{
        monitoring::kasus::{
            catat_riwayat, notifikasi_orang, notifikasi_peran, teks_wajib, CatatRiwayat,
        },
        program::aturan::{KomponenRubrik, PenilaiKomponen},
    },
};

/// Pengisian skor baru dimulai saat berkas sudah dalam pelaksanaan.
const STATUS_BERKAS_NILAI: &[&str] = &["berjalan", "intervensi", "selesai", "dinilai"];
const MAKS_CATATAN: usize = 2000;
const PERAN_PENUH: &[Peran] = &[
    Peran::DosenPembimbing,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Baa,
];
const TAUTAN: &str = "/modul/asesmen";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPenilaian {
    /// Kaprodi menetapkan nilai semester dari skor komponen yang sudah lengkap.
    Tetapkan,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KomponenNilai {
    pub nama: String,
    /// Persen; seluruh komponen berjumlah 100.
    pub bobot: f64,
    pub penilai: PenilaiKomponen,
    pub skor: Option<f64>,
    pub versi: Option<i32>,
    pub catatan: Option<String>,
    pub diisi_oleh: Option<String>,
    pub diisi_pada: Option<String>,
    /// Anda penilai komponen ini dan penilaiannya belum ditetapkan.
    pub boleh_diisi: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SemesterPenilaian {
    pub semester: i16,
    /// Kosong sampai skor pertama diisi.
    pub id: Option<Uuid>,
    /// `dibuka`, `komponen_terisi`, `ditetapkan`, atau `terposting`.
    pub status: String,
    /// Rincian komponen; kosong bagi mahasiswa, dan bagi Mentor hanya komponen bagiannya.
    pub komponen: Vec<KomponenNilai>,
    /// Nilai berbobot. Sebelum ditetapkan hanya pratinjau (pembaca penuh); mahasiswa hanya melihatnya setelah ditetapkan.
    pub nilai_semester: Option<f64>,
    pub nilai_huruf: Option<String>,
    /// Semua komponen rubrik sudah punya skor.
    pub lengkap: bool,
    pub ditetapkan_pada: Option<String>,
    pub aksi_tersedia: Vec<AksiPenilaian>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DetailPenilaian {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    /// Rubrik Aturan Skema program berkas sudah disusun; tanpa rubrik penilaian tidak dapat dimulai.
    pub rubrik_tersusun: bool,
    pub semester: Vec<SemesterPenilaian>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pandangan {
    Penuh,
    Mentor,
    Mahasiswa,
}

fn pandangan(pengguna: &Pengguna, objek: &ObjekBerkas) -> Pandangan {
    let boleh = |peran: &[Peran]| {
        pengguna
            .peran
            .iter()
            .any(|p| peran.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, objek))
    };
    if boleh(PERAN_PENUH) {
        Pandangan::Penuh
    } else if boleh(&[Peran::MentorMitra]) {
        Pandangan::Mentor
    } else {
        Pandangan::Mahasiswa
    }
}

pub(crate) fn bulatkan(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Nilai berbobot, atau `None` bila ada komponen yang belum punya skor.
pub(crate) fn hitung(rubrik: &[KomponenRubrik], skor: &HashMap<String, f64>) -> Option<f64> {
    if rubrik.is_empty() {
        return None;
    }
    let mut jumlah = 0.0;
    for k in rubrik {
        jumlah += skor.get(&k.nama)? * k.bobot / 100.0;
    }
    Some(bulatkan(jumlah))
}

pub(crate) async fn muat_rubrik(
    c: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<Vec<KomponenRubrik>, GalatApi> {
    let rubrik: Option<Value> = sqlx::query_scalar!(
        r#"SELECT a.rubrik AS "rubrik?" FROM berkas_immersion b
           JOIN program p ON p.id = b.program_id
           JOIN aturan_skema a ON a.id = p.aturan_skema_id
           WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_optional(&mut *c)
    .await?
    .flatten();
    Ok(rubrik
        .and_then(|r| r.get("komponen").cloned())
        .and_then(|k| serde_json::from_value(k).ok())
        .unwrap_or_default())
}

async fn muat_detail(
    c: &mut PgConnection,
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
) -> Result<DetailPenilaian, GalatApi> {
    let berkas_id = objek.berkas_id;
    let b = sqlx::query!(
        r#"SELECT m.nim, m.nama, b.status::text AS "status!" FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_one(&mut *c)
    .await?;
    let rubrik = muat_rubrik(c, berkas_id).await?;
    let baris = sqlx::query!(
        r#"SELECT id, semester, status::text AS "status!", nilai_semester::float8 AS "nilai_semester?", nilai_huruf,
                  to_char(ditetapkan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "ditetapkan_pada?"
           FROM penilaian WHERE berkas_id = $1"#,
        berkas_id
    )
    .fetch_all(&mut *c)
    .await?;
    let skor = sqlx::query!(
        r#"SELECT DISTINCT ON (n.penilaian_id, n.komponen) n.penilaian_id, n.komponen, n.skor::float8 AS "skor!",
                  n.versi, n.catatan, p.nama AS diisi_oleh,
                  to_char(n.diisi_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diisi_pada!"
           FROM nilai_komponen n
           JOIN penilaian pl ON pl.id = n.penilaian_id
           JOIN pengguna p ON p.id = n.penilai_id
           WHERE pl.berkas_id = $1
           ORDER BY n.penilaian_id, n.komponen, n.versi DESC"#,
        berkas_id
    )
    .fetch_all(&mut *c)
    .await?;

    let pandang = pandangan(pengguna, objek);
    let bisa_tetapkan = pengguna
        .peran
        .iter()
        .any(|p| p.peran == Peran::Kaprodi && peran_boleh_lihat_berkas(pengguna.id, p, objek));
    let berkas_boleh_dinilai = STATUS_BERKAS_NILAI.contains(&b.status.as_str());

    let mut semester = Vec::new();
    for no in [1_i16, 2] {
        let row = baris.iter().find(|r| r.semester == no);
        let id = row.map(|r| r.id);
        let status = row.map_or("dibuka".to_string(), |r| r.status.clone());
        let terkunci = matches!(status.as_str(), "ditetapkan" | "terposting");
        let skor_peng: Vec<_> = skor.iter().filter(|s| Some(s.penilaian_id) == id).collect();
        let peta: HashMap<String, f64> = skor_peng
            .iter()
            .map(|s| (s.komponen.clone(), s.skor))
            .collect();
        let lengkap = hitung(&rubrik, &peta).is_some();
        let komponen = rubrik
            .iter()
            .filter(|k| match pandang {
                Pandangan::Penuh => true,
                Pandangan::Mentor => k.penilai == PenilaiKomponen::Mentor,
                Pandangan::Mahasiswa => false,
            })
            .map(|k| {
                let s = skor_peng.iter().find(|s| s.komponen == k.nama);
                KomponenNilai {
                    nama: k.nama.clone(),
                    bobot: k.bobot,
                    penilai: k.penilai,
                    skor: s.map(|s| s.skor),
                    versi: s.map(|s| s.versi),
                    catatan: s.and_then(|s| s.catatan.clone()),
                    diisi_oleh: s.map(|s| s.diisi_oleh.clone()),
                    diisi_pada: s.map(|s| s.diisi_pada.clone()),
                    boleh_diisi: !terkunci
                        && berkas_boleh_dinilai
                        && boleh_isi(pengguna, objek, k.penilai),
                }
            })
            .collect();
        let (nilai, huruf) = match (pandang, row) {
            (Pandangan::Penuh, Some(r)) if r.nilai_semester.is_some() => {
                (r.nilai_semester, r.nilai_huruf.clone())
            }
            (Pandangan::Penuh, _) => (hitung(&rubrik, &peta), None),
            (Pandangan::Mahasiswa, Some(r)) if terkunci => {
                (r.nilai_semester, r.nilai_huruf.clone())
            }
            _ => (None, None),
        };
        semester.push(SemesterPenilaian {
            semester: no,
            id,
            status: status.clone(),
            komponen,
            nilai_semester: nilai,
            nilai_huruf: huruf,
            lengkap,
            ditetapkan_pada: row.and_then(|r| r.ditetapkan_pada.clone()),
            aksi_tersedia: if bisa_tetapkan && status == "komponen_terisi" {
                vec![AksiPenilaian::Tetapkan]
            } else {
                vec![]
            },
        });
    }
    Ok(DetailPenilaian {
        berkas_id,
        nim: b.nim,
        mahasiswa: b.nama,
        rubrik_tersusun: !rubrik.is_empty(),
        semester,
    })
}

/// Penilai sebuah komponen tidak bisa digantikan: Dosen Pembimbing berkas itu, atau Mentor penempatan aktifnya.
fn boleh_isi(pengguna: &Pengguna, objek: &ObjekBerkas, penilai: PenilaiKomponen) -> bool {
    match penilai {
        PenilaiKomponen::Dosen => {
            pengguna.punya_peran(Peran::DosenPembimbing)
                && objek.dosen_pembimbing_pengguna_id == Some(pengguna.id)
        }
        PenilaiKomponen::Mentor => {
            pengguna.punya_peran(Peran::MentorMitra)
                && objek.mentor_pengguna_id == Some(pengguna.id)
        }
    }
}

const PERAN_BACA: &[Peran] = &[
    Peran::Mahasiswa,
    Peran::DosenPembimbing,
    Peran::MentorMitra,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Baa,
];

/// Penilaian dua semester sebuah berkas. Mahasiswa hanya melihat nilai setelah ditetapkan; Mentor hanya komponennya.
#[utoipa::path(get, path = "/api/asesmen/berkas/{id}/penilaian", operation_id = "asesmen_lihat_penilaian",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DetailPenilaian),
    (status = 403, body = BodyGalat, description = "Di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DetailPenilaian>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    let mut c = status.db.acquire().await?;
    Ok(Json(muat_detail(&mut c, &pengguna, &objek).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyNilai {
    /// Nama komponen persis seperti di rubrik.
    pub komponen: String,
    /// 0 sampai 100, paling banyak dua desimal.
    pub skor: f64,
    pub catatan: Option<String>,
}

/// Mengisi atau mengoreksi skor satu komponen (versi baru; versi lama tetap tersimpan). Hanya penilai komponen itu.
#[utoipa::path(post, path = "/api/asesmen/berkas/{id}/penilaian/{semester}/nilai", operation_id = "asesmen_isi_nilai",
    params(("id" = Uuid, Path, description = "ID berkas"), ("semester" = i16, Path, description = "1 atau 2")),
    request_body = BodyNilai, responses(
    (status = 200, body = DetailPenilaian),
    (status = 403, body = BodyGalat, description = "Bukan penilai komponen ini, atau di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Rubrik belum disusun, berkas belum berjalan, atau nilai sudah ditetapkan"),
    (status = 422, body = BodyGalat, description = "Semester, komponen, atau skor tidak sah"),
))]
pub async fn isi_nilai(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path((berkas_id, semester)): Path<(Uuid, i16)>,
    JsonAman(b): JsonAman<BodyNilai>,
) -> Result<Json<DetailPenilaian>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::DosenPembimbing, Peran::MentorMitra])?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    let mut tx = status.db.begin().await?;
    let rubrik = muat_rubrik(&mut tx, berkas_id).await?;
    if rubrik.is_empty() {
        return Err(GalatApi::UrutanTidakSah(
            "Rubrik penilaian program ini belum disusun. Minta Biro Immersion melengkapi rubrik di Aturan Skema.".into(),
        ));
    }
    let komp = rubrik
        .iter()
        .find(|k| k.nama == b.komponen.trim())
        .ok_or_else(|| {
            GalatApi::DataTidakValid(format!(
                "Komponen \"{}\" tidak ada di rubrik. Pilih salah satu: {}.",
                b.komponen.trim(),
                rubrik
                    .iter()
                    .map(|k| k.nama.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
    if !boleh_isi(&pengguna, &objek, komp.penilai) {
        return Err(GalatApi::Dilarang(format!(
            "Komponen \"{}\" diisi oleh {}. Anda tidak dapat mengisinya atas nama pihak lain.",
            komp.nama,
            match komp.penilai {
                PenilaiKomponen::Dosen => "Dosen Pembimbing berkas ini",
                PenilaiKomponen::Mentor => "Mentor Mitra berkas ini",
            }
        )));
    }
    if semester != 1 && semester != 2 {
        return Err(GalatApi::DataTidakValid("Semester harus 1 atau 2.".into()));
    }
    if !b.skor.is_finite() || !(0.0..=100.0).contains(&b.skor) {
        return Err(GalatApi::DataTidakValid(
            "Skor harus berupa angka 0 sampai 100. Perbaiki angkanya lalu simpan lagi.".into(),
        ));
    }
    let skor = bulatkan(b.skor);
    let catatan = match b
        .catatan
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) => Some(teks_wajib(c, "Catatan", MAKS_CATATAN)?),
        None => None,
    };
    let status_berkas: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "s!" FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !STATUS_BERKAS_NILAI.contains(&status_berkas.as_str()) {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Berkas berstatus \"{status_berkas}\", jadi penilaian belum dapat diisi. Penilaian dimulai saat berkas sudah berjalan."
        )));
    }

    let baru: Option<Uuid> = sqlx::query_scalar!(
        "INSERT INTO penilaian (berkas_id, semester) VALUES ($1, $2) ON CONFLICT (berkas_id, semester) DO NOTHING RETURNING id",
        berkas_id,
        semester
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = baru {
        catat_riwayat(
            &mut tx,
            CatatRiwayat {
                entitas: "penilaian",
                id,
                dari: None,
                ke: "dibuka",
                aksi: "buka",
                pelaku: None,
                peran: None,
                alasan: None,
            },
        )
        .await?;
    }
    let baris = sqlx::query!(
        r#"SELECT id, status::text AS "status!" FROM penilaian WHERE berkas_id = $1 AND semester = $2 FOR UPDATE"#,
        berkas_id,
        semester
    )
    .fetch_one(&mut *tx)
    .await?;
    if !matches!(baris.status.as_str(), "dibuka" | "komponen_terisi") {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Nilai semester {semester} sudah {} dan tidak dapat diubah. Perubahan hanya lewat Koreksi Nilai yang diajukan Kaprodi.",
            baris.status
        )));
    }
    let versi: i32 = sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(versi), 0)::int + 1 AS "v!" FROM nilai_komponen WHERE penilaian_id = $1 AND komponen = $2"#,
        baris.id,
        komp.nama
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id, catatan)
         VALUES ($1, $2, $3::float8::numeric, $4, $5, $6)",
        baris.id,
        komp.nama,
        skor,
        versi,
        pengguna.id,
        catatan
    )
    .execute(&mut *tx)
    .await?;
    let peran_pakai = if komp.penilai == PenilaiKomponen::Dosen {
        Peran::DosenPembimbing
    } else {
        Peran::MentorMitra
    };
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "isi_nilai_komponen",
            entitas: "penilaian",
            entitas_id: Some(baris.id),
            peran: Some(peran_pakai),
            nilai_lama: None,
            nilai_baru: Some(json!({ "semester": semester, "komponen": komp.nama, "skor": skor, "versi": versi })),
            alasan: None,
        },
    )
    .await?;

    let nama_komp: Vec<String> = rubrik.iter().map(|k| k.nama.clone()).collect();
    let terisi: i64 = sqlx::query_scalar!(
        r#"SELECT count(DISTINCT komponen) AS "n!" FROM nilai_komponen WHERE penilaian_id = $1 AND komponen = ANY($2)"#,
        baris.id,
        &nama_komp
    )
    .fetch_one(&mut *tx)
    .await?;
    if baris.status == "dibuka" && terisi as usize == rubrik.len() {
        sqlx::query!(
            "UPDATE penilaian SET status = 'komponen_terisi', status_sejak = now() WHERE id = $1",
            baris.id
        )
        .execute(&mut *tx)
        .await?;
        catat_riwayat(
            &mut tx,
            CatatRiwayat {
                entitas: "penilaian",
                id: baris.id,
                dari: Some("dibuka"),
                ke: "komponen_terisi",
                aksi: "lengkapi",
                pelaku: None,
                peran: None,
                alasan: None,
            },
        )
        .await?;
        let nama = objek_nama(&mut tx, berkas_id).await?;
        notifikasi_peran(
            &mut tx,
            berkas_id,
            "penilaian_lengkap",
            Peran::Kaprodi,
            &format!("Semua komponen penilaian semester {semester} mahasiswa {nama} sudah terisi. Tinjau dan tetapkan nilainya."),
            TAUTAN,
        )
        .await?;
    }
    let detail = muat_detail(&mut tx, &pengguna, &objek).await?;
    tx.commit().await?;
    Ok(Json(detail))
}

async fn objek_nama(c: &mut PgConnection, berkas_id: Uuid) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT m.nama FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id WHERE b.id = $1",
        berkas_id
    )
    .fetch_one(c)
    .await
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiPenilaian {
    pub aksi: AksiPenilaian,
}

/// Kaprodi menetapkan nilai semester. Nilai berbobot dihitung server dari skor terbaru, huruf dari skala nilai.
#[utoipa::path(post, path = "/api/asesmen/penilaian/{id}/aksi", operation_id = "asesmen_aksi_penilaian",
    params(("id" = Uuid, Path, description = "ID penilaian")), request_body = BodyAksiPenilaian, responses(
    (status = 200, body = DetailPenilaian),
    (status = 403, body = BodyGalat, description = "Bukan Kaprodi prodi mahasiswa"),
    (status = 404, body = BodyGalat, description = "Penilaian tidak ada"),
    (status = 409, body = BodyGalat, description = "Komponen belum lengkap atau nilai sudah ditetapkan"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiPenilaian>,
) -> Result<Json<DetailPenilaian>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Kaprodi])?;
    let AksiPenilaian::Tetapkan = b.aksi;
    let mut tx = status.db.begin().await?;
    let p = sqlx::query!(
        r#"SELECT berkas_id, semester, status::text AS "status!" FROM penilaian WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Penilaian tidak ditemukan. Muat ulang daftar penilaian.".into()))?;
    let objek = muat_objek_berkas(&mut *tx, p.berkas_id).await?;
    let berwenang = pengguna.peran.iter().any(|r| {
        r.peran == Peran::Kaprodi && matches!(&r.cakupan, Cakupan::Prodi(x) if *x == objek.prodi_id)
    });
    if !berwenang {
        return Err(GalatApi::Dilarang(
            "Hanya Kaprodi prodi mahasiswa ini yang dapat menetapkan nilainya. Peran lain tidak dapat memutuskan atas namanya.".into(),
        ));
    }
    if p.status != "komponen_terisi" {
        return Err(GalatApi::UrutanTidakSah(match p.status.as_str() {
            "dibuka" => "Komponen penilaian belum lengkap, jadi nilai belum dapat ditetapkan. Tunggu Dosen Pembimbing dan Mentor melengkapi skornya.".to_string(),
            s => format!("Nilai ini sudah {s}. Perubahan hanya lewat Koreksi Nilai. Muat ulang untuk melihat keadaan terbaru."),
        }));
    }
    let rubrik = muat_rubrik(&mut tx, p.berkas_id).await?;
    let skor: HashMap<String, f64> = sqlx::query!(
        r#"SELECT DISTINCT ON (komponen) komponen, skor::float8 AS "skor!" FROM nilai_komponen
           WHERE penilaian_id = $1 ORDER BY komponen, versi DESC"#,
        id
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|r| (r.komponen, r.skor))
    .collect();
    let nilai = hitung(&rubrik, &skor).ok_or_else(|| {
        GalatApi::UrutanTidakSah(
            "Komponen penilaian belum lengkap menurut rubrik. Muat ulang penilaian.".into(),
        )
    })?;
    let huruf: String = sqlx::query_scalar!(
        r#"SELECT huruf AS "huruf!" FROM skala_nilai WHERE batas_min <= $1::float8::numeric ORDER BY batas_min DESC LIMIT 1"#,
        nilai
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE penilaian SET status = 'ditetapkan', nilai_semester = $2::float8::numeric, nilai_huruf = $3,
                ditetapkan_oleh = $4, ditetapkan_pada = now(), status_sejak = now()
         WHERE id = $1",
        id,
        nilai,
        huruf,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "penilaian",
            id,
            dari: Some("komponen_terisi"),
            ke: "ditetapkan",
            aksi: "tetapkan",
            pelaku: Some(pengguna.id),
            peran: Some(Peran::Kaprodi),
            alasan: None,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "tetapkan_nilai_semester",
            entitas: "penilaian",
            entitas_id: Some(id),
            peran: Some(Peran::Kaprodi),
            nilai_lama: None,
            nilai_baru: Some(json!({ "semester": p.semester, "nilai": nilai, "huruf": huruf })),
            alasan: None,
        },
    )
    .await?;
    let pesan = format!("Nilai semester {} ditetapkan Kaprodi.", p.semester);
    if let Some(mhs) = objek.mahasiswa_pengguna_id {
        notifikasi_orang(
            &mut tx,
            p.berkas_id,
            "nilai_ditetapkan",
            mhs,
            &pesan,
            TAUTAN,
        )
        .await?;
    }
    notifikasi_peran(
        &mut tx,
        p.berkas_id,
        "nilai_ditetapkan",
        Peran::Baa,
        &pesan,
        TAUTAN,
    )
    .await?;
    let detail = muat_detail(&mut tx, &pengguna, &objek).await?;
    tx.commit().await?;
    Ok(Json(detail))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RingkasanPenilaian {
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub semester: i16,
    pub status: String,
    pub nilai_semester: Option<f64>,
    pub nilai_huruf: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPenilaian {
    /// `dibuka`, `komponen_terisi`, `ditetapkan`, atau `terposting`.
    pub status: Option<String>,
}

/// Daftar kerja penilaian: Kaprodi melihat prodinya; Staf, Kepala Biro, dan BAA melihat semuanya (paling banyak 500).
#[utoipa::path(get, path = "/api/asesmen/penilaian", operation_id = "asesmen_daftar_penilaian",
    params(ParameterPenilaian), responses(
    (status = 200, body = Vec<RingkasanPenilaian>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 422, body = BodyGalat, description = "Status tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPenilaian>,
) -> Result<Json<Vec<RingkasanPenilaian>>, GalatApi> {
    wajib_peran(
        &pengguna,
        &[
            Peran::Kaprodi,
            Peran::StafBiroImmersion,
            Peran::KepalaBiroImmersion,
            Peran::Baa,
        ],
    )?;
    if let Some(s) = &q.status {
        if !["dibuka", "komponen_terisi", "ditetapkan", "terposting"].contains(&s.as_str()) {
            return Err(GalatApi::DataTidakValid(
                "Status tidak dikenal. Pilih dibuka, komponen_terisi, ditetapkan, atau terposting."
                    .into(),
            ));
        }
    }
    let semua = pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion)
        || pengguna.punya_peran(Peran::Baa);
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::Kaprodi, Cakupan::Prodi(id)) => Some(*id),
            _ => None,
        })
        .collect();
    let baris = sqlx::query!(
        r#"SELECT pl.id, pl.berkas_id, m.nim, m.nama AS mahasiswa, pl.semester, pl.status::text AS "status!",
                  pl.nilai_semester::float8 AS "nilai_semester?", pl.nilai_huruf
           FROM penilaian pl
           JOIN berkas_immersion b ON b.id = pl.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE ($1::text IS NULL OR pl.status::text = $1)
             AND ($2::bool OR m.prodi_id = ANY($3))
           ORDER BY pl.status_sejak, m.nim, pl.semester
           LIMIT 500"#,
        q.status,
        semua,
        &prodi
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| RingkasanPenilaian {
                id: r.id,
                berkas_id: r.berkas_id,
                nim: r.nim,
                mahasiswa: r.mahasiswa,
                semester: r.semester,
                status: r.status,
                nilai_semester: r.nilai_semester,
                nilai_huruf: r.nilai_huruf,
            })
            .collect(),
    ))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BerkasAsesmen {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub status_berkas: String,
    /// Status penilaian semester 1 dan 2; `belum_dimulai` bila belum ada skor.
    pub semester_1: String,
    pub semester_2: String,
}

/// Status berkas yang punya urusan asesmen (sudah berjalan sampai ditutup).
const STATUS_DAFTAR: &[&str] = &[
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
    "direkognisi",
    "ditutup",
];

/// Berkas yang terkait dengan Anda untuk asesmen: Dosen (bimbingannya), Mentor (penempatan aktifnya), Kaprodi
/// (prodinya), mahasiswa (berkasnya sendiri); Staf, Kepala Biro, dan BAA melihat semuanya. Paling banyak 200.
#[utoipa::path(get, path = "/api/asesmen/berkas", operation_id = "asesmen_daftar_berkas",
    responses(
    (status = 200, body = Vec<BerkasAsesmen>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
))]
pub async fn daftar_berkas(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<Vec<BerkasAsesmen>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    let semua = pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion)
        || pengguna.punya_peran(Peran::Baa);
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::Kaprodi, Cakupan::Prodi(id)) => Some(*id),
            _ => None,
        })
        .collect();
    let status_ok: Vec<String> = STATUS_DAFTAR.iter().map(|s| (*s).to_string()).collect();
    let baris = sqlx::query!(
        r#"SELECT b.id, m.nim, m.nama, b.status::text AS "status!",
                  COALESCE((SELECT p.status::text FROM penilaian p WHERE p.berkas_id = b.id AND p.semester = 1), 'belum_dimulai') AS "s1!",
                  COALESCE((SELECT p.status::text FROM penilaian p WHERE p.berkas_id = b.id AND p.semester = 2), 'belum_dimulai') AS "s2!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           WHERE b.status::text = ANY($1)
             AND ($2::bool OR m.pengguna_id = $3 OR d.pengguna_id = $3 OR m.prodi_id = ANY($4)
                  OR EXISTS (SELECT 1 FROM penempatan pe
                             WHERE pe.berkas_id = b.id AND pe.status = 'aktif' AND pe.mentor_id = $3))
           ORDER BY m.nim LIMIT 200"#,
        &status_ok,
        semua,
        pengguna.id,
        &prodi
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| BerkasAsesmen {
                berkas_id: r.id,
                nim: r.nim,
                mahasiswa: r.nama,
                status_berkas: r.status,
                semester_1: r.s1,
                semester_2: r.s2,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tes {
    use super::*;

    fn rubrik(daftar: &[(&str, f64)]) -> Vec<KomponenRubrik> {
        daftar
            .iter()
            .map(|(n, b)| KomponenRubrik {
                nama: (*n).into(),
                bobot: *b,
                penilai: PenilaiKomponen::Dosen,
            })
            .collect()
    }

    #[test]
    fn nilai_berbobot_hanya_bila_semua_komponen_terisi() {
        let r = rubrik(&[("Mitra", 60.0), ("Dosen", 40.0)]);
        let mut skor = HashMap::new();
        skor.insert("Mitra".to_string(), 80.0);
        assert_eq!(hitung(&r, &skor), None);
        skor.insert("Dosen".to_string(), 70.0);
        assert_eq!(hitung(&r, &skor), Some(76.0));
        assert_eq!(hitung(&[], &skor), None);
    }

    #[test]
    fn bobot_berbeda_menghasilkan_nilai_berbeda_untuk_skor_sama() {
        let mut skor = HashMap::new();
        skor.insert("Mitra".to_string(), 90.0);
        skor.insert("Dosen".to_string(), 60.0);
        let internship = hitung(&rubrik(&[("Mitra", 70.0), ("Dosen", 30.0)]), &skor).unwrap();
        let riset = hitung(&rubrik(&[("Mitra", 30.0), ("Dosen", 70.0)]), &skor).unwrap();
        assert_eq!((internship, riset), (81.0, 69.0));
    }
}
