//! Rantai keputusan paket gate: ajukan (Biro), rekomendasikan (WR Akademik), tetapkan (penetap menurut konfigurasi),
//! atau kembalikan dengan alasan. Satu pintu: `POST /api/gate/paket/{id}/aksi`; status tidak pernah dikirim klien.
//! Penetapan berjalan dalam satu transaksi: keputusan, nomor SK, dan perpindahan status SEMUA berkas dalam paket
//! lewat `workflow::jalankan_aksi_dalam` (kegagalan satu berkas membatalkan semuanya).

use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::ToSchema;

use super::{
    kriteria,
    paket::{
        catat_paket, fakultas_dibatasi, muat_detail, DetailPaket, PerpindahanPaket, PERAN_BIRO,
    },
    JenisGate,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    workflow::{self, aksi::Aksi, Pemicu},
};

const PERAN_GATE: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::WrAkademik,
    Peran::Rektor,
];
const MAKS_TEKS: usize = 1000;
/// Kunci advisory untuk penomoran SK: dua penetapan bersamaan tidak boleh mendapat nomor yang sama.
const KUNCI_NOMOR_SK: i64 = 7_010_001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPaket {
    Ajukan,
    Rekomendasikan,
    Kembalikan,
    Tetapkan,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BerkasCoret {
    pub berkas_id: Uuid,
    /// Alasan pencoretan; wajib dan tercatat di riwayat berkas.
    pub alasan: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiPaket {
    pub aksi: AksiPaket,
    /// Wajib untuk `kembalikan`.
    pub alasan: Option<String>,
    /// Hanya untuk `tetapkan`: nama yang dicoret pimpinan dari paket.
    pub coret: Option<Vec<BerkasCoret>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyCatatanDekan {
    pub isi: String,
}

pub(super) fn peran_dari_str(s: &str) -> Option<Peran> {
    match s {
        "rektor" => Some(Peran::Rektor),
        "wr_akademik" => Some(Peran::WrAkademik),
        _ => None,
    }
}

fn punya_peran(p: &Pengguna, peran: Peran) -> bool {
    p.peran.iter().any(|x| x.peran == peran)
}

fn teks_wajib(nilai: Option<&str>, nama: &str) -> Result<String, GalatApi> {
    let t = nilai.map(str::trim).unwrap_or_default();
    if t.is_empty() {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} wajib diisi. Tulis singkat agar pihak terkait tahu apa yang harus dilakukan."
        )));
    }
    if t.chars().count() > MAKS_TEKS {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} terlalu panjang. Ringkas hingga maksimal {MAKS_TEKS} karakter."
        )));
    }
    Ok(t.to_string())
}

struct PaketKunci {
    status: String,
    jenis: JenisGate,
    periode_id: Uuid,
    peran_penetap: Option<Peran>,
    disusun_oleh: Uuid,
    diajukan_oleh: Option<Uuid>,
    direkomendasikan_oleh: Option<Uuid>,
}

/// Nomor SK berikutnya untuk jenis gate ini pada tahun berjalan (jam server, WIB), mis. `SK/GATE-ELIG/2026/0001`.
/// Pemanggil memegang kunci advisory; kolom `nomor_sk` yang unik menjadi pagar terakhir.
async fn nomor_sk_berikut(
    tx: &mut sqlx::PgConnection,
    jenis: JenisGate,
) -> Result<String, GalatApi> {
    let tahun: String = sqlx::query_scalar!(
        r#"SELECT to_char(now() AT TIME ZONE 'Asia/Jakarta', 'YYYY') AS "tahun!""#
    )
    .fetch_one(&mut *tx)
    .await?;
    let kode = match jenis {
        JenisGate::Eligibility => "ELIG",
        JenisGate::Placement => "PLCM",
    };
    let awalan = format!("SK/GATE-{kode}/{tahun}/");
    let ada: i64 = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM paket_gate WHERE nomor_sk LIKE $1"#,
        format!("{awalan}%")
    )
    .fetch_one(&mut *tx)
    .await?;
    Ok(format!("{awalan}{:04}", ada + 1))
}

