//! Penyusunan dan pembacaan paket gate. Paket disusun otomatis dari kriteria (`kriteria.rs`): berkas yang tidak
//! memenuhi kriteria tidak pernah masuk paket dan dilaporkan beserta alasannya. Penyusun hanya memilih jenis gate
//! dan periode; daftar nama tidak diketik.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::{IntoParams, ToSchema};

use super::{kriteria, JenisGate};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
};

pub(super) const PERAN_BIRO: &[Peran] = &[Peran::StafBiroImmersion, Peran::KepalaBiroImmersion];
pub(super) const PERAN_LIHAT: &[Peran] = &[
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
    Peran::Dekan,
    Peran::WrAkademik,
    Peran::Rektor,
];
const MAKS_CATATAN: usize = 1000;
const MAKS_PAKET: i64 = 100;

#[derive(Serialize, ToSchema)]
pub struct RingkasanPaket {
    pub id: Uuid,
    pub jenis: JenisGate,
    pub periode_id: Uuid,
    pub periode: String,
    /// Paket susulan: berkas yang belum siap saat paket utama diputuskan.
    pub susulan: bool,
    /// `disusun`, `diajukan`, `direkomendasikan`, `ditetapkan`, atau `dikembalikan`.
    pub status: String,
    pub nomor_sk: Option<String>,
    pub catatan_biro: Option<String>,
    /// Peran yang berwenang menetapkan; dibekukan saat paket diajukan (kosong sebelum itu).
    pub peran_penetap: Option<String>,
    pub disusun_oleh: String,
    pub disusun_pada: String,
    pub jumlah_berkas: i64,
}

