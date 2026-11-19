//! Rekap hasil survei (M9). Hanya angka agregat: jawaban individual tidak pernah keluar lewat API mana pun, dan teks bebas
//! tidak ditampilkan sama sekali. Pagar anonimitas: bagian yang dijawab kurang dari `MINIMAL_RESPONDEN` orang
//! disembunyikan di server, supaya jawaban seseorang tidak dapat ditebak dari angkanya.

use std::collections::BTreeMap;

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi},
};

/// Jumlah responden minimum agar angka ditampilkan.
pub const MINIMAL_RESPONDEN: i64 = 5;

const PERAN_REKAP: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Lpm,
    Peran::WrAkademik,
    Peran::Rektor,
];

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterRekap {
    pub instrumen_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ItemJumlah {
    pub label: String,
    pub jumlah: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RekapPertanyaan {
    pub id: Uuid,
    pub urutan: i32,
    pub teks: String,
    pub tipe: String,
    /// Jumlah yang menjawab pertanyaan ini.
    pub jumlah: i64,
    /// Salah bila `jumlah` kurang dari minimal responden; angka di bawahnya disembunyikan.
    pub cukup: bool,
    /// Rata-rata skala 1 sampai 5.
    pub rata: Option<f64>,
    /// Sebaran skala atau pilihan.
    pub sebaran: Vec<ItemJumlah>,
    /// Persen yang memilih opsi bertanda "bekerja atau lanjut studi" (tracer).
    pub persen_positif: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RekapSurvei {
    pub instrumen_id: Uuid,
    pub jenis: String,
    pub judul: String,
    pub responden: i64,
    pub minimal: i64,
    pub cukup: bool,
    pub pertanyaan: Vec<RekapPertanyaan>,
}

fn bulatkan(x: f64, desimal: f64) -> f64 {
    (x * desimal).round() / desimal
}

/// Rekap satu instrumen. Bila respondennya kurang dari minimal, hanya jumlahnya yang dikembalikan.
#[utoipa::path(get, path = "/api/outcome/survei/rekap", operation_id = "survei_rekap", params(ParameterRekap), responses(
    (status = 200, body = RekapSurvei),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = BodyGalat, description = "Instrumen tidak ada"),
))]
pub async fn rekap(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterRekap>,
) -> Result<Json<RekapSurvei>, GalatApi> {
    wajib_peran(&pengguna, PERAN_REKAP)?;
    let i = sqlx::query!(
        r#"SELECT jenis::text AS "jenis!", judul,
                  (SELECT count(*) FROM jawaban_survei j WHERE j.instrumen_id = $1) AS "responden!"
           FROM instrumen_survei WHERE id = $1"#,
        q.instrumen_id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Instrumen tidak ditemukan. Muat ulang daftar instrumen.".into())
    })?;
    let cukup = i.responden >= MINIMAL_RESPONDEN;
    let mut hasil = RekapSurvei {
        instrumen_id: q.instrumen_id,
        jenis: i.jenis,
        judul: i.judul,
        responden: i.responden,
        minimal: MINIMAL_RESPONDEN,
        cukup,
        pertanyaan: Vec::new(),
    };
    if !cukup {
        return Ok(Json(hasil));
    }
    let pertanyaan = sqlx::query!(
        r#"SELECT id, urutan, teks, tipe::text AS "tipe!", opsi, opsi_positif
           FROM pertanyaan_survei WHERE instrumen_id = $1 ORDER BY urutan"#,
        q.instrumen_id
    )
    .fetch_all(&status.db)
    .await?;
    let butir = sqlx::query!(
        r#"SELECT b.pertanyaan_id, b.skala, b.pilihan, count(*) AS "n!"
           FROM jawaban_butir b JOIN jawaban_survei j ON j.id = b.jawaban_id
           WHERE j.instrumen_id = $1 GROUP BY b.pertanyaan_id, b.skala, b.pilihan"#,
        q.instrumen_id
    )
    .fetch_all(&status.db)
    .await?;
    type BarisButir = (Option<i16>, Option<String>, i64);
    let mut per: BTreeMap<Uuid, Vec<BarisButir>> = BTreeMap::new();
    for b in butir {
        per.entry(b.pertanyaan_id)
            .or_default()
            .push((b.skala, b.pilihan, b.n));
    }
    for p in pertanyaan {
        let baris = per.remove(&p.id).unwrap_or_default();
        let jumlah: i64 = baris.iter().map(|b| b.2).sum();
        let cukup_q = jumlah >= MINIMAL_RESPONDEN;
        let mut item = RekapPertanyaan {
            id: p.id,
            urutan: p.urutan,
            teks: p.teks,
            tipe: p.tipe.clone(),
            jumlah,
            cukup: cukup_q,
            rata: None,
            sebaran: Vec::new(),
            persen_positif: None,
        };
        if cukup_q {
            match p.tipe.as_str() {
                "skala" => {
                    let jumlah_skala = |n: i16| -> i64 {
                        baris.iter().filter(|b| b.0 == Some(n)).map(|b| b.2).sum()
                    };
                    let total: i64 = (1..=5).map(|n| i64::from(n) * jumlah_skala(n)).sum();
                    item.rata = Some(bulatkan(total as f64 / jumlah as f64, 100.0));
                    item.sebaran = (1..=5)
                        .map(|n| ItemJumlah {
                            label: n.to_string(),
                            jumlah: jumlah_skala(n),
                        })
                        .collect();
                }
                "pilihan" => {
                    let opsi = p.opsi.clone().unwrap_or_default();
                    item.sebaran = opsi
                        .iter()
                        .map(|o| ItemJumlah {
                            label: o.clone(),
                            jumlah: baris
                                .iter()
                                .filter(|b| b.1.as_deref() == Some(o))
                                .map(|b| b.2)
                                .sum(),
                        })
                        .collect();
                    if let Some(positif) = p.opsi_positif.filter(|v| !v.is_empty()) {
                        let n: i64 = item
                            .sebaran
                            .iter()
                            .filter(|s| positif.contains(&s.label))
                            .map(|s| s.jumlah)
                            .sum();
                        item.persen_positif =
                            Some(bulatkan(n as f64 * 100.0 / jumlah as f64, 10.0));
                    }
                }
                _ => {}
            }
        }
        hasil.pertanyaan.push(item);
    }
    Ok(Json(hasil))
}