/// Menjalankan satu aksi pada paket gate. Peran dan urutan diperiksa di server: Biro mengajukan, WR Akademik
/// merekomendasikan, penetap (Rektor atau WR Akademik menurut konfigurasi, dibekukan saat diajukan) menetapkan.
/// Penetapan memindahkan status semua berkas dalam paket sekaligus dalam satu transaksi.
#[utoipa::path(post, path = "/api/gate/paket/{id}/aksi", operation_id = "gate_aksi_paket",
    params(("id" = Uuid, Path, description = "ID paket")), request_body = BodyAksiPaket, responses(
    (status = 200, body = DetailPaket),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran bukan pemilik langkah ini, atau pelaku sama dengan penyusun atau peninjau"),
    (status = 404, body = crate::error::BodyGalat, description = "Paket tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sesuai status paket"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan atau daftar coret tidak valid, atau ada berkas yang tidak lagi memenuhi kriteria"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiPaket>,
) -> Result<Json<DetailPaket>, GalatApi> {
    wajib_peran(&pengguna, PERAN_GATE)?;
    let mut tx = status.db.begin().await?;
    let r = sqlx::query!(
        r#"SELECT status::text AS "status!", jenis::text AS "jenis!", periode_id, peran_penetap::text AS "peran_penetap?",
                  disusun_oleh, diajukan_oleh, direkomendasikan_oleh
           FROM paket_gate WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Paket gate tidak ditemukan. Periksa kembali nomor paketnya.".into())
    })?;
    let paket = PaketKunci {
        status: r.status,
        jenis: JenisGate::dari_str(&r.jenis).ok_or(GalatApi::Internal)?,
        periode_id: r.periode_id,
        peran_penetap: r.peran_penetap.as_deref().and_then(peran_dari_str),
        disusun_oleh: r.disusun_oleh,
        diajukan_oleh: r.diajukan_oleh,
        direkomendasikan_oleh: r.direkomendasikan_oleh,
    };
    if b.coret.is_some() && b.aksi != AksiPaket::Tetapkan {
        return Err(GalatApi::DataTidakValid(
            "Daftar coret hanya dipakai saat menetapkan paket. Hapus daftar coret dari permintaan."
                .into(),
        ));
    }

    match b.aksi {
        AksiPaket::Ajukan => {
            if paket.status != "disusun" {
                return Err(salah_urutan("diajukan", &paket.status));
            }
            wajib_peran(&pengguna, PERAN_BIRO).map_err(|_| {
                GalatApi::Dilarang(
                    "Paket gate diajukan oleh Staf atau Kepala Biro Immersion.".into(),
                )
            })?;
            let peran = peran_pemakai(&pengguna, PERAN_BIRO);
            // Peran penetap dibekukan sekarang: perubahan konfigurasi berikutnya tidak mengubah paket ini.
            let penetap: String = sqlx::query_scalar!(
                r#"SELECT peran_penetap::text AS "p!" FROM konfigurasi_gate WHERE jenis_gate::text = $1"#,
                paket.jenis.sebagai_str()
            )
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query!(
                "UPDATE paket_gate SET status = 'diajukan', diajukan_oleh = $2, diajukan_pada = now(),
                        peran_penetap = $3::text::peran WHERE id = $1",
                id,
                pengguna.id,
                penetap
            )
            .execute(&mut *tx)
            .await?;
            catat_paket(
                &mut tx,
                &konteks,
                pengguna.id,
                PerpindahanPaket {
                    id,
                    dari: Some("disusun"),
                    ke: "diajukan",
                    aksi_riwayat: "ajukan",
                    aksi_audit: "ajukan_paket_gate",
                    peran,
                    alasan: None,
                    nilai_baru: json!({ "status": "diajukan", "peran_penetap": penetap }),
                },
            )
            .await?;
        }
        AksiPaket::Rekomendasikan => {
            if paket.status != "diajukan" {
                return Err(salah_urutan("direkomendasikan", &paket.status));
            }
            if paket.peran_penetap != Some(Peran::Rektor) {
                return Err(GalatApi::UrutanTidakSah(
                    "Penetap gate ini adalah WR Akademik, jadi paket tidak perlu direkomendasikan: WR Akademik langsung menetapkan atau mengembalikan paket.".into(),
                ));
            }
            if !punya_peran(&pengguna, Peran::WrAkademik) {
                return Err(GalatApi::Dilarang(
                    "Rekomendasi paket gate hanya dapat diberikan oleh WR Akademik.".into(),
                ));
            }
            sqlx::query!(
                "UPDATE paket_gate SET status = 'direkomendasikan', direkomendasikan_oleh = $2,
                        direkomendasikan_pada = now() WHERE id = $1",
                id,
                pengguna.id
            )
            .execute(&mut *tx)
            .await?;
            catat_paket(
                &mut tx,
                &konteks,
                pengguna.id,
                PerpindahanPaket {
                    id,
                    dari: Some("diajukan"),
                    ke: "direkomendasikan",
                    aksi_riwayat: "rekomendasikan",
                    aksi_audit: "rekomendasikan_paket_gate",
                    peran: Some(Peran::WrAkademik),
                    alasan: None,
                    nilai_baru: json!({ "status": "direkomendasikan" }),
                },
            )
            .await?;
        }
        AksiPaket::Kembalikan => {
            // Pemiliknya mengikuti tahap: WR Akademik saat diajukan, penetap saat direkomendasikan.
            let peran_wajib = match paket.status.as_str() {
                "diajukan" => Peran::WrAkademik,
                "direkomendasikan" => paket.peran_penetap.ok_or(GalatApi::Internal)?,
                lain => return Err(salah_urutan("dikembalikan", lain)),
            };
            if !punya_peran(&pengguna, peran_wajib) {
                return Err(GalatApi::Dilarang(format!(
                    "Pada tahap ini paket gate hanya dapat dikembalikan oleh {}.",
                    peran_wajib.label()
                )));
            }
            let alasan = teks_wajib(b.alasan.as_deref(), "Alasan pengembalian")?;
            sqlx::query!(
                "UPDATE paket_gate SET status = 'dikembalikan', dikembalikan_oleh = $2, dikembalikan_pada = now(),
                        alasan_pengembalian = $3 WHERE id = $1",
                id,
                pengguna.id,
                alasan
            )
            .execute(&mut *tx)
            .await?;
            let dari = paket.status.clone();
            catat_paket(
                &mut tx,
                &konteks,
                pengguna.id,
                PerpindahanPaket {
                    id,
                    dari: Some(&dari),
                    ke: "dikembalikan",
                    aksi_riwayat: "kembalikan",
                    aksi_audit: "kembalikan_paket_gate",
                    peran: Some(peran_wajib),
                    alasan: Some(&alasan),
                    nilai_baru: json!({ "status": "dikembalikan" }),
                },
            )
            .await?;
        }
        AksiPaket::Tetapkan => {
            tetapkan(
                &mut tx,
                &konteks,
                &pengguna,
                id,
                &paket,
                b.coret.unwrap_or_default(),
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

fn salah_urutan(tujuan: &str, status: &str) -> GalatApi {
    GalatApi::UrutanTidakSah(format!(
        "Paket gate berstatus \"{status}\" tidak dapat menjadi \"{tujuan}\". Muat ulang paket untuk melihat langkah yang tersedia."
    ))
}

async fn tetapkan(
    tx: &mut sqlx::PgConnection,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    id: Uuid,
    paket: &PaketKunci,
    coret: Vec<BerkasCoret>,
) -> Result<(), GalatApi> {
    let penetap = paket.peran_penetap;
    // Rektor menetapkan setelah rekomendasi; WR Akademik sebagai penetap langsung dari diajukan.
    let tahap_sah = matches!(
        (paket.status.as_str(), penetap),
        ("direkomendasikan", Some(Peran::Rektor)) | ("diajukan", Some(Peran::WrAkademik))
    );
    if !tahap_sah {
        return Err(salah_urutan("ditetapkan", &paket.status));
    }
    let peran = penetap.ok_or(GalatApi::Internal)?;
    if !punya_peran(pengguna, peran) {
        return Err(GalatApi::Dilarang(format!(
            "Paket gate ini hanya dapat ditetapkan oleh {}, sesuai konfigurasi penetap gate.",
            peran.label()
        )));
    }
    // Satu orang tidak boleh menyusun atau meninjau lalu memutuskan paket yang sama.
    let terlibat = [
        Some(paket.disusun_oleh),
        paket.diajukan_oleh,
        paket.direkomendasikan_oleh,
    ];
    if terlibat.contains(&Some(pengguna.id)) {
        return Err(GalatApi::Dilarang(
            "Anda terlibat dalam menyusun, mengajukan, atau merekomendasikan paket ini, sehingga tidak dapat menetapkannya. Penetapan harus dilakukan orang lain yang berwenang.".into(),
        ));
    }

    // Kunci semua berkas paket (urutan id) lalu nilai ulang kriteria: data bisa berubah sejak paket disusun.
    let isi: Vec<Uuid> = sqlx::query_scalar!(
        "SELECT berkas_id FROM paket_gate_berkas WHERE paket_id = $1 ORDER BY berkas_id",
        id
    )
    .fetch_all(&mut *tx)
    .await?;
    for (i, c) in coret.iter().enumerate() {
        if !isi.contains(&c.berkas_id) {
            return Err(GalatApi::DataTidakValid(
                "Ada nama pada daftar coret yang tidak ada di paket ini. Muat ulang paket lalu pilih nama dari isinya.".into(),
            ));
        }
        if coret[..i].iter().any(|x| x.berkas_id == c.berkas_id) {
            return Err(GalatApi::DataTidakValid(
                "Satu nama hanya boleh dicoret sekali. Hapus yang ganda lalu kirim lagi.".into(),
            ));
        }
    }
    let alasan_coret: Vec<(Uuid, String)> = coret
        .iter()
        .map(|c| {
            Ok((
                c.berkas_id,
                teks_wajib(Some(&c.alasan), "Alasan pencoretan")?,
            ))
        })
        .collect::<Result<_, GalatApi>>()?;

    let nilai = kriteria::nilai_ulang(&mut *tx, paket.jenis, paket.periode_id, &isi, id).await?;
    let tak_layak: Vec<String> = nilai
        .iter()
        .filter(|n| !n.layak() && !alasan_coret.iter().any(|(b, _)| *b == n.berkas_id))
        .map(|n| format!("{}: {}", n.mahasiswa, n.alasan.join("; ")))
        .collect();
    if !tak_layak.is_empty() {
        return Err(GalatApi::DataTidakValid(format!(
            "{} berkas dalam paket tidak lagi memenuhi kriteria gate, sehingga paket belum dapat ditetapkan. {}. Coret nama tersebut dengan alasan, atau kembalikan paket ke Biro Immersion.",
            tak_layak.len(),
            tak_layak.join(" | ")
        )));
    }

    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(KUNCI_NOMOR_SK)
        .execute(&mut *tx)
        .await?;
    let nomor_sk = nomor_sk_berikut(&mut *tx, paket.jenis).await?;
    for (berkas_id, alasan) in &alasan_coret {
        sqlx::query!(
            "UPDATE paket_gate_berkas SET dicoret = true, alasan_coret = $3 WHERE paket_id = $1 AND berkas_id = $2",
            id,
            berkas_id,
            alasan
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE paket_gate SET status = 'ditetapkan', nomor_sk = $2, ditetapkan_oleh = $3, ditetapkan_pada = now()
         WHERE id = $1",
        id,
        nomor_sk,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;

    // Perpindahan status massal lewat mesin status (satu pintu), dalam transaksi yang sama.
    let (aksi_lolos, aksi_coret) = match paket.jenis {
        JenisGate::Eligibility => (Aksi::TetapkanGate, Some(Aksi::CoretGate)),
        // Berkas Placement yang dicoret tetap di Tahap 4 dan masuk paket susulan: tanpa perpindahan status.
        JenisGate::Placement => (Aksi::TetapkanGate, None),
    };
    let mut dipindahkan = 0_i64;
    let mut dicoret = 0_i64;
    for berkas_id in &isi {
        let pemicu = Pemicu::Gate { pengguna, peran };
        match alasan_coret.iter().find(|(b, _)| b == berkas_id) {
            None => {
                workflow::jalankan_aksi_dalam(
                    &mut *tx, konteks, pemicu, *berkas_id, aksi_lolos, None,
                )
                .await?;
                dipindahkan += 1;
            }
            Some((_, alasan)) => {
                if let Some(aksi) = aksi_coret {
                    workflow::jalankan_aksi_dalam(
                        &mut *tx,
                        konteks,
                        pemicu,
                        *berkas_id,
                        aksi,
                        Some(alasan),
                    )
                    .await?;
                }
                dicoret += 1;
            }
        }
    }

    let dari = paket.status.clone();
    catat_paket(
        &mut *tx,
        konteks,
        pengguna.id,
        PerpindahanPaket {
            id,
            dari: Some(&dari),
            ke: "ditetapkan",
            aksi_riwayat: "tetapkan",
            aksi_audit: "tetapkan_paket_gate",
            peran: Some(peran),
            alasan: None,
            nilai_baru: json!({
                "status": "ditetapkan",
                "nomor_sk": nomor_sk,
                "dipindahkan": dipindahkan,
                "dicoret": dicoret,
            }),
        },
    )
    .await?;
    Ok(())
}

/// Dekan memberi catatan pada paket yang memuat berkas fakultasnya. Hanya catatan, bukan persetujuan: tidak ada
/// perpindahan status. Dapat diberikan saat paket diajukan atau direkomendasikan.
#[utoipa::path(post, path = "/api/gate/paket/{id}/catatan", operation_id = "gate_catatan_dekan",
    params(("id" = Uuid, Path, description = "ID paket")), request_body = BodyCatatanDekan, responses(
    (status = 200, body = DetailPaket),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Dekan, atau paket tidak memuat berkas fakultas Anda"),
    (status = 404, body = crate::error::BodyGalat, description = "Paket tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Paket belum diajukan atau sudah diputuskan"),
    (status = 422, body = crate::error::BodyGalat, description = "Catatan kosong atau terlalu panjang"),
))]
pub async fn catatan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyCatatanDekan>,
) -> Result<Json<DetailPaket>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::Dekan])?;
    let fakultas = fakultas_dibatasi(&pengguna).unwrap_or_default();
    let isi = teks_wajib(Some(&b.isi), "Catatan")?;

    let mut tx = status.db.begin().await?;
    let st = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM paket_gate WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Paket gate tidak ditemukan. Periksa kembali nomor paketnya.".into(),
        )
    })?;
    if st != "diajukan" && st != "direkomendasikan" {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Catatan Dekan hanya dapat diberikan pada paket yang sudah diajukan dan belum diputuskan; paket ini berstatus \"{st}\"."
        )));
    }
    let milik: Option<String> = sqlx::query_scalar!(
        r#"SELECT pr.fakultas FROM paket_gate_berkas pb
           JOIN berkas_immersion b ON b.id = pb.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE pb.paket_id = $1 AND pr.fakultas = ANY($2)
           ORDER BY pr.fakultas LIMIT 1"#,
        id,
        &fakultas
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(fak) = milik else {
        return Err(GalatApi::Dilarang(
            "Paket ini tidak memuat berkas dari fakultas Anda, sehingga Anda tidak dapat memberi catatan.".into(),
        ));
    };
    sqlx::query!(
        "INSERT INTO catatan_dekan (paket_id, fakultas, isi, dibuat_oleh) VALUES ($1, $2, $3, $4)",
        id,
        fak,
        isi,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "catatan_dekan_paket_gate",
            entitas: "paket_gate",
            entitas_id: Some(id),
            peran: Some(Peran::Dekan),
            nilai_lama: None,
            nilai_baru: Some(json!({ "fakultas": fak })),
            alasan: Some(&isi),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}
