//! Kasus (M7): tiket masalah selama pelaksanaan. Satu kasus punya SATU penanggung jawab yang ditetapkan saat triase
//! menurut jenisnya (RACI baris 6: akademik = Kaprodi, nonakademik = Biro Kemahasiswaan, mitra = Biro Kerja Sama).
//! Eskalasi hanya menaikkan tingkat: kasusnya tetap satu dan penanggung jawabnya tidak berpindah.
//!
//! Alur: Dibuka -> Ditriase (Staf Biro menetapkan jenis dan penanggung jawab) -> Ditangani (penanggung jawab merespons)
//! -> Selesai (Staf Biro mencatat tindakan) -> Ditutup (penanggung jawab). Staf Biro berperan R (mengerjakan) dan
//! penanggung jawab berperan A (memutuskan), sesuai RACI. Penanggung jawab juga satu-satunya yang memindahkan tempat
//! magang (`pindah_tempat`), yang menutup kasus di transaksi yang sama. Frontend hanya mengirim AKSI, bukan status.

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
    auth::{
        cakupan::{peran_boleh_lihat_berkas, ObjekBerkas},
        muat_objek_berkas, peran_pemakai, wajib_peran, Pengguna, Peran,
    },
    error::{BodyGalat, GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::matching::pindah::pindah_tempat_dalam,
    workflow::{self, Aksi, Pemicu},
};

pub const MAKS_JUDUL: usize = 120;
pub const MAKS_TEKS: usize = 2000;

/// Peran yang boleh membuka kasus ("siapa pun yang terlibat"); cakupan per berkas tetap diperiksa.
const PERAN_PEMBUKA: &[Peran] = &[
    Peran::Mahasiswa,
    Peran::DosenPembimbing,
    Peran::MentorMitra,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];
