//! Konversi 40 SKS dan rekognisi (M8). Kaprodi sudah memutuskan nilai lewat penetapan penilaian; BAA hanya memposting.
//! Posting membaca tiga hal tanpa menulisnya: nilai semester (Asesmen), status lunas (Keuangan), dan mata kuliah
//! konversi pada Learning Agreement yang berlaku (hasil `pemetaan_sks` yang disahkan). Aturan kesiapan ditulis SEKALI
//! di `kesiapan` dan dipakai tampilan, daftar kerja, prasyarat workflow, dan posting.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection};
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_dalam_cakupan, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
    integrations::siakad_sink::{BarisPaket, PaketRekognisi},
    konteks::KonteksPermintaan,
    modules::{
        keuangan::tagihan::status_keuangan,
        monitoring::kasus::{catat_riwayat, notifikasi_orang, CatatRiwayat},
    },
    workflow::{self, Aksi, Pemicu},
};

/// Total SKS Immersion (spesifikasi: 1 tahun = 40 SKS).
pub const TOTAL_SKS: i64 = 40;
const TAUTAN: &str = "/modul/asesmen";

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Syarat {
    /// `penilaian_ditetapkan`, `lunas`, atau `sks_40`.
    pub kunci: String,
    pub terpenuhi: bool,
    /// Keadaan sekarang dan, bila belum terpenuhi, cara memperbaikinya.
    pub keterangan: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MataKuliah {
    pub kode: String,
    pub nama: String,
    pub sks: i16,
}

#[derive(Debug)]
pub struct Kesiapan {
    pub nim: String,
    pub mahasiswa: String,
    pub periode: String,
    pub status_berkas: String,
    pub syarat: Vec<Syarat>,
    pub mata_kuliah: Vec<MataKuliah>,
    pub nilai_akhir: Option<f64>,
}

impl Kesiapan {
    pub fn siap(&self) -> bool {
        self.syarat.iter().all(|s| s.terpenuhi)
    }

    pub fn belum(&self) -> Vec<String> {
        self.syarat
            .iter()
            .filter(|s| !s.terpenuhi)
            .map(|s| s.keterangan.clone())
            .collect()
    }
}

fn bulatkan(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Menghitung kesiapan rekognisi satu berkas. Tidak mengubah apa pun.
pub async fn kesiapan(c: &mut PgConnection, berkas_id: Uuid) -> Result<Kesiapan, GalatApi> {
    let b = sqlx::query!(
        r#"SELECT m.nim, m.nama, p.nama AS periode, b.status::text AS "status!"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN periode p ON p.id = b.periode_id
           WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into())
    })?;

    let semester = sqlx::query!(
        r#"SELECT semester, status::text AS "status!", nilai_semester::float8 AS "nilai!: f64"
           FROM penilaian WHERE berkas_id = $1 AND status IN ('ditetapkan', 'terposting') ORDER BY semester"#,
        berkas_id
    )
    .fetch_all(&mut *c)
    .await?;
    let belum_sem: Vec<String> = [1_i16, 2]
        .iter()
        .filter(|s| !semester.iter().any(|r| r.semester == **s))
        .map(|s| s.to_string())
        .collect();
    let penilaian_ok = belum_sem.is_empty();
    let nilai_akhir = penilaian_ok
        .then(|| bulatkan(semester.iter().map(|r| r.nilai).sum::<f64>() / semester.len() as f64));

    let keu = status_keuangan(&mut *c, berkas_id).await?;
    let la: Option<serde_json::Value> = sqlx::query_scalar!(
        r#"SELECT la.mata_kuliah FROM learning_agreement la
           JOIN penempatan pe ON pe.id = la.penempatan_id
           WHERE pe.berkas_id = $1 AND pe.status = 'aktif' AND la.status = 'berlaku' LIMIT 1"#,
        berkas_id
    )
    .fetch_optional(&mut *c)
    .await?;
    let mk: Vec<MataKuliah> = la
        .as_ref()
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    Some(MataKuliah {
                        kode: m.get("kode")?.as_str()?.to_string(),
                        nama: m.get("nama")?.as_str()?.to_string(),
                        sks: i16::try_from(m.get("sks")?.as_i64()?).ok()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let total: i64 = mk.iter().map(|m| i64::from(m.sks)).sum();

    let syarat = vec![
        Syarat {
            kunci: "penilaian_ditetapkan".into(),
            terpenuhi: penilaian_ok,
            keterangan: if penilaian_ok {
                "Nilai semester 1 dan 2 sudah ditetapkan Kaprodi.".into()
            } else {
                format!(
                    "Nilai semester {} belum ditetapkan Kaprodi. Minta Dosen Pembimbing dan Mentor melengkapi skornya, lalu Kaprodi menetapkan.",
                    belum_sem.join(" dan ")
                )
            },
        },
        Syarat {
            kunci: "lunas".into(),
            terpenuhi: keu.lunas,
            keterangan: if keu.lunas {
                "Administrasi keuangan sudah lunas.".into()
            } else {
                format!(
                    "Administrasi keuangan belum lunas ({} tagihan belum lunas, {} belum diterbitkan). Hubungi Biro Keuangan.",
                    keu.belum_lunas, keu.belum_terbit
                )
            },
        },
        Syarat {
            kunci: "sks_40".into(),
            terpenuhi: total == TOTAL_SKS,
            keterangan: if la.is_none() {
                "Belum ada Learning Agreement yang berlaku, jadi mata kuliah konversi belum diketahui.".into()
            } else if total == TOTAL_SKS {
                format!("Konversi {TOTAL_SKS} SKS pada Learning Agreement lengkap.")
            } else {
                format!(
                    "Mata kuliah konversi pada Learning Agreement berjumlah {total} SKS, harus {TOTAL_SKS}. Minta Kaprodi memperbaiki pemetaan SKS."
                )
            },
        },
    ];
    Ok(Kesiapan {
        nim: b.nim,
        mahasiswa: b.nama,
        periode: b.periode,
        status_berkas: b.status,
        syarat,
        mata_kuliah: mk,
        nilai_akhir,
    })
}

pub(crate) async fn huruf_untuk(
    c: &mut PgConnection,
    nilai: f64,
) -> Result<(String, f64), sqlx::Error> {
    let r = sqlx::query!(
        r#"SELECT huruf, bobot_mutu::float8 AS "bobot!" FROM skala_nilai
           WHERE batas_min <= $1::float8::numeric ORDER BY batas_min DESC LIMIT 1"#,
        nilai
    )
    .fetch_one(c)
    .await?;
    Ok((r.huruf, r.bobot))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BarisRekognisi {
    pub kode_mk: String,
    pub nama_mk: String,
    pub sks: i16,
    pub nilai_huruf: String,
    pub nilai_angka: f64,
    pub versi: i32,
    pub diposting_pada: String,
    pub referensi_siakad: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DetailRekognisi {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub status_berkas: String,
    pub syarat: Vec<Syarat>,
    /// Semua syarat terpenuhi.
    pub siap: bool,
    /// Rata-rata dua nilai semester yang sudah ditetapkan.
    pub nilai_akhir: Option<f64>,
    pub nilai_huruf: Option<String>,
    pub mata_kuliah: Vec<MataKuliah>,
    pub total_sks: i64,
    /// Baris yang sudah diposting ke SIAKAD (versi terbaru tiap mata kuliah).
    pub rekognisi: Vec<BarisRekognisi>,
    /// SKS yang sudah direkognisi.
    pub sks_direkognisi: i64,
    /// Anda BAA, berkas berstatus `dinilai`, dan semua syarat terpenuhi.
    pub boleh_posting: bool,
}

const PERAN_BACA: &[Peran] = &[
    Peran::Mahasiswa,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Baa,
];

pub(crate) async fn muat_rekognisi(
    c: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<Vec<BarisRekognisi>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT ON (kode_mk) kode_mk, nama_mk, sks, nilai_huruf, nilai_angka::float8 AS "nilai_angka!",
                  versi, to_char(diposting_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diposting_pada!",
                  referensi_siakad
           FROM rekognisi WHERE berkas_id = $1 ORDER BY kode_mk, versi DESC"#,
        berkas_id
    )
    .fetch_all(c)
    .await?
    .into_iter()
    .map(|r| BarisRekognisi {
        kode_mk: r.kode_mk,
        nama_mk: r.nama_mk,
        sks: r.sks,
        nilai_huruf: r.nilai_huruf,
        nilai_angka: r.nilai_angka,
        versi: r.versi,
        diposting_pada: r.diposting_pada,
        referensi_siakad: r.referensi_siakad,
    })
    .collect())
}

async fn detail(
    c: &mut PgConnection,
    pengguna: &Pengguna,
    berkas_id: Uuid,
) -> Result<DetailRekognisi, GalatApi> {
    let k = kesiapan(c, berkas_id).await?;
    let rekognisi = muat_rekognisi(c, berkas_id).await?;
    let huruf = match k.nilai_akhir {
        Some(n) => Some(huruf_untuk(c, n).await?.0),
        None => None,
    };
    let siap = k.siap();
    Ok(DetailRekognisi {
        berkas_id,
        nim: k.nim.clone(),
        mahasiswa: k.mahasiswa.clone(),
        boleh_posting: pengguna.punya_peran(Peran::Baa) && k.status_berkas == "dinilai" && siap,
        status_berkas: k.status_berkas.clone(),
        syarat: k.syarat.clone(),
        siap,
        nilai_akhir: k.nilai_akhir,
        nilai_huruf: huruf,
        total_sks: k.mata_kuliah.iter().map(|m| i64::from(m.sks)).sum(),
        mata_kuliah: k.mata_kuliah,
        sks_direkognisi: rekognisi.iter().map(|r| i64::from(r.sks)).sum(),
        rekognisi,
    })
}

/// Kesiapan rekognisi dan hasil posting satu berkas. Mahasiswa hanya berkasnya sendiri; Kaprodi hanya prodinya.
#[utoipa::path(get, path = "/api/asesmen/berkas/{id}/rekognisi", operation_id = "asesmen_lihat_rekognisi",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DetailRekognisi),
    (status = 403, body = BodyGalat, description = "Di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DetailRekognisi>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    let mut c = status.db.acquire().await?;
    Ok(Json(detail(&mut c, &pengguna, berkas_id).await?))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RingkasanRekognisi {
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub status_berkas: String,
    /// Hanya terisi untuk berkas yang menunggu posting.
    pub siap: Option<bool>,
    pub belum: Vec<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterRekognisi {
    /// `menunggu` (berkas dinilai, bawaan) atau `terposting`.
    pub tampil: Option<String>,
}

/// Daftar kerja posting untuk BAA, Staf Biro, dan Kepala Biro (paling banyak 200).
#[utoipa::path(get, path = "/api/asesmen/rekognisi", operation_id = "asesmen_daftar_rekognisi",
    params(ParameterRekognisi), responses(
    (status = 200, body = Vec<RingkasanRekognisi>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 422, body = BodyGalat, description = "Pilihan tampil tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterRekognisi>,
) -> Result<Json<Vec<RingkasanRekognisi>>, GalatApi> {
    wajib_peran(
        &pengguna,
        &[
            Peran::Baa,
            Peran::StafBiroImmersion,
            Peran::KepalaBiroImmersion,
        ],
    )?;
    let menunggu = match q.tampil.as_deref() {
        None | Some("menunggu") => true,
        Some("terposting") => false,
        _ => {
            return Err(GalatApi::DataTidakValid(
                "Pilihan tampil tidak dikenal. Pilih menunggu atau terposting.".into(),
            ))
        }
    };
    let ids = sqlx::query_scalar!(
        r#"SELECT b.id FROM berkas_immersion b
           WHERE (CASE WHEN $1 THEN b.status = 'dinilai' ELSE b.status IN ('direkognisi', 'ditutup') END)
           ORDER BY b.status_sejak LIMIT 200"#,
        menunggu
    )
    .fetch_all(&status.db)
    .await?;
    let mut c = status.db.acquire().await?;
    let mut hasil = Vec::new();
    for id in ids {
        let k = kesiapan(&mut c, id).await?;
        hasil.push(RingkasanRekognisi {
            berkas_id: id,
            siap: menunggu.then(|| k.siap()),
            belum: if menunggu { k.belum() } else { vec![] },
            nim: k.nim,
            mahasiswa: k.mahasiswa,
            status_berkas: k.status_berkas,
        });
    }
    Ok(Json(hasil))
}

/// BAA memposting rekognisi ke SIAKAD. Satu transaksi: aksi workflow `rekognisi` (urutan, peran, prasyarat), baris
/// rekognisi, pengiriman lewat `SiakadSink`, dan penguncian kedua penilaian. Bila pengiriman gagal, tidak ada yang
/// berubah. Tidak ada jalan lain: aksi `rekognisi` tidak tersedia di endpoint aksi umum.
#[utoipa::path(post, path = "/api/asesmen/berkas/{id}/rekognisi/posting", operation_id = "asesmen_posting_rekognisi",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DetailRekognisi),
    (status = 403, body = BodyGalat, description = "Hanya BAA"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas belum dinilai atau sudah direkognisi"),
    (status = 422, body = BodyGalat, description = "Nilai, administrasi keuangan, atau konversi SKS belum lengkap"),
    (status = 503, body = BodyGalat, description = "Ekspor ke SIAKAD gagal; tidak ada yang berubah"),
))]
pub async fn posting(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
) -> Result<Json<DetailRekognisi>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Baa])?;
    let mut tx = status.db.begin().await?;
    let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    // Urutan status (409), peran (403), dan prasyarat (422) diperiksa mesin status; berkas terkunci sampai commit.
    workflow::jalankan_aksi_dalam(
        &mut tx,
        &konteks,
        Pemicu::Modul(&pengguna),
        berkas_id,
        Aksi::Rekognisi,
        None,
    )
    .await?;
    let k = kesiapan(&mut tx, berkas_id).await?;
    if !k.siap() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(k.belum()));
    }
    let nilai = k.nilai_akhir.ok_or(GalatApi::Internal)?;
    let (huruf, bobot) = huruf_untuk(&mut tx, nilai).await?;
    let paket = PaketRekognisi {
        nim: k.nim.clone(),
        periode: k.periode.clone(),
        nilai_akhir: nilai,
        versi: 1,
        baris: k
            .mata_kuliah
            .iter()
            .map(|m| BarisPaket {
                kode_mk: m.kode.clone(),
                nama_mk: m.nama.clone(),
                sks: m.sks,
                nilai_huruf: huruf.clone(),
                bobot_mutu: bobot,
            })
            .collect(),
    };
    let referensi = status.siakad_sink.kirim(&paket).await.map_err(|e| {
        tracing::error!(galat = %e, "posting rekognisi ke SIAKAD gagal");
        crate::integrations::siakad_sink::galat_pengiriman()
    })?;
    for m in &k.mata_kuliah {
        sqlx::query!(
            "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu,
                                    diposting_oleh, referensi_siakad)
             VALUES ($1, $2, $3, $4, $5::float8::numeric, $6, $7::float8::numeric, $8, $9)",
            berkas_id,
            m.kode,
            m.nama,
            m.sks,
            nilai,
            huruf,
            bobot,
            pengguna.id,
            referensi
        )
        .execute(&mut *tx)
        .await?;
    }
    let ids = sqlx::query_scalar!(
        r#"UPDATE penilaian SET status = 'terposting', status_sejak = now()
           WHERE berkas_id = $1 AND status = 'ditetapkan' RETURNING id"#,
        berkas_id
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in ids {
        catat_riwayat(
            &mut tx,
            CatatRiwayat {
                entitas: "penilaian",
                id,
                dari: Some("ditetapkan"),
                ke: "terposting",
                aksi: "posting",
                pelaku: Some(pengguna.id),
                peran: Some(Peran::Baa),
                alasan: None,
            },
        )
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "posting_rekognisi",
            entitas: "berkas_immersion",
            entitas_id: Some(berkas_id),
            peran: Some(Peran::Baa),
            nilai_lama: None,
            nilai_baru: Some(json!({
                "nilai_akhir": nilai, "huruf": huruf, "sks": TOTAL_SKS,
                "mata_kuliah": k.mata_kuliah.len(), "referensi": referensi
            })),
            alasan: None,
        },
    )
    .await?;
    if let Some(mhs) = objek.mahasiswa_pengguna_id {
        notifikasi_orang(
            &mut tx,
            berkas_id,
            "nilai_terposting",
            mhs,
            &format!("Rekognisi {TOTAL_SKS} SKS Anda sudah diposting ke SIAKAD dengan nilai akhir {huruf}."),
            TAUTAN,
        )
        .await?;
    }
    let d = detail(&mut tx, &pengguna, berkas_id).await?;
    tx.commit().await?;
    Ok(Json(d))
}