#[derive(Serialize, ToSchema)]
pub struct BerkasPaket {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub fakultas: String,
    /// Status berkas saat paket disusun.
    pub status_saat_disusun: String,
    /// Status berkas sekarang (berubah setelah paket ditetapkan).
    pub status_kini: String,
    pub dicoret: bool,
    pub alasan_coret: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CatatanDekanDto {
    pub fakultas: String,
    pub isi: String,
    pub dibuat_oleh: String,
    pub dibuat_pada: String,
}

#[derive(Serialize, ToSchema)]
pub struct DetailPaket {
    #[serde(flatten)]
    pub ringkasan: RingkasanPaket,
    pub berkas: Vec<BerkasPaket>,
    pub catatan_dekan: Vec<CatatanDekanDto>,
    /// Butir isi paket yang datanya belum ada di aplikasi; tidak dinilai.
    pub belum_tersedia: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct BerkasTidakLayak {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub status: String,
    /// Semua alasan berkas ini belum dapat masuk paket.
    pub alasan: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilSusun {
    pub paket: DetailPaket,
    pub tidak_layak: Vec<BerkasTidakLayak>,
}

#[derive(Serialize, ToSchema)]
pub struct DaftarPaket {
    pub paket: Vec<RingkasanPaket>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyPaketBaru {
    pub jenis: JenisGate,
    pub periode_id: Uuid,
    /// Paket susulan hanya dapat disusun setelah paket utama jenis gate dan periode yang sama ditetapkan.
    #[serde(default)]
    pub susulan: bool,
    /// Catatan Biro untuk pimpinan, opsional.
    pub catatan: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterPaket {
    pub periode_id: Option<Uuid>,
    pub jenis: Option<JenisGate>,
}

/// Satu perpindahan status paket, untuk riwayat_status dan jejak_audit.
pub(super) struct PerpindahanPaket<'a> {
    pub id: Uuid,
    pub dari: Option<&'a str>,
    pub ke: &'a str,
    pub aksi_riwayat: &'a str,
    pub aksi_audit: &'a str,
    pub peran: Option<Peran>,
    pub alasan: Option<&'a str>,
    pub nilai_baru: serde_json::Value,
}

/// Menulis riwayat_status dan jejak_audit, di transaksi yang sama dengan perubahan paketnya.
pub(super) async fn catat_paket(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pelaku: Uuid,
    p: PerpindahanPaket<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('paket_gate', $1, $2, $3, $4, $5, $6::text::peran, $7)",
        p.id,
        p.dari,
        p.ke,
        p.aksi_riwayat,
        pelaku,
        p.peran.map(Peran::sebagai_str),
        p.alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: p.aksi_audit,
            entitas: "paket_gate",
            entitas_id: Some(p.id),
            peran: p.peran,
            nilai_lama: p.dari.map(|d| json!({ "status": d })),
            nilai_baru: Some(p.nilai_baru),
            alasan: p.alasan,
        },
    )
    .await
}

/// Fakultas Dekan pengguna ini; `None` berarti pengguna melihat semua fakultas (peran tingkat universitas).
pub(super) fn fakultas_dibatasi(pengguna: &Pengguna) -> Option<Vec<String>> {
    let semua = pengguna.peran.iter().any(|p| {
        matches!(
            p.peran,
            Peran::StafBiroImmersion
                | Peran::KepalaBiroImmersion
                | Peran::WrAkademik
                | Peran::Rektor
        )
    });
    if semua {
        return None;
    }
    Some(
        pengguna
            .peran
            .iter()
            .filter_map(|p| match (&p.peran, &p.cakupan) {
                (Peran::Dekan, Cakupan::Fakultas(f)) => Some(f.clone()),
                _ => None,
            })
            .collect(),
    )
}

async fn muat_ringkasan(
    db: &PgPool,
    id: Option<Uuid>,
    periode_id: Option<Uuid>,
    jenis: Option<JenisGate>,
) -> Result<Vec<RingkasanPaket>, GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT pk.id, pk.jenis::text AS "jenis!", pk.periode_id, pe.nama AS periode, pk.susulan,
                  pk.status::text AS "status!", pk.nomor_sk, pk.catatan_biro, pk.peran_penetap::text AS "peran_penetap?",
                  u.nama AS disusun_oleh,
                  to_char(pk.disusun_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "disusun_pada!",
                  (SELECT count(*) FROM paket_gate_berkas x WHERE x.paket_id = pk.id) AS "jumlah_berkas!"
           FROM paket_gate pk
           JOIN periode pe ON pe.id = pk.periode_id
           JOIN pengguna u ON u.id = pk.disusun_oleh
           WHERE ($1::uuid IS NULL OR pk.id = $1)
             AND ($2::uuid IS NULL OR pk.periode_id = $2)
             AND ($3::text IS NULL OR pk.jenis::text = $3)
           ORDER BY pk.disusun_pada DESC, pk.id
           LIMIT $4"#,
        id,
        periode_id,
        jenis.map(JenisGate::sebagai_str),
        MAKS_PAKET
    )
    .fetch_all(db)
    .await?;
    Ok(baris
        .into_iter()
        .filter_map(|r| {
            Some(RingkasanPaket {
                id: r.id,
                jenis: JenisGate::dari_str(&r.jenis)?,
                periode_id: r.periode_id,
                periode: r.periode,
                susulan: r.susulan,
                status: r.status,
                nomor_sk: r.nomor_sk,
                catatan_biro: r.catatan_biro,
                peran_penetap: r.peran_penetap,
                disusun_oleh: r.disusun_oleh,
                disusun_pada: r.disusun_pada,
                jumlah_berkas: r.jumlah_berkas,
            })
        })
        .collect())
}

pub(super) async fn muat_detail(
    db: &PgPool,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<DetailPaket, GalatApi> {
    let ringkasan = muat_ringkasan(db, Some(id), None, None)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| {
            GalatApi::TidakDitemukan(
                "Paket gate tidak ditemukan. Periksa kembali nomor paketnya.".into(),
            )
        })?;
    let batas = fakultas_dibatasi(pengguna);
    let semua = batas.is_none();
    let fakultas = batas.unwrap_or_default();

    let berkas = sqlx::query!(
        r#"SELECT b.id AS berkas_id, m.nama AS mahasiswa, m.nim, pr.nama AS prodi, pr.fakultas,
                  pb.status_saat_disusun::text AS "status_saat_disusun!", b.status::text AS "status_kini!",
                  pb.dicoret, pb.alasan_coret
           FROM paket_gate_berkas pb
           JOIN berkas_immersion b ON b.id = pb.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE pb.paket_id = $1 AND ($2 OR pr.fakultas = ANY($3))
           ORDER BY m.nama, b.id"#,
        id,
        semua,
        &fakultas
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| BerkasPaket {
        berkas_id: r.berkas_id,
        mahasiswa: r.mahasiswa,
        nim: r.nim,
        prodi: r.prodi,
        fakultas: r.fakultas,
        status_saat_disusun: r.status_saat_disusun,
        status_kini: r.status_kini,
        dicoret: r.dicoret,
        alasan_coret: r.alasan_coret,
    })
    .collect();

    let catatan_dekan = sqlx::query!(
        r#"SELECT c.fakultas, c.isi, u.nama AS dibuat_oleh,
                  to_char(c.dibuat_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuat_pada!"
           FROM catatan_dekan c JOIN pengguna u ON u.id = c.dibuat_oleh
           WHERE c.paket_id = $1 AND ($2 OR c.fakultas = ANY($3))
           ORDER BY c.dibuat_pada, c.id"#,
        id,
        semua,
        &fakultas
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| CatatanDekanDto {
        fakultas: r.fakultas,
        isi: r.isi,
        dibuat_oleh: r.dibuat_oleh,
        dibuat_pada: r.dibuat_pada,
    })
    .collect();

    Ok(DetailPaket {
        belum_tersedia: kriteria::butir_belum_tersedia(ringkasan.jenis),
        ringkasan,
        berkas,
        catatan_dekan,
    })
}

/// Daftar paket gate, terbaru lebih dulu. Staf dan Kepala Biro, Dekan, WR Akademik, dan Rektor.
#[utoipa::path(get, path = "/api/gate/paket", operation_id = "gate_daftar_paket",
    params(ParameterPaket), responses(
    (status = 200, body = DaftarPaket),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterPaket>,
) -> Result<Json<DaftarPaket>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    Ok(Json(DaftarPaket {
        paket: muat_ringkasan(&status.db, None, q.periode_id, q.jenis).await?,
    }))
}

/// Rincian satu paket: berkas di dalamnya, catatan Dekan, dan butir yang belum tersedia. Dekan hanya melihat berkas
/// dan catatan fakultasnya.
#[utoipa::path(get, path = "/api/gate/paket/{id}", operation_id = "gate_detail_paket",
    params(("id" = Uuid, Path, description = "ID paket")), responses(
    (status = 200, body = DetailPaket),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Paket tidak ada"),
))]
pub async fn detail(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailPaket>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    Ok(Json(muat_detail(&status.db, &pengguna, id).await?))
}