/// Status berkas tempat kasus boleh dibuka (tahap penempatan sampai pelaksanaan).
const STATUS_BERKAS_KASUS: &[&str] = &["ditempatkan", "la_lengkap", "berjalan", "intervensi"];
/// Status berkas tempat penempatan masih bisa dipindahkan (sama dengan transisi `pindah_tempat`).
const STATUS_BERKAS_PINDAH: &[&str] = &["ditempatkan", "la_lengkap", "intervensi"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisKasus {
    Akademik,
    Nonakademik,
    Mitra,
}

impl JenisKasus {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::Akademik => "akademik",
            Self::Nonakademik => "nonakademik",
            Self::Mitra => "mitra",
        }
    }

    fn dari_str(s: &str) -> Option<Self> {
        match s {
            "akademik" => Some(Self::Akademik),
            "nonakademik" => Some(Self::Nonakademik),
            "mitra" => Some(Self::Mitra),
            _ => None,
        }
    }

    /// Peran penanggung jawab menurut RACI.
    pub fn peran_penanggung_jawab(self) -> Peran {
        match self {
            Self::Akademik => Peran::Kaprodi,
            Self::Nonakademik => Peran::BiroKemahasiswaan,
            Self::Mitra => Peran::BiroKerjaSama,
        }
    }

    /// Nilai `transisi_berkas.kondisi` untuk aksi yang pemiliknya mengikuti jenis kasus.
    fn kondisi(self) -> &'static str {
        match self {
            Self::Akademik => "kasus_akademik",
            Self::Nonakademik => "kasus_nonakademik",
            Self::Mitra => "kasus_mitra",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiKasus {
    /// Staf Biro menetapkan jenis dan penanggung jawab (dari `dibuka`).
    Triase,
    /// Penanggung jawab merespons (dari `ditriase`).
    Tangani,
    /// Staf Biro mencatat tindakan yang sudah dilakukan (dari `ditangani`).
    Selesaikan,
    /// Penanggung jawab menutup kasus (dari `selesai`).
    Tutup,
    /// Penanggung jawab menutup penempatan lama dan mengembalikan berkas ke Matching; kasus ikut ditutup.
    PindahTempat,
    /// Menaikkan tingkat satu kali; kasus dan penanggung jawabnya tetap.
    Eskalasi,
}

impl AksiKasus {
    fn nama(self) -> &'static str {
        match self {
            Self::Triase => "triase",
            Self::Tangani => "tangani",
            Self::Selesaikan => "selesaikan",
            Self::Tutup => "tutup",
            Self::PindahTempat => "pindah_tempat",
            Self::Eskalasi => "eskalasi",
        }
    }

    const SEMUA: [Self; 6] = [
        Self::Triase,
        Self::Tangani,
        Self::Selesaikan,
        Self::Tutup,
        Self::PindahTempat,
        Self::Eskalasi,
    ];
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Orang {
    pub id: Uuid,
    pub nama: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RiwayatKasus {
    pub aksi: String,
    pub dari: Option<String>,
    pub ke: String,
    pub pelaku: Option<String>,
    pub alasan: Option<String>,
    /// UTC, ISO 8601.
    pub waktu: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KasusDto {
    pub id: Uuid,
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub jenis: JenisKasus,
    /// 1 atau 2 (eskalasi).
    pub tingkat: i16,
    /// `dibuka`, `ditriase`, `ditangani`, `selesai`, atau `ditutup`.
    pub status: String,
    pub judul: String,
    pub uraian: String,
    pub dibuka_oleh: Option<String>,
    /// UTC, ISO 8601.
    pub dibuka_pada: String,
    pub penanggung_jawab: Option<Orang>,
    /// Kasus ini yang memindahkan berkas ke Intervensi.
    pub membuka_intervensi: bool,
    pub tindakan: Option<String>,
    pub status_sejak: String,
    /// Status berkas saat ini (mis. `berjalan`, `intervensi`).
    pub status_berkas: String,
    /// Aksi yang boleh Anda lakukan sekarang.
    pub aksi_tersedia: Vec<AksiKasus>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DetailKasus {
    #[serde(flatten)]
    pub kasus: KasusDto,
    pub riwayat: Vec<RiwayatKasus>,
}

struct BarisKasus {
    id: Uuid,
    berkas_id: Uuid,
    mahasiswa: String,
    nim: String,
    jenis: String,
    tingkat: i16,
    status: String,
    judul: String,
    uraian: String,
    dibuka_oleh: Option<Uuid>,
    dibuka_oleh_nama: Option<String>,
    dibuka_pada: String,
    penanggung_jawab_id: Option<Uuid>,
    penanggung_jawab_nama: Option<String>,
    membuka_intervensi: bool,
    tindakan: Option<String>,
    status_sejak: String,
    status_berkas: String,
}

impl BarisKasus {
    fn jenis(&self) -> JenisKasus {
        JenisKasus::dari_str(&self.jenis).unwrap_or(JenisKasus::Akademik)
    }

    fn penanggung_jawab(&self, pengguna: &Pengguna) -> bool {
        self.penanggung_jawab_id == Some(pengguna.id)
    }

    fn ke_dto(self, pengguna: &Pengguna) -> KasusDto {
        let aksi_tersedia = AksiKasus::SEMUA
            .into_iter()
            .filter(|a| peran_sah(*a, pengguna, &self) && status_sah(*a, &self))
            .collect();
        KasusDto {
            id: self.id,
            berkas_id: self.berkas_id,
            mahasiswa: self.mahasiswa.clone(),
            nim: self.nim.clone(),
            jenis: self.jenis(),
            tingkat: self.tingkat,
            status: self.status.clone(),
            judul: self.judul.clone(),
            uraian: self.uraian.clone(),
            dibuka_oleh: self.dibuka_oleh_nama.clone(),
            dibuka_pada: self.dibuka_pada.clone(),
            penanggung_jawab: self
                .penanggung_jawab_id
                .zip(self.penanggung_jawab_nama.clone())
                .map(|(id, nama)| Orang { id, nama }),
            membuka_intervensi: self.membuka_intervensi,
            tindakan: self.tindakan.clone(),
            status_sejak: self.status_sejak.clone(),
            status_berkas: self.status_berkas.clone(),
            aksi_tersedia,
        }
    }
}

/// Apakah peran/identitas pelaku sesuai untuk aksi ini (dasar 403).
fn peran_sah(aksi: AksiKasus, pengguna: &Pengguna, k: &BarisKasus) -> bool {
    match aksi {
        AksiKasus::Triase | AksiKasus::Selesaikan => pengguna.punya_peran(Peran::StafBiroImmersion),
        AksiKasus::Tangani | AksiKasus::Tutup | AksiKasus::PindahTempat => {
            k.penanggung_jawab(pengguna)
        }
        AksiKasus::Eskalasi => {
            pengguna.punya_peran(Peran::StafBiroImmersion) || k.penanggung_jawab(pengguna)
        }
    }
}

/// Apakah status kasus dan berkas mengizinkan aksi ini (dasar 409).
fn status_sah(aksi: AksiKasus, k: &BarisKasus) -> bool {
    match aksi {
        AksiKasus::Triase => k.status == "dibuka",
        AksiKasus::Tangani => k.status == "ditriase",
        AksiKasus::Selesaikan => k.status == "ditangani",
        AksiKasus::Tutup => k.status == "selesai",
        AksiKasus::PindahTempat => {
            matches!(k.status.as_str(), "ditangani" | "selesai")
                && STATUS_BERKAS_PINDAH.contains(&k.status_berkas.as_str())
        }
        AksiKasus::Eskalasi => {
            k.tingkat == 1 && matches!(k.status.as_str(), "dibuka" | "ditriase" | "ditangani")
        }
    }
}

async fn muat_kasus(
    koneksi: &mut PgConnection,
    id: Uuid,
    kunci: bool,
) -> Result<Option<BarisKasus>, sqlx::Error> {
    if kunci {
        sqlx::query_as!(
            BarisKasus,
            r#"SELECT k.id, k.berkas_id, m.nama AS mahasiswa, m.nim, k.jenis::text AS "jenis!",
                      k.tingkat, k.status::text AS "status!", k.judul, k.uraian, k.dibuka_oleh,
                      po.nama AS "dibuka_oleh_nama?",
                      to_char(k.dibuka_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuka_pada!",
                      k.penanggung_jawab_id, pj.nama AS "penanggung_jawab_nama?",
                      k.membuka_intervensi, k.tindakan,
                      to_char(k.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                      b.status::text AS "status_berkas!"
               FROM kasus k
               JOIN berkas_immersion b ON b.id = k.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN pengguna po ON po.id = k.dibuka_oleh
               LEFT JOIN pengguna pj ON pj.id = k.penanggung_jawab_id
               WHERE k.id = $1
               FOR UPDATE OF k"#,
            id
        )
        .fetch_optional(koneksi)
        .await
    } else {
        sqlx::query_as!(
            BarisKasus,
            r#"SELECT k.id, k.berkas_id, m.nama AS mahasiswa, m.nim, k.jenis::text AS "jenis!",
                      k.tingkat, k.status::text AS "status!", k.judul, k.uraian, k.dibuka_oleh,
                      po.nama AS "dibuka_oleh_nama?",
                      to_char(k.dibuka_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuka_pada!",
                      k.penanggung_jawab_id, pj.nama AS "penanggung_jawab_nama?",
                      k.membuka_intervensi, k.tindakan,
                      to_char(k.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                      b.status::text AS "status_berkas!"
               FROM kasus k
               JOIN berkas_immersion b ON b.id = k.berkas_id
               JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
               LEFT JOIN pengguna po ON po.id = k.dibuka_oleh
               LEFT JOIN pengguna pj ON pj.id = k.penanggung_jawab_id
               WHERE k.id = $1"#,
            id
        )
        .fetch_optional(koneksi)
        .await
    }
}

async fn muat_riwayat(
    koneksi: &mut PgConnection,
    id: Uuid,
) -> Result<Vec<RiwayatKasus>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT r.aksi, r.dari_status, r.ke_status, p.nama AS "pelaku?", r.alasan,
                  to_char(r.waktu AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "waktu!"
           FROM riwayat_status r LEFT JOIN pengguna p ON p.id = r.pelaku_id
           WHERE r.entitas = 'kasus' AND r.entitas_id = $1
           ORDER BY r.id"#,
        id
    )
    .fetch_all(koneksi)
    .await?
    .into_iter()
    .map(|r| RiwayatKasus {
        aksi: r.aksi,
        dari: r.dari_status,
        ke: r.ke_status,
        pelaku: r.pelaku,
        alasan: r.alasan,
        waktu: r.waktu,
    })
    .collect())
}

fn tidak_ada() -> GalatApi {
    GalatApi::TidakDitemukan("Kasus tidak ditemukan. Muat ulang daftar kasus.".into())
}

/// Siapa boleh melihat sebuah kasus: Staf dan Kepala Biro, pembuka, penanggung jawab, mahasiswa pemilik berkas, dan
/// Dosen Pembimbing berkas itu. Mentor hanya bila ia pembukanya. Kasus bisa memuat hal pribadi (mis. nonakademik),
/// jadi peran lain, termasuk Kaprodi yang bukan penanggung jawab, tidak ikut melihat.
fn boleh_lihat(pengguna: &Pengguna, k: &BarisKasus, objek: &ObjekBerkas) -> bool {
    pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion)
        || k.dibuka_oleh == Some(pengguna.id)
        || k.penanggung_jawab_id == Some(pengguna.id)
        || objek.mahasiswa_pengguna_id == Some(pengguna.id)
        || objek.dosen_pembimbing_pengguna_id == Some(pengguna.id)
}

pub(crate) fn kunci_unik(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .is_some_and(|d| d.is_unique_violation())
}

/// Satu baris `riwayat_status` untuk entitas modul ini (kasus, kunjungan).
pub(crate) struct CatatRiwayat<'a> {
    pub entitas: &'a str,
    pub id: Uuid,
    pub dari: Option<&'a str>,
    pub ke: &'a str,
    pub aksi: &'a str,
    pub pelaku: Option<Uuid>,
    pub peran: Option<Peran>,
    pub alasan: Option<&'a str>,
}

pub(crate) async fn catat_riwayat(
    tx: &mut PgConnection,
    r: CatatRiwayat<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ($1, $2, $3, $4, $5, $6, $7::text::peran, $8)",
        r.entitas,
        r.id,
        r.dari,
        r.ke,
        r.aksi,
        r.pelaku,
        r.peran.map(Peran::sebagai_str),
        r.alasan
    )
    .execute(tx)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn riwayat(
    tx: &mut PgConnection,
    id: Uuid,
    dari: Option<&str>,
    ke: &str,
    aksi: &str,
    pelaku: Option<Uuid>,
    peran: Option<Peran>,
    alasan: Option<&str>,
) -> Result<(), sqlx::Error> {
    catat_riwayat(
        tx,
        CatatRiwayat {
            entitas: "kasus",
            id,
            dari,
            ke,
            aksi,
            pelaku,
            peran,
            alasan,
        },
    )
    .await
}

pub(crate) async fn notifikasi_peran(
    tx: &mut PgConnection,
    berkas_id: impl Into<Option<Uuid>>,
    jenis: &str,
    peran: Peran,
    pesan: &str,
    tautan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan)
         VALUES ($1, $2, $3::text::peran, $4, $5)",
        jenis,
        berkas_id.into(),
        peran.sebagai_str(),
        pesan,
        tautan
    )
    .execute(tx)
    .await?;
    Ok(())
}

pub(crate) async fn notifikasi_orang(
    tx: &mut PgConnection,
    berkas_id: impl Into<Option<Uuid>>,
    jenis: &str,
    penerima: Uuid,
    pesan: &str,
    tautan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan)
         VALUES ($1, $2, $3, $4, $5)",
        jenis,
        berkas_id.into(),
        penerima,
        pesan,
        tautan
    )
    .execute(tx)
    .await?;
    Ok(())
}

