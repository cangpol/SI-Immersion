//! Koreksi Nilai (M8): satu-satunya jalan mengubah nilai yang sudah terposting ke SIAKAD. Kaprodi mengajukan perubahan
//! skor komponen beserta alasan; BAA memutus (orang yang berbeda). Bila disetujui, dalam satu transaksi: skor menjadi
//! versi baru, nilai semester dan nilai akhir dihitung ulang server, rekognisi versi berikutnya dibuat untuk seluruh
//! mata kuliah, dan paket baru dikirim lewat `SiakadSink`. Versi lama tidak pernah diubah. Basis data hanya membuka
//! penguncian untuk penulisan yang menunjuk koreksi berstatus disetujui (migrasi 20261120000004).

use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection};
use utoipa::{IntoParams, ToSchema};

use super::{
    penilaian::{bulatkan, hitung, muat_rubrik},
    rekognisi::huruf_untuk,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, peran::Cakupan, wajib_dalam_cakupan, wajib_peran, Pengguna, Peran},
    error::{BodyGalat, GalatApi, JsonAman},
    integrations::siakad_sink::{BarisPaket, PaketRekognisi},
    konteks::KonteksPermintaan,
    modules::monitoring::kasus::{
        catat_riwayat, kunci_unik, notifikasi_orang, notifikasi_peran, teks_wajib, CatatRiwayat,
        Orang,
    },
};