/// Biro menekan "Ajukan Paket Gate" langkah pertama: paket disusun otomatis dari berkas periode yang memenuhi
/// kriteria gate. Berkas yang tidak memenuhi kriteria tidak masuk dan dilaporkan beserta alasannya. Paket utama
/// hanya satu per jenis gate dan periode; berkas yang belum siap menunggu paket susulan. Hanya Staf dan Kepala Biro.
#[utoipa::path(post, path = "/api/gate/paket", operation_id = "gate_susun_paket",
    request_body = BodyPaketBaru, responses(
    (status = 200, body = HasilSusun),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak"),
    (status = 404, body = crate::error::BodyGalat, description = "Periode tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Paket utama sudah ada, atau susulan sebelum paket utama ditetapkan"),
    (status = 422, body = crate::error::BodyGalat, description = "Tidak ada berkas yang memenuhi kriteria"),
))]
pub async fn susun(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyPaketBaru>,
) -> Result<Json<HasilSusun>, GalatApi> {
    wajib_peran(&pengguna, PERAN_BIRO)?;
    let peran = peran_pemakai(&pengguna, PERAN_BIRO);
    let catatan = b
        .catatan
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if catatan.is_some_and(|c| c.chars().count() > MAKS_CATATAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Catatan paling banyak {MAKS_CATATAN} karakter. Ringkas catatan lalu kirim lagi."
        )));
    }

    let mut tx = status.db.begin().await?;
    // Mengunci periode: penyusunan paket untuk periode yang sama berjalan satu per satu, sehingga pemeriksaan
    // "paket utama sudah ada" tidak terkecoh oleh penyusunan bersamaan.
    let periode = sqlx::query_scalar!(
        "SELECT nama FROM periode WHERE id = $1 FOR UPDATE",
        b.periode_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Periode tidak ditemukan. Pilih periode dari daftar periode.".into(),
        )
    })?;

    let utama = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM paket_gate
           WHERE jenis::text = $1 AND periode_id = $2 AND NOT susulan AND status <> 'dikembalikan'"#,
        b.jenis.sebagai_str(),
        b.periode_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    match (b.susulan, utama.as_deref()) {
        (false, Some(s)) => {
            return Err(GalatApi::Konflik(format!(
                "Paket utama untuk gate dan periode ini sudah ada (status {s}). Berkas yang belum siap diajukan lewat paket susulan setelah paket utama ditetapkan."
            )))
        }
        (true, None) => {
            return Err(GalatApi::Konflik(
                "Paket susulan hanya dapat disusun setelah paket utama untuk gate dan periode ini ditetapkan. Susun paket utama lebih dulu.".into(),
            ))
        }
        (true, Some(s)) if s != "ditetapkan" => {
            return Err(GalatApi::Konflik(format!(
                "Paket utama masih berstatus {s}. Paket susulan baru dapat disusun setelah paket utama ditetapkan."
            )))
        }
        _ => {}
    }

    let nilai = kriteria::nilai_periode(&mut tx, b.jenis, b.periode_id).await?;
    let (layak, tidak_layak): (Vec<_>, Vec<_>) = nilai.into_iter().partition(|n| n.layak());
    if layak.is_empty() {
        let contoh: Vec<String> = tidak_layak
            .iter()
            .take(5)
            .map(|n| format!("{}: {}", n.mahasiswa, n.alasan.join("; ")))
            .collect();
        return Err(GalatApi::DataTidakValid(if contoh.is_empty() {
            format!(
                "Belum ada berkas di periode {periode} yang dapat masuk paket. Paket hanya dapat disusun bila ada berkas yang memenuhi kriteria gate."
            )
        } else {
            format!(
                "Belum ada berkas yang memenuhi kriteria gate ({} berkas belum memenuhi). Contoh: {}. Selesaikan langkah yang kurang, lalu susun paket lagi.",
                tidak_layak.len(),
                contoh.join(" | ")
            )
        }));
    }

    let paket_id: Uuid = sqlx::query_scalar!(
        "INSERT INTO paket_gate (jenis, periode_id, susulan, catatan_biro, disusun_oleh)
         VALUES ($1::text::jenis_gate, $2, $3, $4, $5) RETURNING id",
        b.jenis.sebagai_str(),
        b.periode_id,
        b.susulan,
        catatan,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await?;
    for n in &layak {
        sqlx::query!(
            "INSERT INTO paket_gate_berkas (paket_id, berkas_id, periode_id, status_saat_disusun)
             VALUES ($1, $2, $3, $4::text::status_berkas)",
            paket_id,
            n.berkas_id,
            b.periode_id,
            n.status
        )
        .execute(&mut *tx)
        .await?;
    }
    catat_paket(
        &mut tx,
        &konteks,
        pengguna.id,
        PerpindahanPaket {
            id: paket_id,
            dari: None,
            ke: "disusun",
            aksi_riwayat: "susun",
            aksi_audit: "susun_paket_gate",
            peran,
            alasan: None,
            nilai_baru: json!({
                "jenis": b.jenis.sebagai_str(),
                "periode_id": b.periode_id,
                "susulan": b.susulan,
                "jumlah_berkas": layak.len(),
                "jumlah_tidak_layak": tidak_layak.len(),
            }),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(HasilSusun {
        paket: muat_detail(&status.db, &pengguna, paket_id).await?,
        tidak_layak: tidak_layak
            .into_iter()
            .map(|n| BerkasTidakLayak {
                berkas_id: n.berkas_id,
                mahasiswa: n.mahasiswa,
                nim: n.nim,
                status: n.status,
                alasan: n.alasan,
            })
            .collect(),
    }))
}