pub(crate) fn teks_wajib(nilai: &str, nama: &str, maks: usize) -> Result<String, GalatApi> {
    let t = nilai.trim();
    if t.is_empty() || t.chars().count() > maks {
        return Err(GalatApi::DataTidakValid(format!(
            "{nama} wajib diisi dan paling banyak {maks} karakter. Tulis singkat dan jelas agar pembacanya paham maksudnya."
        )));
    }
    Ok(t.to_string())
}

// ---------------------------------------------------------------------------------------------------------------
// Buka kasus

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyBukaKasus {
    /// Usulan jenis; Staf Biro dapat mengoreksinya saat triase.
    pub jenis: JenisKasus,
    pub judul: String,
    pub uraian: String,
}

/// Membuka kasus untuk sebuah berkas. Boleh Mahasiswa pemilik, Dosen Pembimbing, Mentor Mitra, Staf Biro, dan Kepala
/// Biro yang mencakup berkas itu. Satu berkas hanya punya satu kasus berjalan per jenis.
#[utoipa::path(post, path = "/api/monitoring/berkas/{id}/kasus", operation_id = "monitoring_buka_kasus",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyBukaKasus, responses(
    (status = 201, body = DetailKasus),
    (status = 403, body = BodyGalat, description = "Peran atau cakupan tidak sesuai"),
    (status = 404, body = BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = BodyGalat, description = "Berkas belum/sudah tidak dalam pelaksanaan, atau kasus sejenis masih berjalan"),
    (status = 422, body = BodyGalat, description = "Judul atau uraian belum diisi"),
))]
pub async fn buka(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(berkas_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyBukaKasus>,
) -> Result<(axum::http::StatusCode, Json<DetailKasus>), GalatApi> {
    let mut tx = status.db.begin().await?;
    let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;
    wajib_peran(&pengguna, PERAN_PEMBUKA)?;
    let peran = pengguna
        .peran
        .iter()
        .find(|p| {
            PERAN_PEMBUKA.contains(&p.peran) && peran_boleh_lihat_berkas(pengguna.id, p, &objek)
        })
        .map(|p| p.peran)
        .ok_or_else(|| {
            GalatApi::Dilarang(
                "Berkas ini di luar cakupan Anda, jadi Anda tidak dapat membuka kasus untuknya."
                    .into(),
            )
        })?;
    let judul = teks_wajib(&b.judul, "Judul kasus", MAKS_JUDUL)?;
    let uraian = teks_wajib(&b.uraian, "Uraian kasus", MAKS_TEKS)?;

    let status_berkas = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1"#,
        berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !STATUS_BERKAS_KASUS.contains(&status_berkas.as_str()) {
        return Err(GalatApi::UrutanTidakSah(
            "Kasus hanya bisa dibuka untuk berkas yang sudah ditempatkan sampai selesai pelaksanaan. Berkas ini belum atau sudah tidak berada di tahap itu.".into(),
        ));
    }

    let id = match sqlx::query_scalar!(
        "INSERT INTO kasus (berkas_id, jenis, judul, uraian, dibuka_oleh)
         VALUES ($1, $2::text::jenis_kasus, $3, $4, $5) RETURNING id",
        berkas_id,
        b.jenis.sebagai_str(),
        judul,
        uraian,
        pengguna.id
    )
    .fetch_one(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(e) if kunci_unik(&e) => {
            return Err(GalatApi::Konflik(format!(
                "Berkas ini sudah punya kasus {} yang masih berjalan. Tambahkan informasi lewat Staf Biro pada kasus itu, atau tunggu hingga kasusnya ditutup.",
                b.jenis.sebagai_str()
            )))
        }
        Err(e) => return Err(e.into()),
    };
    riwayat(
        &mut tx,
        id,
        None,
        "dibuka",
        "buka",
        Some(pengguna.id),
        Some(peran),
        None,
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "buka_kasus",
            entitas: "kasus",
            entitas_id: Some(id),
            peran: Some(peran),
            nilai_lama: None,
            nilai_baru: Some(json!({ "status": "dibuka", "jenis": b.jenis.sebagai_str(), "berkas_id": berkas_id })),
            alasan: None,
        },
    )
    .await?;
    notifikasi_peran(
        &mut tx,
        berkas_id,
        "kasus_dibuka",
        Peran::StafBiroImmersion,
        &format!("Kasus baru menunggu triase: {judul}. Tetapkan jenis dan penanggung jawabnya dalam 2 hari kerja."),
        &format!("/modul/monitoring/kasus/{id}"),
    )
    .await?;
    let k = muat_kasus(&mut tx, id, false)
        .await?
        .ok_or_else(tidak_ada)?;
    tx.commit().await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(DetailKasus {
            kasus: k.ke_dto(&pengguna),
            riwayat: Vec::new(),
        }),
    ))
}