const MAKS_PERUBAHAN: usize = 40;
const MAKS_TEKS: usize = 2000;
const TAUTAN: &str = "/modul/asesmen";
const PERAN_BACA: &[Peran] = &[
    Peran::Kaprodi,
    Peran::Baa,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiKoreksi {
    /// BAA menyetujui: nilai dikoreksi dan diposting ulang ke SIAKAD.
    Setujui,
    /// BAA menolak; catatan wajib.
    Tolak,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DampakSemester {
    pub semester: i16,
    pub lama: f64,
    pub baru: f64,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Dampak {
    pub semester: Vec<DampakSemester>,
    pub nilai_akhir_lama: f64,
    pub huruf_lama: String,
    pub nilai_akhir_baru: f64,
    pub huruf_baru: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PerubahanSkor {
    pub semester: i16,
    pub komponen: String,
    pub skor_lama: f64,
    pub skor_baru: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KoreksiDto {
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub alasan: String,
    /// `diajukan`, `disetujui`, atau `ditolak`.
    pub status: String,
    pub diajukan_oleh: Orang,
    pub diajukan_pada: String,
    pub diputus_oleh: Option<Orang>,
    pub diputus_pada: Option<String>,
    pub catatan_putusan: Option<String>,
    pub perubahan: Vec<PerubahanSkor>,
    /// Sebelum diputus: perkiraan dari skor sekarang. Sesudah diputus: nilai yang dibekukan saat putusan.
    pub dampak: Dampak,
    pub aksi_tersedia: Vec<AksiKoreksi>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UsulSkor {
    /// 1 atau 2.
    pub semester: i16,
    /// Nama komponen persis seperti di rubrik.
    pub komponen: String,
    /// Skor yang seharusnya, 0 sampai 100.
    pub skor: f64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyKoreksi {
    pub alasan: String,
    pub perubahan: Vec<UsulSkor>,
}

type PetaSkor = HashMap<(i16, String), f64>;

struct Terposting {
    semester: i16,
    nilai: f64,
}

/// Nilai semester terposting dan skor terkini per komponen untuk satu berkas.
async fn keadaan_sekarang(
    c: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<(Vec<Terposting>, PetaSkor), GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT id, semester, nilai_semester::float8 AS "nilai!: f64" FROM penilaian
           WHERE berkas_id = $1 AND status = 'terposting' ORDER BY semester"#,
        berkas_id
    )
    .fetch_all(&mut *c)
    .await?;
    let skor = sqlx::query!(
        r#"SELECT DISTINCT ON (n.penilaian_id, n.komponen) p.semester, n.komponen, n.skor::float8 AS "skor!"
           FROM nilai_komponen n JOIN penilaian p ON p.id = n.penilaian_id
           WHERE p.berkas_id = $1
           ORDER BY n.penilaian_id, n.komponen, n.versi DESC"#,
        berkas_id
    )
    .fetch_all(&mut *c)
    .await?;
    Ok((
        baris
            .into_iter()
            .map(|r| Terposting {
                semester: r.semester,
                nilai: r.nilai,
            })
            .collect(),
        skor.into_iter()
            .map(|r| ((r.semester, r.komponen), r.skor))
            .collect(),
    ))
}

/// Nilai semester dan nilai akhir sekarang dibanding bila `ganti` diterapkan. Tidak mengubah apa pun.
async fn hitung_dampak(
    c: &mut PgConnection,
    berkas_id: Uuid,
    ganti: &PetaSkor,
) -> Result<Dampak, GalatApi> {
    let (terposting, skor) = keadaan_sekarang(c, berkas_id).await?;
    let rubrik = muat_rubrik(c, berkas_id).await?;
    if terposting.len() != 2 {
        return Err(GalatApi::UrutanTidakSah(
            "Nilai berkas ini belum terposting untuk kedua semester, jadi belum dapat dikoreksi."
                .into(),
        ));
    }
    let mut semester = Vec::new();
    for t in &terposting {
        let mut peta: HashMap<String, f64> = skor
            .iter()
            .filter(|((s, _), _)| *s == t.semester)
            .map(|((_, k), v)| (k.clone(), *v))
            .collect();
        for ((s, k), v) in ganti {
            if *s == t.semester {
                peta.insert(k.clone(), *v);
            }
        }
        let baru = hitung(&rubrik, &peta).ok_or(GalatApi::Internal)?;
        semester.push(DampakSemester {
            semester: t.semester,
            lama: t.nilai,
            baru,
        });
    }
    let rata = |f: fn(&DampakSemester) -> f64| {
        bulatkan(semester.iter().map(f).sum::<f64>() / semester.len() as f64)
    };
    let (lama, baru) = (rata(|s| s.lama), rata(|s| s.baru));
    Ok(Dampak {
        huruf_lama: huruf_untuk(c, lama).await?.0,
        huruf_baru: huruf_untuk(c, baru).await?.0,
        nilai_akhir_lama: lama,
        nilai_akhir_baru: baru,
        semester,
    })
}

async fn bangun_dto(
    c: &mut PgConnection,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<KoreksiDto, GalatApi> {
    let k = sqlx::query!(
        r#"SELECT k.berkas_id, k.alasan, k.status::text AS "status!", k.diajukan_oleh, pa.nama AS pengaju,
                  to_char(k.diajukan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diajukan_pada!",
                  k.diputus_oleh, pm.nama AS "pemutus?",
                  to_char(k.diputus_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diputus_pada?",
                  k.catatan_putusan, k.dampak, m.nim, m.nama AS mahasiswa
           FROM koreksi_nilai k
           JOIN pengguna pa ON pa.id = k.diajukan_oleh
           LEFT JOIN pengguna pm ON pm.id = k.diputus_oleh
           JOIN berkas_immersion b ON b.id = k.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE k.id = $1"#,
        id
    )
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Koreksi Nilai tidak ditemukan. Muat ulang daftar koreksi.".into()))?;
    let perubahan: Vec<PerubahanSkor> = sqlx::query!(
        r#"SELECT semester, komponen, skor_lama::float8 AS "skor_lama!", skor_baru::float8 AS "skor_baru!"
           FROM koreksi_nilai_perubahan WHERE koreksi_id = $1 ORDER BY semester, komponen"#,
        id
    )
    .fetch_all(&mut *c)
    .await?
    .into_iter()
    .map(|r| PerubahanSkor {
        semester: r.semester,
        komponen: r.komponen,
        skor_lama: r.skor_lama,
        skor_baru: r.skor_baru,
    })
    .collect();
    let dampak = match k
        .dampak
        .clone()
        .and_then(|d| serde_json::from_value(d).ok())
    {
        Some(d) => d,
        None => {
            let ganti: PetaSkor = perubahan
                .iter()
                .map(|p| ((p.semester, p.komponen.clone()), p.skor_baru))
                .collect();
            hitung_dampak(c, k.berkas_id, &ganti).await?
        }
    };
    let bisa_putus = k.status == "diajukan"
        && pengguna.punya_peran(Peran::Baa)
        && pengguna.id != k.diajukan_oleh;
    Ok(KoreksiDto {
        id,
        berkas_id: k.berkas_id,
        nim: k.nim,
        mahasiswa: k.mahasiswa,
        alasan: k.alasan,
        status: k.status,
        diajukan_oleh: Orang {
            id: k.diajukan_oleh,
            nama: k.pengaju,
        },
        diajukan_pada: k.diajukan_pada,
        diputus_oleh: k
            .diputus_oleh
            .zip(k.pemutus)
            .map(|(id, nama)| Orang { id, nama }),
        diputus_pada: k.diputus_pada,
        catatan_putusan: k.catatan_putusan,
        perubahan,
        dampak,
        aksi_tersedia: if bisa_putus {
            vec![AksiKoreksi::Setujui, AksiKoreksi::Tolak]
        } else {
            vec![]
        },
    })
}

/// Kaprodi mengajukan Koreksi Nilai untuk berkas yang nilainya sudah terposting. Server menghitung dampaknya.
#[utoipa::path(post, path = "/api/asesmen/berkas/{id}/koreksi", operation_id = "asesmen_ajukan_koreksi",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyKoreksi, responses(
    (status = 201, body = KoreksiDto),
    (status = 403, body = BodyGalat, description = "Hanya Kaprodi prodi mahasiswa"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Nilai belum terposting, atau masih ada koreksi yang diajukan"),
    (status = 422, body = BodyGalat, description = "Alasan atau perubahan skor tidak sah"),
))]
pub async fn ajukan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyKoreksi>,
) -> Result<(StatusCode, Json<KoreksiDto>), GalatApi> {
    wajib_peran(&pengguna, &[Peran::Kaprodi])?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    let berwenang = pengguna.peran.iter().any(|r| {
        r.peran == Peran::Kaprodi && matches!(&r.cakupan, Cakupan::Prodi(x) if *x == objek.prodi_id)
    });
    if !berwenang {
        return Err(GalatApi::Dilarang(
            "Hanya Kaprodi prodi mahasiswa ini yang dapat mengajukan Koreksi Nilai. Peran lain tidak dapat mengajukan atas namanya.".into(),
        ));
    }
    let mut tx = status.db.begin().await?;
    // Kunci berkas: pengajuan dan posting pada berkas yang sama berjalan bergantian.
    let status_berkas: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "s!" FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let (terposting, skor_sekarang) = keadaan_sekarang(&mut tx, berkas_id).await?;
    if !matches!(status_berkas.as_str(), "direkognisi" | "ditutup") || terposting.len() != 2 {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Berkas berstatus \"{status_berkas}\", jadi nilainya belum terposting ke SIAKAD. Koreksi Nilai hanya untuk nilai yang sudah terposting."
        )));
    }
    let alasan = teks_wajib(&b.alasan, "Alasan koreksi", MAKS_TEKS)?;
    if b.perubahan.is_empty() || b.perubahan.len() > MAKS_PERUBAHAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Isi satu sampai {MAKS_PERUBAHAN} perubahan skor. Tiap perubahan menyebut semester, komponen, dan skor yang seharusnya."
        )));
    }
    let rubrik = muat_rubrik(&mut tx, berkas_id).await?;
    let mut usul: Vec<(i16, String, f64, f64)> = Vec::new();
    for u in &b.perubahan {
        let nama = u.komponen.trim().to_string();
        if !rubrik.iter().any(|k| k.nama == nama) {
            return Err(GalatApi::DataTidakValid(format!(
                "Komponen \"{nama}\" tidak ada di rubrik. Pilih salah satu: {}.",
                rubrik
                    .iter()
                    .map(|k| k.nama.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        if !u.skor.is_finite() || !(0.0..=100.0).contains(&u.skor) {
            return Err(GalatApi::DataTidakValid(
                "Skor harus berupa angka 0 sampai 100. Perbaiki angkanya lalu ajukan lagi.".into(),
            ));
        }
        let baru = bulatkan(u.skor);
        let Some(lama) = skor_sekarang.get(&(u.semester, nama.clone())).copied() else {
            return Err(GalatApi::DataTidakValid(format!(
                "Semester {} tidak punya skor untuk komponen \"{nama}\". Semester harus 1 atau 2.",
                u.semester
            )));
        };
        if (lama - baru).abs() < 0.005 {
            return Err(GalatApi::DataTidakValid(format!(
                "Skor \"{nama}\" semester {} sudah {} . Hapus perubahan yang tidak mengubah apa pun.",
                u.semester,
                format!("{lama}").replace('.', ",")
            )));
        }
        if usul
            .iter()
            .any(|(s, k, _, _)| *s == u.semester && *k == nama)
        {
            return Err(GalatApi::DataTidakValid(format!(
                "Komponen \"{nama}\" semester {} disebut dua kali. Satu komponen cukup satu perubahan.",
                u.semester
            )));
        }
        usul.push((u.semester, nama, lama, baru));
    }
    let id: Uuid = match sqlx::query_scalar!(
        "INSERT INTO koreksi_nilai (berkas_id, alasan, diajukan_oleh) VALUES ($1, $2, $3) RETURNING id",
        berkas_id,
        alasan,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(e) if kunci_unik(&e) => {
            return Err(GalatApi::UrutanTidakSah(
                "Masih ada Koreksi Nilai untuk berkas ini yang menunggu keputusan BAA. Tunggu putusannya sebelum mengajukan lagi.".into(),
            ))
        }
        Err(e) => return Err(e.into()),
    };
    for (semester, komponen, lama, baru) in &usul {
        sqlx::query!(
            "INSERT INTO koreksi_nilai_perubahan (koreksi_id, semester, komponen, skor_lama, skor_baru)
             VALUES ($1, $2, $3, $4::float8::numeric, $5::float8::numeric)",
            id,
            semester,
            komponen,
            lama,
            baru
        )
        .execute(&mut *tx)
        .await?;
    }
    catat_riwayat(
        &mut tx,
        CatatRiwayat {
            entitas: "koreksi_nilai",
            id,
            dari: None,
            ke: "diajukan",
            aksi: "ajukan",
            pelaku: Some(pengguna.id),
            peran: Some(Peran::Kaprodi),
            alasan: Some(&alasan),
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "ajukan_koreksi_nilai",
            entitas: "koreksi_nilai",
            entitas_id: Some(id),
            peran: Some(Peran::Kaprodi),
            nilai_lama: None,
            nilai_baru: Some(json!({ "berkas_id": berkas_id, "perubahan": usul.len() })),
            alasan: Some(&alasan),
        },
    )
    .await?;
    notifikasi_peran(
        &mut tx,
        berkas_id,
        "koreksi_diajukan",
        Peran::Baa,
        "Kaprodi mengajukan Koreksi Nilai yang menunggu keputusan BAA.",
        TAUTAN,
    )
    .await?;
    let dto = bangun_dto(&mut tx, &pengguna, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RingkasanKoreksi {
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub nim: String,
    pub mahasiswa: String,
    pub status: String,
    pub alasan: String,
    pub diajukan_pada: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterKoreksi {
    /// `diajukan`, `disetujui`, atau `ditolak`.
    pub status: Option<String>,
}

/// Daftar Koreksi Nilai: Kaprodi melihat prodinya; BAA, Staf, dan Kepala Biro melihat semuanya (paling banyak 200).
#[utoipa::path(get, path = "/api/asesmen/koreksi", operation_id = "asesmen_daftar_koreksi",
    params(ParameterKoreksi), responses(
    (status = 200, body = Vec<RingkasanKoreksi>),
    (status = 403, body = BodyGalat, description = "Peran tidak berwenang"),
    (status = 422, body = BodyGalat, description = "Status tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterKoreksi>,
) -> Result<Json<Vec<RingkasanKoreksi>>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    if let Some(s) = &q.status {
        if !["diajukan", "disetujui", "ditolak"].contains(&s.as_str()) {
            return Err(GalatApi::DataTidakValid(
                "Status tidak dikenal. Pilih diajukan, disetujui, atau ditolak.".into(),
            ));
        }
    }
    let semua = pengguna.punya_peran(Peran::Baa)
        || pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion);
    let prodi: Vec<Uuid> = pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::Kaprodi, Cakupan::Prodi(id)) => Some(*id),
            _ => None,
        })
        .collect();
    let baris = sqlx::query!(
        r#"SELECT k.id, k.berkas_id, m.nim, m.nama AS mahasiswa, k.status::text AS "status!", k.alasan,
                  to_char(k.diajukan_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "diajukan_pada!"
           FROM koreksi_nilai k
           JOIN berkas_immersion b ON b.id = k.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE ($1::text IS NULL OR k.status::text = $1) AND ($2::bool OR m.prodi_id = ANY($3))
           ORDER BY k.diajukan_pada LIMIT 200"#,
        q.status,
        semua,
        &prodi
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris
            .into_iter()
            .map(|r| RingkasanKoreksi {
                id: r.id,
                berkas_id: r.berkas_id,
                nim: r.nim,
                mahasiswa: r.mahasiswa,
                status: r.status,
                alasan: r.alasan,
                diajukan_pada: r.diajukan_pada,
            })
            .collect(),
    ))
}

/// Detail satu Koreksi Nilai dengan skor lama dan baru serta dampaknya pada nilai akhir.
#[utoipa::path(get, path = "/api/asesmen/koreksi/{id}", operation_id = "asesmen_detail_koreksi",
    params(("id" = Uuid, Path, description = "ID koreksi")), responses(
    (status = 200, body = KoreksiDto),
    (status = 403, body = BodyGalat, description = "Di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Koreksi tidak ada"),
))]
pub async fn detail(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<KoreksiDto>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BACA)?;
    let berkas_id: Uuid =
        sqlx::query_scalar!("SELECT berkas_id FROM koreksi_nilai WHERE id = $1", id)
            .fetch_optional(&status.db)
            .await?
            .ok_or_else(|| {
                GalatApi::TidakDitemukan(
                    "Koreksi Nilai tidak ditemukan. Muat ulang daftar koreksi.".into(),
                )
            })?;
    let objek = muat_objek_berkas(&status.db, berkas_id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    let mut c = status.db.acquire().await?;
    Ok(Json(bangun_dto(&mut c, &pengguna, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiKoreksi {
    pub aksi: AksiKoreksi,
    /// `tolak`: wajib. `setujui`: opsional.
    pub catatan: Option<String>,
}

/// BAA memutus Koreksi Nilai. Menyetujui = mengoreksi dan memposting ulang dalam satu transaksi; bila pengiriman ke
/// SIAKAD gagal, tidak ada yang berubah dan koreksi tetap diajukan.
#[utoipa::path(post, path = "/api/asesmen/koreksi/{id}/aksi", operation_id = "asesmen_aksi_koreksi",
    params(("id" = Uuid, Path, description = "ID koreksi")), request_body = BodyAksiKoreksi, responses(
    (status = 200, body = KoreksiDto),
    (status = 403, body = BodyGalat, description = "Hanya BAA, dan bukan orang yang mengajukan"),
    (status = 404, body = BodyGalat, description = "Koreksi tidak ada"),
    (status = 409, body = BodyGalat, description = "Koreksi sudah diputus"),
    (status = 422, body = BodyGalat, description = "Catatan penolakan kosong"),
    (status = 503, body = BodyGalat, description = "Pengiriman ke SIAKAD gagal; tidak ada yang berubah"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiKoreksi>,
) -> Result<Json<KoreksiDto>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Baa])?;
    let mut tx = status.db.begin().await?;
    let k = sqlx::query!(
        r#"SELECT berkas_id, status::text AS "status!", diajukan_oleh, alasan FROM koreksi_nilai
           WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Koreksi Nilai tidak ditemukan. Muat ulang daftar koreksi.".into())
    })?;
    if k.diajukan_oleh == pengguna.id {
        return Err(GalatApi::Dilarang(
            "Anda yang mengajukan koreksi ini, jadi tidak dapat memutusnya. Putusan harus dari orang lain di BAA.".into(),
        ));
    }
    if k.status != "diajukan" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Koreksi ini sudah {}. Muat ulang daftar koreksi untuk melihat keadaan terbaru.",
            k.status
        )));
    }
    let berkas_id = k.berkas_id;
    sqlx::query!(
        "SELECT id FROM berkas_immersion WHERE id = $1 FOR UPDATE",
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;
    let catatan = match b
        .catatan
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) => Some(teks_wajib(c, "Catatan putusan", MAKS_TEKS)?),
        None => None,
    };

    match b.aksi {
        AksiKoreksi::Tolak => {
            let Some(catatan) = catatan else {
                return Err(GalatApi::DataTidakValid(
                    "Tulis catatan penolakan supaya Kaprodi tahu apa yang perlu diperbaiki sebelum mengajukan lagi.".into(),
                ));
            };
            sqlx::query!(
                "UPDATE koreksi_nilai SET status = 'ditolak', diputus_oleh = $2, diputus_pada = now(), catatan_putusan = $3
                 WHERE id = $1",
                id,
                pengguna.id,
                catatan
            )
            .execute(&mut *tx)
            .await?;
            catat_riwayat(
                &mut tx,
                CatatRiwayat {
                    entitas: "koreksi_nilai",
                    id,
                    dari: Some("diajukan"),
                    ke: "ditolak",
                    aksi: "tolak",
                    pelaku: Some(pengguna.id),
                    peran: Some(Peran::Baa),
                    alasan: Some(&catatan),
                },
            )
            .await?;
            audit::catat(
                &mut tx,
                &konteks,
                Entri {
                    aksi: "tolak_koreksi_nilai",
                    entitas: "koreksi_nilai",
                    entitas_id: Some(id),
                    peran: Some(Peran::Baa),
                    nilai_lama: None,
                    nilai_baru: None,
                    alasan: Some(&catatan),
                },
            )
            .await?;
            notifikasi_orang(
                &mut tx,
                berkas_id,
                "koreksi_diputus",
                k.diajukan_oleh,
                &format!("Koreksi Nilai ditolak BAA: {catatan}"),
                TAUTAN,
            )
            .await?;
        }
        AksiKoreksi::Setujui => {
            let perubahan = sqlx::query!(
                r#"SELECT semester, komponen, skor_baru::float8 AS "skor_baru!"
                   FROM koreksi_nilai_perubahan WHERE koreksi_id = $1"#,
                id
            )
            .fetch_all(&mut *tx)
            .await?;
            let ganti: PetaSkor = perubahan
                .iter()
                .map(|p| ((p.semester, p.komponen.clone()), p.skor_baru))
                .collect();
            let dampak = hitung_dampak(&mut tx, berkas_id, &ganti).await?;
            sqlx::query!(
                "UPDATE koreksi_nilai SET status = 'disetujui', diputus_oleh = $2, diputus_pada = now(),
                        catatan_putusan = $3, dampak = $4 WHERE id = $1",
                id,
                pengguna.id,
                catatan,
                serde_json::to_value(&dampak).map_err(|_| GalatApi::Internal)?
            )
            .execute(&mut *tx)
            .await?;
            // Skor baru = versi baru milik koreksi ini; versi lama tidak disentuh.
            for p in &perubahan {
                sqlx::query!(
                    "INSERT INTO nilai_komponen (penilaian_id, komponen, skor, versi, penilai_id, koreksi_id)
                     SELECT pl.id, $3, $4::float8::numeric,
                            (SELECT COALESCE(MAX(n.versi), 0) + 1 FROM nilai_komponen n
                              WHERE n.penilaian_id = pl.id AND n.komponen = $3),
                            $5, $6
                     FROM penilaian pl WHERE pl.berkas_id = $1 AND pl.semester = $2",
                    berkas_id,
                    p.semester,
                    p.komponen,
                    p.skor_baru,
                    k.diajukan_oleh,
                    id
                )
                .execute(&mut *tx)
                .await?;
            }
            for s in &dampak.semester {
                if !perubahan.iter().any(|p| p.semester == s.semester) {
                    continue;
                }
                let (huruf, _) = huruf_untuk(&mut tx, s.baru).await?;
                sqlx::query!(
                    "UPDATE penilaian SET nilai_semester = $3::float8::numeric, nilai_huruf = $4,
                            versi_nilai = versi_nilai + 1, koreksi_terakhir_id = $5
                     WHERE berkas_id = $1 AND semester = $2",
                    berkas_id,
                    s.semester,
                    s.baru,
                    huruf,
                    id
                )
                .execute(&mut *tx)
                .await?;
            }
            // Mata kuliah mengikuti rekognisi yang sudah terposting (bukan LA sekarang): koreksi hanya mengubah nilai.
            let mk = sqlx::query!(
                r#"SELECT DISTINCT ON (kode_mk) kode_mk, nama_mk, sks, versi FROM rekognisi
                   WHERE berkas_id = $1 ORDER BY kode_mk, versi DESC"#,
                berkas_id
            )
            .fetch_all(&mut *tx)
            .await?;
            let Some(versi_lama) = mk.first().map(|m| m.versi) else {
                return Err(GalatApi::UrutanTidakSah(
                    "Berkas ini belum punya rekognisi terposting, jadi tidak ada yang dapat dikoreksi.".into(),
                ));
            };
            let versi = versi_lama + 1;
            let (huruf, bobot) = huruf_untuk(&mut tx, dampak.nilai_akhir_baru).await?;
            let info = sqlx::query!(
                "SELECT m.nim, p.nama AS periode FROM berkas_immersion b
                 JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id JOIN periode p ON p.id = b.periode_id
                 WHERE b.id = $1",
                berkas_id
            )
            .fetch_one(&mut *tx)
            .await?;
            let paket = PaketRekognisi {
                nim: info.nim,
                periode: info.periode,
                nilai_akhir: dampak.nilai_akhir_baru,
                versi,
                baris: mk
                    .iter()
                    .map(|m| BarisPaket {
                        kode_mk: m.kode_mk.clone(),
                        nama_mk: m.nama_mk.clone(),
                        sks: m.sks,
                        nilai_huruf: huruf.clone(),
                        bobot_mutu: bobot,
                    })
                    .collect(),
            };
            let referensi = status.siakad_sink.kirim(&paket).await.map_err(|e| {
                tracing::error!(galat = %e, "posting ulang rekognisi ke SIAKAD gagal");
                crate::integrations::siakad_sink::galat_pengiriman()
            })?;
            for m in &mk {
                sqlx::query!(
                    "INSERT INTO rekognisi (berkas_id, kode_mk, nama_mk, sks, nilai_angka, nilai_huruf, bobot_mutu,
                                            versi, koreksi_id, diposting_oleh, referensi_siakad)
                     VALUES ($1, $2, $3, $4, $5::float8::numeric, $6, $7::float8::numeric, $8, $9, $10, $11)",
                    berkas_id,
                    m.kode_mk,
                    m.nama_mk,
                    m.sks,
                    dampak.nilai_akhir_baru,
                    huruf,
                    bobot,
                    versi,
                    id,
                    pengguna.id,
                    referensi
                )
                .execute(&mut *tx)
                .await?;
            }
            catat_riwayat(
                &mut tx,
                CatatRiwayat {
                    entitas: "koreksi_nilai",
                    id,
                    dari: Some("diajukan"),
                    ke: "disetujui",
                    aksi: "setujui",
                    pelaku: Some(pengguna.id),
                    peran: Some(Peran::Baa),
                    alasan: catatan.as_deref(),
                },
            )
            .await?;
            audit::catat(
                &mut tx,
                &konteks,
                Entri {
                    aksi: "setujui_koreksi_nilai",
                    entitas: "koreksi_nilai",
                    entitas_id: Some(id),
                    peran: Some(Peran::Baa),
                    nilai_lama: Some(json!({ "nilai_akhir": dampak.nilai_akhir_lama, "huruf": dampak.huruf_lama })),
                    nilai_baru: Some(json!({
                        "nilai_akhir": dampak.nilai_akhir_baru, "huruf": dampak.huruf_baru,
                        "versi_rekognisi": versi, "referensi": referensi
                    })),
                    alasan: Some(&k.alasan),
                },
            )
            .await?;
            let pesan = format!(
                "Koreksi Nilai disetujui BAA: nilai akhir menjadi {} dan sudah diposting ulang ke SIAKAD.",
                dampak.huruf_baru
            );
            notifikasi_orang(
                &mut tx,
                berkas_id,
                "koreksi_diputus",
                k.diajukan_oleh,
                &pesan,
                TAUTAN,
            )
            .await?;
            if let Some(mhs) = objek.mahasiswa_pengguna_id {
                notifikasi_orang(&mut tx, berkas_id, "nilai_dikoreksi", mhs, &pesan, TAUTAN)
                    .await?;
            }
        }
    }
    let dto = bangun_dto(&mut tx, &pengguna, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}