// ---------------------------------------------------------------------------------------------------------------
// Daftar dan detail

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterKasus {
    /// `dibuka`, `ditriase`, `ditangani`, `selesai`, atau `ditutup`. Kosong = semua yang belum ditutup.
    pub status: Option<String>,
}

/// Kasus yang boleh Anda lihat: Staf dan Kepala Biro melihat semuanya; peran lain hanya kasus yang mereka buka, yang
/// mereka tanggung, atau menyangkut berkas mereka sendiri (mahasiswa pemilik, Dosen Pembimbing berkas).
#[utoipa::path(get, path = "/api/monitoring/kasus", operation_id = "monitoring_daftar_kasus",
    params(ParameterKasus), responses(
    (status = 200, body = Vec<KasusDto>),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 422, body = BodyGalat, description = "Status tidak dikenal"),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterKasus>,
) -> Result<Json<Vec<KasusDto>>, GalatApi> {
    if let Some(s) = &q.status {
        if !["dibuka", "ditriase", "ditangani", "selesai", "ditutup"].contains(&s.as_str()) {
            return Err(GalatApi::DataTidakValid(
                "Status tidak dikenal. Pilih dibuka, ditriase, ditangani, selesai, atau ditutup."
                    .into(),
            ));
        }
    }
    let semua = pengguna.punya_peran(Peran::StafBiroImmersion)
        || pengguna.punya_peran(Peran::KepalaBiroImmersion);
    let baris = sqlx::query_as!(
        BarisKasus,
        r#"SELECT k.id, k.berkas_id, m.nama AS mahasiswa, m.nim, k.jenis::text AS "jenis!",
                  k.tingkat, k.status::text AS "status!", k.judul, k.uraian, k.dibuka_oleh,
                  po.nama AS "dibuka_oleh_nama?",
                  to_char(k.dibuka_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuka_pada!",
                  k.penanggung_jawab_id, pj.nama AS "penanggung_jawab_nama?",
                  k.membuka_intervensi, k.tindakan,
                  to_char(k.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  b.status::text AS "status_berkas!"
           FROM kasus k
           JOIN berkas_immersion b ON b.id = k.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN pengguna po ON po.id = k.dibuka_oleh
           LEFT JOIN pengguna pj ON pj.id = k.penanggung_jawab_id
           WHERE ($1::text IS NULL AND k.status <> 'ditutup' OR k.status::text = $1)
             AND ($2::bool OR k.dibuka_oleh = $3 OR k.penanggung_jawab_id = $3
                  OR m.pengguna_id = $3 OR d.pengguna_id = $3)
           ORDER BY k.tingkat DESC, k.dibuka_pada ASC
           LIMIT 200"#,
        q.status,
        semua,
        pengguna.id
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(
        baris.into_iter().map(|k| k.ke_dto(&pengguna)).collect(),
    ))
}

/// Detail satu kasus beserta riwayat dan aksi yang tersedia bagi Anda.
#[utoipa::path(get, path = "/api/monitoring/kasus/{id}", operation_id = "monitoring_detail_kasus",
    params(("id" = Uuid, Path, description = "ID kasus")), responses(
    (status = 200, body = DetailKasus),
    (status = 403, body = BodyGalat, description = "Kasus ini bukan untuk Anda"),
    (status = 404, body = BodyGalat, description = "Kasus tidak ada"),
))]
pub async fn detail(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailKasus>, GalatApi> {
    let mut koneksi = status.db.acquire().await?;
    let k = muat_kasus(&mut koneksi, id, false)
        .await?
        .ok_or_else(tidak_ada)?;
    let objek = muat_objek_berkas(&mut *koneksi, k.berkas_id).await?;
    if !boleh_lihat(&pengguna, &k, &objek) {
        return Err(GalatApi::Dilarang(
            "Kasus ini tidak menyangkut Anda. Hanya pembuka, penanggung jawab, mahasiswa terkait, Dosen Pembimbing, dan Biro Immersion yang dapat melihatnya.".into(),
        ));
    }
    let riwayat = muat_riwayat(&mut koneksi, id).await?;
    Ok(Json(DetailKasus {
        kasus: k.ke_dto(&pengguna),
        riwayat,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterCalon {
    /// Jenis yang menentukan peran penanggung jawab. Kosong = jenis kasus saat ini.
    pub jenis: Option<JenisKasus>,
}

async fn calon(
    koneksi: &mut PgConnection,
    jenis: JenisKasus,
    objek: &ObjekBerkas,
) -> Result<Vec<Orang>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT u.id, u.nama
           FROM peran_pengguna pp JOIN pengguna u ON u.id = pp.pengguna_id
           WHERE pp.peran = $1::text::peran AND u.aktif
             AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
             AND ($1::text <> 'kaprodi' OR pp.prodi_id = $2)
           ORDER BY u.nama"#,
        jenis.peran_penanggung_jawab().sebagai_str(),
        objek.prodi_id
    )
    .fetch_all(koneksi)
    .await?
    .into_iter()
    .map(|r| Orang { id: r.id, nama: r.nama })
    .collect())
}

/// Calon penanggung jawab untuk triase: pemegang peran yang berwenang menurut RACI (Kaprodi prodi mahasiswa untuk
/// kasus akademik, Biro Kemahasiswaan untuk nonakademik, Biro Kerja Sama untuk kasus mitra). Hanya Staf Biro.
#[utoipa::path(get, path = "/api/monitoring/kasus/{id}/calon-penanggung-jawab",
    operation_id = "monitoring_calon_penanggung_jawab",
    params(("id" = Uuid, Path, description = "ID kasus"), ParameterCalon), responses(
    (status = 200, body = Vec<Orang>),
    (status = 403, body = BodyGalat, description = "Bukan Staf Biro Immersion"),
    (status = 404, body = BodyGalat, description = "Kasus tidak ada"),
))]
pub async fn calon_penanggung_jawab(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
    Query(q): Query<ParameterCalon>,
) -> Result<Json<Vec<Orang>>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::StafBiroImmersion])?;
    let mut koneksi = status.db.acquire().await?;
    let k = muat_kasus(&mut koneksi, id, false)
        .await?
        .ok_or_else(tidak_ada)?;
    let objek = muat_objek_berkas(&mut *koneksi, k.berkas_id).await?;
    let jenis = q.jenis.unwrap_or_else(|| k.jenis());
    Ok(Json(calon(&mut koneksi, jenis, &objek).await?))
}

// ---------------------------------------------------------------------------------------------------------------
// Aksi

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiKasus {
    pub aksi: AksiKasus,
    /// `triase`: koreksi jenis (bawaan: jenis usulan pembuka).
    pub jenis: Option<JenisKasus>,
    /// `triase`: wajib; harus pemegang peran penanggung jawab untuk jenis itu.
    pub penanggung_jawab_id: Option<Uuid>,
    /// `triase`: pindahkan berkas ke Intervensi selama kasus ditangani (hanya dari status Berjalan).
    pub buka_intervensi: Option<bool>,
    /// `selesaikan`: wajib; tindakan yang sudah dilakukan.
    pub tindakan: Option<String>,
    /// `pindah_tempat` dan `eskalasi`: wajib.
    pub alasan: Option<String>,
}

/// Menjalankan satu aksi pada kasus. Pemeriksaan: cakupan/kepemilikan (403), peran (403), urutan status (409), isian (422).
#[utoipa::path(post, path = "/api/monitoring/kasus/{id}/aksi", operation_id = "monitoring_aksi_kasus",
    params(("id" = Uuid, Path, description = "ID kasus")), request_body = BodyAksiKasus, responses(
    (status = 200, body = DetailKasus),
    (status = 403, body = BodyGalat, description = "Bukan penanggung jawab/Staf Biro, atau di luar cakupan"),
    (status = 404, body = BodyGalat, description = "Kasus tidak ada"),
    (status = 409, body = BodyGalat, description = "Aksi tidak sesuai status kasus atau berkas"),
    (status = 422, body = BodyGalat, description = "Isian aksi belum lengkap"),
))]
pub async fn aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiKasus>,
) -> Result<Json<DetailKasus>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let k = muat_kasus(&mut tx, id, true).await?.ok_or_else(tidak_ada)?;
    let objek = muat_objek_berkas(&mut *tx, k.berkas_id).await?;
    // Cakupan dulu: orang yang tidak boleh melihat kasus menerima 403 apa pun aksinya.
    if !boleh_lihat(&pengguna, &k, &objek) {
        return Err(GalatApi::Dilarang(
            "Kasus ini tidak menyangkut Anda, jadi Anda tidak dapat menjalankan aksi padanya."
                .into(),
        ));
    }
    if !peran_sah(b.aksi, &pengguna, &k) {
        return Err(GalatApi::Dilarang(match b.aksi {
            AksiKasus::Triase | AksiKasus::Selesaikan => format!(
                "Hanya Staf Biro Layanan Immersion yang dapat melakukan aksi \"{}\" pada kasus.",
                b.aksi.nama()
            ),
            AksiKasus::Eskalasi => "Hanya Staf Biro Immersion atau penanggung jawab kasus yang dapat mengeskalasi.".into(),
            _ => format!(
                "Hanya penanggung jawab kasus ({}) yang dapat melakukan aksi \"{}\". Peran lain tidak dapat memutuskan atas namanya.",
                k.jenis().peran_penanggung_jawab().label(),
                b.aksi.nama()
            ),
        }));
    }
    if !status_sah(b.aksi, &k) {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Aksi \"{}\" tidak dapat dilakukan saat kasus berstatus \"{}\" (berkas: \"{}\"). Muat ulang kasus untuk melihat aksi yang tersedia.",
            b.aksi.nama(),
            k.status,
            k.status_berkas
        )));
    }

    let peran_staf = peran_pemakai(&pengguna, &[Peran::StafBiroImmersion]);
    let peran_pj = k.jenis().peran_penanggung_jawab();
    let alasan_isi = b.alasan.as_deref().map(str::trim).filter(|a| !a.is_empty());
    let (aksi_nama, dari, ke, peran_pelaku) = (
        b.aksi.nama(),
        k.status.clone(),
        k.status.clone(),
        match b.aksi {
            AksiKasus::Triase | AksiKasus::Selesaikan => peran_staf,
            AksiKasus::Eskalasi => peran_staf.or(Some(peran_pj)),
            _ => Some(peran_pj),
        },
    );

    let ke = match b.aksi {
        AksiKasus::Triase => {
            let pj = b.penanggung_jawab_id.ok_or_else(|| {
                GalatApi::DataTidakValid(
                    "Pilih penanggung jawab kasus. Daftar calon ada di kolom penanggung jawab pada halaman kasus.".into(),
                )
            })?;
            let jenis = b.jenis.unwrap_or_else(|| k.jenis());
            if !calon(&mut tx, jenis, &objek)
                .await?
                .iter()
                .any(|c| c.id == pj)
            {
                return Err(GalatApi::DataTidakValid(format!(
                    "Orang yang dipilih bukan pemegang peran {} yang berwenang untuk kasus {}. Pilih dari daftar calon penanggung jawab.",
                    jenis.peran_penanggung_jawab().label(),
                    jenis.sebagai_str()
                )));
            }
            let buka_intervensi = b.buka_intervensi.unwrap_or(false);
            match sqlx::query!(
                "UPDATE kasus SET status = 'ditriase', jenis = $2::text::jenis_kasus, penanggung_jawab_id = $3,
                        membuka_intervensi = $4, status_sejak = now() WHERE id = $1",
                id,
                jenis.sebagai_str(),
                pj,
                buka_intervensi
            )
            .execute(&mut *tx)
            .await
            {
                Ok(_) => {}
                Err(e) if kunci_unik(&e) => {
                    return Err(GalatApi::Konflik(format!(
                        "Berkas ini sudah punya kasus {} lain yang masih berjalan. Gabungkan informasinya ke kasus itu atau tutup kasus tersebut lebih dulu.",
                        jenis.sebagai_str()
                    )))
                }
                Err(e) => return Err(e.into()),
            }
            if buka_intervensi {
                // Mesin status memeriksa peran Staf dan urutan (hanya dari Berjalan); galatnya membatalkan triase.
                workflow::jalankan_aksi_dalam(
                    &mut tx,
                    &konteks,
                    Pemicu::Pengguna(&pengguna),
                    k.berkas_id,
                    Aksi::BukaIntervensi,
                    Some(&format!("Kasus: {}", k.judul)),
                )
                .await?;
            }
            notifikasi_orang(
                &mut tx,
                k.berkas_id,
                "kasus_ditugaskan",
                pj,
                &format!(
                    "Anda ditetapkan sebagai penanggung jawab kasus \"{}\". Beri respons awal dalam 2 hari kerja.",
                    k.judul
                ),
        &format!("/modul/monitoring/kasus/{id}"),
            )
            .await?;
            "ditriase"
        }
        AksiKasus::Tangani => {
            sqlx::query!(
                "UPDATE kasus SET status = 'ditangani', status_sejak = now() WHERE id = $1",
                id
            )
            .execute(&mut *tx)
            .await?;
            "ditangani"
        }
        AksiKasus::Selesaikan => {
            let tindakan = teks_wajib(
                b.tindakan.as_deref().unwrap_or(""),
                "Tindakan yang dilakukan",
                MAKS_TEKS,
            )?;
            sqlx::query!(
                "UPDATE kasus SET status = 'selesai', tindakan = $2, status_sejak = now() WHERE id = $1",
                id,
                tindakan
            )
            .execute(&mut *tx)
            .await?;
            if let Some(pj) = k.penanggung_jawab_id {
                notifikasi_orang(
                    &mut tx,
                    k.berkas_id,
                    "kasus_selesai",
                    pj,
                    &format!(
                        "Kasus \"{}\" selesai ditangani dan menunggu penutupan oleh Anda.",
                        k.judul
                    ),
                    &format!("/modul/monitoring/kasus/{id}"),
                )
                .await?;
            }
            "selesai"
        }
        AksiKasus::Tutup => {
            if k.membuka_intervensi && k.status_berkas == "intervensi" {
                workflow::jalankan_aksi_dalam(
                    &mut tx,
                    &konteks,
                    Pemicu::Kasus {
                        pengguna: &pengguna,
                        kondisi: k.jenis().kondisi(),
                    },
                    k.berkas_id,
                    Aksi::TutupIntervensi,
                    None,
                )
                .await?;
            }
            sqlx::query!(
                "UPDATE kasus SET status = 'ditutup', status_sejak = now() WHERE id = $1",
                id
            )
            .execute(&mut *tx)
            .await?;
            "ditutup"
        }
        AksiKasus::PindahTempat => {
            let alasan = alasan_isi.ok_or_else(|| {
                GalatApi::DataTidakValid(
                    "Alasan pindah tempat wajib diisi. Tulis mengapa penempatan lama harus ditutup.".into(),
                )
            })?;
            pindah_tempat_dalam(
                &mut tx,
                &konteks,
                &pengguna,
                k.jenis().kondisi(),
                k.berkas_id,
                alasan,
            )
            .await?;
            let catatan = format!("Pindah tempat: {alasan}");
            sqlx::query!(
                "UPDATE kasus SET status = 'ditutup', status_sejak = now(),
                        tindakan = CASE WHEN tindakan IS NULL OR btrim(tindakan) = '' THEN $2 ELSE tindakan || E'\n' || $2 END
                 WHERE id = $1",
                id,
                catatan
            )
            .execute(&mut *tx)
            .await?;
            "ditutup"
        }
        AksiKasus::Eskalasi => {
            let alasan = alasan_isi.ok_or_else(|| {
                GalatApi::DataTidakValid(
                    "Alasan eskalasi wajib diisi. Jelaskan mengapa kasus ini perlu perhatian atasan.".into(),
                )
            })?;
            sqlx::query!("UPDATE kasus SET tingkat = 2 WHERE id = $1", id)
                .execute(&mut *tx)
                .await?;
            notifikasi_peran(
                &mut tx,
                k.berkas_id,
                "kasus_eskalasi",
                Peran::KepalaBiroImmersion,
                &format!("Kasus \"{}\" dieskalasi ke tingkat 2: {alasan}", k.judul),
                &format!("/modul/monitoring/kasus/{id}"),
            )
            .await?;
            // Eskalasi bukan perpindahan status: dicatat sebagai baris dengan status asal = tujuan.
            riwayat(
                &mut tx,
                id,
                Some(&dari),
                &ke,
                aksi_nama,
                Some(pengguna.id),
                peran_pelaku,
                Some(alasan),
            )
            .await?;
            audit::catat(
                &mut tx,
                &konteks,
                Entri {
                    aksi: "eskalasi_kasus",
                    entitas: "kasus",
                    entitas_id: Some(id),
                    peran: peran_pelaku,
                    nilai_lama: Some(json!({ "tingkat": 1 })),
                    nilai_baru: Some(json!({ "tingkat": 2 })),
                    alasan: Some(alasan),
                },
            )
            .await?;
            let baru = muat_kasus(&mut tx, id, false)
                .await?
                .ok_or_else(tidak_ada)?;
            let riwayat = muat_riwayat(&mut tx, id).await?;
            tx.commit().await?;
            return Ok(Json(DetailKasus {
                kasus: baru.ke_dto(&pengguna),
                riwayat,
            }));
        }
    };

    let alasan_riwayat = match b.aksi {
        AksiKasus::PindahTempat => alasan_isi,
        _ => None,
    };
    riwayat(
        &mut tx,
        id,
        Some(&dari),
        ke,
        aksi_nama,
        Some(pengguna.id),
        peran_pelaku,
        alasan_riwayat,
    )
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: &format!("{aksi_nama}_kasus"),
            entitas: "kasus",
            entitas_id: Some(id),
            peran: peran_pelaku,
            nilai_lama: Some(json!({ "status": dari })),
            nilai_baru: Some(json!({ "status": ke })),
            alasan: alasan_riwayat,
        },
    )
    .await?;
    let baru = muat_kasus(&mut tx, id, false)
        .await?
        .ok_or_else(tidak_ada)?;
    let riwayat = muat_riwayat(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(DetailKasus {
        kasus: baru.ke_dto(&pengguna),
        riwayat,
    }))
}
