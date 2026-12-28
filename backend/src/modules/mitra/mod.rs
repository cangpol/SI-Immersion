//! M3: Mitra dan PKS (pemilik: Biro Kerja Sama; RACI "Onboarding mitra dan PKS": R = Mitra, A = BKS).
//!
//! - BKS mengundang mitra (membuat Mitra + akun PIC), memverifikasi profilnya, mengelola PKS, lalu mengaktifkan.
//! - PIC Mitra mengisi profil organisasinya sendiri. Tidak ada "input atas nama": BKS tidak mengisi profil mitra.
//! - Perpindahan status hanya lewat `transisi.rs`; Nonaktif dan Kedaluwarsa dijalankan sistem (`jobs`).

pub mod lowongan;
pub mod mentor;
pub mod pks;
pub mod transisi;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{mitra::hash_kata_sandi, peran_pemakai, wajib_peran, Cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::inbox::pola_cari,
};
use pks::PksDto;
use transisi::{aksi_untuk, cari, label_status, Perpindahan, MITRA};

pub(crate) const PERAN_BKS: [Peran; 1] = [Peran::BiroKerjaSama];
/// Peran tingkat universitas yang boleh melihat seluruh mitra (menu "mitra" di /api/saya).
const PERAN_LIHAT_SEMUA: [Peran; 3] = [
    Peran::BiroKerjaSama,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

pub fn rute() -> Router<Status> {
    Router::new()
        .route("/api/mitra", get(daftar).post(undang))
        .route("/api/mitra/{id}", get(lihat))
        .route("/api/mitra/{id}/profil", put(isi_profil))
        .route("/api/mitra/{id}/aksi", post(jalankan_aksi))
        .route("/api/mitra/{id}/pks", post(pks::buat))
        .route(
            "/api/mitra/{id}/mentor",
            get(mentor::tim).post(mentor::undang),
        )
        .route(
            "/api/mitra/{id}/mentor/{mentor_id}/aksi",
            post(mentor::aksi_akun),
        )
        .route("/api/lowongan/{id}/mentor", post(mentor::tautkan))
        .route("/api/penempatan/mentor", post(mentor::penempatan))
        .route("/api/mitra/{id}/lowongan", post(lowongan::buat))
        .route("/api/lowongan", get(lowongan::daftar))
        .route(
            "/api/lowongan/program-tersedia",
            get(lowongan::program_tersedia),
        )
        .route(
            "/api/lowongan/{id}",
            get(lowongan::lihat).put(lowongan::ubah),
        )
        .route(
            "/api/lowongan/{id}/kode-absen",
            put(lowongan::atur_kode_absen),
        )
        .route("/api/lowongan/{id}/aksi", post(lowongan::jalankan_aksi))
        .route("/api/lowongan/{id}/titik", post(lowongan::tambah_titik))
        .route(
            "/api/titik-absen/{id}",
            put(lowongan::ubah_titik).delete(lowongan::hapus_titik),
        )
        .route(
            "/api/titik-absen/{id}/verifikasi",
            post(lowongan::verifikasi_titik),
        )
        .route("/api/pks/akan-berakhir", get(pks::akan_berakhir))
        .route("/api/pks/{id}/aksi", post(pks::jalankan_aksi))
        .route("/api/pks/{id}/perpanjang", post(pks::perpanjang))
}

/// Mitra mana saja yang boleh dilihat: `None` = semua; `Some(ids)` = hanya mitra tempat pengguna menjadi PIC.
pub(crate) fn cakupan_mitra(p: &Pengguna) -> Result<Option<Vec<Uuid>>, GalatApi> {
    if p.peran.iter().any(|x| PERAN_LIHAT_SEMUA.contains(&x.peran)) {
        return Ok(None);
    }
    let ids: Vec<Uuid> = p
        .peran
        .iter()
        .filter_map(|x| match (&x.peran, &x.cakupan) {
            (Peran::PicMitra, Cakupan::Mitra(id)) => Some(*id),
            _ => None,
        })
        .collect();
    if ids.is_empty() {
        Err(GalatApi::Dilarang(
            "Peran Anda tidak memiliki akses ke data mitra. Hubungi Biro IT bila seharusnya Anda memilikinya.".into(),
        ))
    } else {
        Ok(Some(ids))
    }
}

pub(crate) fn wajib_lihat_mitra(p: &Pengguna, mitra_id: Uuid) -> Result<(), GalatApi> {
    match cakupan_mitra(p)? {
        None => Ok(()),
        Some(ids) if ids.contains(&mitra_id) => Ok(()),
        Some(_) => Err(GalatApi::Dilarang(
            "Mitra ini di luar cakupan akses Anda. Anda hanya dapat membuka data organisasi tempat Anda menjadi PIC.".into(),
        )),
    }
}

// ---------------------------------------------------------------- DTO

#[derive(Serialize, ToSchema)]
pub struct RingkasanMitra {
    pub id: Uuid,
    pub nama: String,
    pub jenis: String,
    pub status: String,
    pub status_label: String,
    /// Tanggal berakhir PKS berlaku terakhir (YYYY-MM-DD); kosong bila belum ada PKS berlaku.
    pub pks_berlaku_sampai: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanMitra {
    pub mitra: Vec<RingkasanMitra>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
}

#[derive(Serialize, ToSchema)]
pub struct DetailMitra {
    pub id: Uuid,
    pub nama: String,
    pub jenis: String,
    pub status: String,
    pub status_label: String,
    pub alamat: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub kontak_nama: Option<String>,
    pub kontak_email: Option<String>,
    pub kontak_telepon: Option<String>,
    pub pks: Vec<PksDto>,
    /// Aksi yang boleh Anda lakukan sekarang. Hanya petunjuk tampilan; server memeriksa ulang.
    pub aksi_tersedia: Vec<String>,
}

async fn muat_detail(
    status: &Status,
    pengguna: &Pengguna,
    id: Uuid,
) -> Result<DetailMitra, GalatApi> {
    wajib_lihat_mitra(pengguna, id)?;
    let m = sqlx::query!(
        r#"SELECT id, nama, jenis::text AS "jenis!", status::text AS "status!", alamat,
                  latitude::float8 AS latitude, longitude::float8 AS longitude,
                  kontak_nama, kontak_email, kontak_telepon
           FROM mitra WHERE id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Mitra tidak ditemukan.".into()))?;

    let mut aksi: Vec<&'static str> = Vec::new();
    for p in &pengguna.peran {
        // Aksi PIC (mengisi profil) hanya untuk mitranya sendiri; aksi BKS tidak memerlukan cakupan.
        let berhak = match p.peran {
            Peran::PicMitra => matches!(&p.cakupan, Cakupan::Mitra(x) if *x == id),
            _ => true,
        };
        if berhak {
            for a in aksi_untuk(MITRA, &m.status, p.peran) {
                if !aksi.contains(&a) {
                    aksi.push(a);
                }
            }
        }
    }
    Ok(DetailMitra {
        id: m.id,
        nama: m.nama,
        jenis: m.jenis,
        status_label: label_status(&m.status),
        status: m.status,
        alamat: m.alamat,
        latitude: m.latitude,
        longitude: m.longitude,
        kontak_nama: m.kontak_nama,
        kontak_email: m.kontak_email,
        kontak_telepon: m.kontak_telepon,
        pks: {
            let mut daftar = pks::daftar_untuk_mitra(&status.db, id).await?;
            pks::lengkapi_aksi(&mut daftar, pengguna);
            daftar
        },
        aksi_tersedia: aksi.into_iter().map(String::from).collect(),
    })
}

// ---------------------------------------------------------------- daftar dan detail

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterMitra {
    pub halaman: Option<i64>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<i64>,
    /// Cari pada nama mitra.
    pub cari: Option<String>,
}

/// Daftar mitra. PIC Mitra hanya melihat organisasinya sendiri.
#[utoipa::path(get, path = "/api/mitra", operation_id = "daftar_mitra", params(ParameterMitra), responses(
    (status = 200, body = HalamanMitra),
    (status = 403, body = crate::error::BodyGalat),
))]
pub async fn daftar(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterMitra>,
) -> Result<Json<HalamanMitra>, GalatApi> {
    let batas = cakupan_mitra(&pengguna)?;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(20).clamp(1, 50);
    let pola = pola_cari(q.cari.as_deref());

    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM mitra m
           WHERE ($1::uuid[] IS NULL OR m.id = ANY($1)) AND ($2::text IS NULL OR m.nama ILIKE $2)"#,
        batas.as_deref(),
        pola
    )
    .fetch_one(&status.db)
    .await?;
    let baris = sqlx::query!(
        r#"SELECT m.id, m.nama, m.jenis::text AS "jenis!", m.status::text AS "status!",
                  (SELECT to_char(max(p.tanggal_berakhir), 'YYYY-MM-DD') FROM pks p
                    WHERE p.mitra_id = m.id AND p.status = 'berlaku') AS pks_berlaku_sampai
           FROM mitra m
           WHERE ($1::uuid[] IS NULL OR m.id = ANY($1)) AND ($2::text IS NULL OR m.nama ILIKE $2)
           ORDER BY m.nama, m.id
           LIMIT $3 OFFSET $4"#,
        batas.as_deref(),
        pola,
        ukuran,
        (halaman - 1).saturating_mul(ukuran)
    )
    .fetch_all(&status.db)
    .await?;
    Ok(Json(HalamanMitra {
        mitra: baris
            .into_iter()
            .map(|r| RingkasanMitra {
                id: r.id,
                nama: r.nama,
                jenis: r.jenis,
                status_label: label_status(&r.status),
                status: r.status,
                pks_berlaku_sampai: r.pks_berlaku_sampai,
            })
            .collect(),
        total,
        halaman,
        ukuran,
    }))
}

/// Detail mitra beserta PKS dan aksi yang tersedia.
#[utoipa::path(get, path = "/api/mitra/{id}", operation_id = "lihat_mitra", params(("id" = Uuid, Path)), responses(
    (status = 200, body = DetailMitra),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailMitra>, GalatApi> {
    Ok(Json(muat_detail(&status, &pengguna, id).await?))
}

// ---------------------------------------------------------------- mengundang mitra

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisMitra {
    Industri,
    LembagaRiset,
    Desa,
    Inkubator,
}

impl JenisMitra {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Industri => "industri",
            Self::LembagaRiset => "lembaga_riset",
            Self::Desa => "desa",
            Self::Inkubator => "inkubator",
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyUndang {
    pub nama: String,
    pub jenis: JenisMitra,
    pub pic_nama: String,
    pub pic_email: String,
}

#[derive(Serialize, ToSchema)]
pub struct HasilUndang {
    pub mitra: DetailMitra,
    /// Hanya tampil SEKALI di respons ini; tidak disimpan dan tidak dicatat. Serahkan ke PIC lewat jalur aman.
    pub kata_sandi_sementara: String,
}

fn email_sah(e: &str) -> bool {
    let e = e.trim();
    e.len() <= 200
        && e.split_once('@').is_some_and(|(l, d)| {
            !l.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.')
        })
        && !e.contains(char::is_whitespace)
}

fn kata_sandi_acak() -> String {
    // Tanpa karakter yang mudah tertukar (0/O, 1/l/I).
    const HURUF: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
    let mut rng = rand::rng();
    (0..16)
        .map(|_| HURUF[rng.random_range(0..HURUF.len())] as char)
        .collect()
}

/// BKS mengundang mitra: membuat Mitra (Diundang) dan akun PIC dengan kata sandi sementara.
#[utoipa::path(post, path = "/api/mitra", operation_id = "undang_mitra", request_body = BodyUndang, responses(
    (status = 201, body = HasilUndang),
    (status = 403, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Email PIC sudah dipakai akun lain"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn undang(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyUndang>,
) -> Result<(StatusCode, Json<HasilUndang>), GalatApi> {
    wajib_peran(&pengguna, &PERAN_BKS)?;
    let (nama, pic_nama, pic_email) = (b.nama.trim(), b.pic_nama.trim(), b.pic_email.trim());
    if nama.is_empty() || nama.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Nama mitra wajib diisi (maksimal 150 karakter).".into(),
        ));
    }
    if pic_nama.is_empty() || pic_nama.chars().count() > 150 {
        return Err(GalatApi::DataTidakValid(
            "Nama PIC wajib diisi (maksimal 150 karakter).".into(),
        ));
    }
    if !email_sah(pic_email) {
        return Err(GalatApi::DataTidakValid(
            "Email PIC belum benar. Contoh: nama@perusahaan.co.id".into(),
        ));
    }

    let kata_sandi = kata_sandi_acak();
    // Argon2 sengaja berat: jangan menahan runtime async.
    let hash = {
        let k = kata_sandi.clone();
        tokio::task::spawn_blocking(move || hash_kata_sandi(&k))
            .await
            .map_err(|_| GalatApi::Internal)?
            .map_err(|_| GalatApi::Internal)?
    };

    let mut tx = status.db.begin().await?;
    let sudah = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM pengguna WHERE lower(email) = lower($1)) AS "ada!""#,
        pic_email
    )
    .fetch_one(&mut *tx)
    .await?;
    if sudah {
        return Err(GalatApi::Konflik(
            "Email ini sudah dipakai akun lain. Gunakan email PIC yang berbeda, atau hubungi Biro IT.".into(),
        ));
    }
    let mitra_id = sqlx::query_scalar!(
        "INSERT INTO mitra (nama, jenis, kontak_nama, kontak_email)
         VALUES ($1, $2::text::jenis_mitra, $3, $4) RETURNING id",
        nama,
        b.jenis.sebagai_str(),
        pic_nama,
        pic_email
    )
    .fetch_one(&mut *tx)
    .await?;
    let pic_id = sqlx::query_scalar!(
        "INSERT INTO pengguna (tipe, nama, email, kata_sandi_hash, wajib_ganti_sandi)
         VALUES ('mitra', $1, $2, $3, true) RETURNING id",
        pic_nama,
        pic_email,
        hash
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO peran_pengguna (pengguna_id, peran, mitra_id) VALUES ($1, 'pic_mitra', $2)",
        pic_id,
        mitra_id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "undang_mitra",
            entitas: "mitra",
            entitas_id: Some(mitra_id),
            peran: peran_pemakai(&pengguna, &PERAN_BKS),
            nilai_lama: None,
            // Kata sandi sementara TIDAK dicatat di mana pun.
            nilai_baru: Some(json!({ "nama": nama, "jenis": b.jenis.sebagai_str(), "pic_email": pic_email, "pic_id": pic_id })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(HasilUndang {
            mitra: muat_detail(&status, &pengguna, mitra_id).await?,
            kata_sandi_sementara: kata_sandi,
        }),
    ))
}

// ---------------------------------------------------------------- profil (PIC)

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyProfil {
    pub alamat: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub kontak_nama: String,
    pub kontak_email: String,
    pub kontak_telepon: Option<String>,
}

fn periksa_profil(b: &BodyProfil) -> Result<(), GalatApi> {
    let mut masalah: Vec<&str> = Vec::new();
    if b.alamat.trim().is_empty() || b.alamat.chars().count() > 500 {
        masalah.push("alamat wajib diisi (maksimal 500 karakter)");
    }
    if b.kontak_nama.trim().is_empty() || b.kontak_nama.chars().count() > 150 {
        masalah.push("nama kontak wajib diisi (maksimal 150 karakter)");
    }
    if !email_sah(&b.kontak_email) {
        masalah.push("email kontak belum benar (contoh: nama@perusahaan.co.id)");
    }
    if b.kontak_telepon
        .as_ref()
        .is_some_and(|t| t.chars().count() > 30)
    {
        masalah.push("telepon terlalu panjang (maksimal 30 karakter)");
    }
    match (b.latitude, b.longitude) {
        (None, None) => {}
        (Some(la), Some(lo)) => {
            if !(-90.0..=90.0).contains(&la) || !(-180.0..=180.0).contains(&lo) {
                masalah.push(
                    "koordinat di luar jangkauan (lintang -90 sampai 90, bujur -180 sampai 180)",
                );
            }
        }
        _ => masalah.push("lintang dan bujur harus diisi keduanya, atau dikosongkan keduanya"),
    }
    if masalah.is_empty() {
        Ok(())
    } else {
        Err(GalatApi::DataTidakValid(format!(
            "Profil belum sah: {}. Perbaiki lalu simpan kembali.",
            masalah.join("; ")
        )))
    }
}

/// PIC mengisi profil organisasinya. Hanya selama status Diundang atau Mengisi Profil; setelah diverifikasi
/// BKS profil terkunci. Penyimpanan pertama memindahkan status ke Mengisi Profil.
#[utoipa::path(put, path = "/api/mitra/{id}/profil", operation_id = "isi_profil_mitra", params(("id" = Uuid, Path)), request_body = BodyProfil, responses(
    (status = 200, body = DetailMitra),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra ini"),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Profil sudah diverifikasi"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn isi_profil(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyProfil>,
) -> Result<Json<DetailMitra>, GalatApi> {
    let ada = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM mitra WHERE id = $1) AS "ada!""#,
        id
    )
    .fetch_one(&status.db)
    .await?;
    if !ada {
        return Err(GalatApi::TidakDitemukan("Mitra tidak ditemukan.".into()));
    }
    // Hanya PIC organisasi ini (cakupan Mitra). Tidak ada input atas nama, termasuk oleh BKS.
    let pic = pengguna
        .peran
        .iter()
        .any(|p| p.peran == Peran::PicMitra && matches!(&p.cakupan, Cakupan::Mitra(x) if *x == id));
    if !pic {
        return Err(GalatApi::Dilarang(
            "Profil mitra hanya dapat diisi oleh PIC mitra itu sendiri. Minta PIC organisasi tersebut masuk dan mengisinya.".into(),
        ));
    }
    periksa_profil(&b)?;

    let mut tx = status.db.begin().await?;
    let lama = sqlx::query!(
        r#"SELECT status::text AS "status!", alamat, kontak_nama, kontak_email FROM mitra WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !matches!(lama.status.as_str(), "diundang" | "mengisi_profil") {
        return Err(GalatApi::Konflik(format!(
            "Profil sudah berstatus \"{}\" dan tidak dapat diubah lagi. Hubungi Biro Kerja Sama bila ada data yang perlu dikoreksi.",
            label_status(&lama.status)
        )));
    }
    sqlx::query!(
        "UPDATE mitra SET alamat = $2, latitude = $3::float8::numeric, longitude = $4::float8::numeric,
                kontak_nama = $5, kontak_email = $6, kontak_telepon = $7
         WHERE id = $1",
        id,
        b.alamat.trim(),
        b.latitude,
        b.longitude,
        b.kontak_nama.trim(),
        b.kontak_email.trim(),
        b.kontak_telepon.as_deref().map(str::trim).filter(|t| !t.is_empty())
    )
    .execute(&mut *tx)
    .await?;

    if lama.status == "diundang" {
        let t = cari(MITRA, "diundang", "isi_profil").ok_or(GalatApi::Internal)?;
        sqlx::query!(
            "UPDATE mitra SET status = $2::text::status_mitra WHERE id = $1",
            id,
            t.ke
        )
        .execute(&mut *tx)
        .await?;
        transisi::catat(
            &mut tx,
            &konteks,
            Perpindahan {
                entitas: "mitra",
                id,
                dari: "diundang",
                ke: t.ke,
                aksi: t.aksi,
                pelaku_id: Some(pengguna.id),
                peran: Some(Peran::PicMitra),
                alasan: None,
            },
        )
        .await?;
    }
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "isi_profil_mitra",
            entitas: "mitra",
            entitas_id: Some(id),
            peran: Some(Peran::PicMitra),
            nilai_lama: Some(json!({ "alamat": lama.alamat, "kontak_nama": lama.kontak_nama, "kontak_email": lama.kontak_email })),
            nilai_baru: Some(json!({ "alamat": b.alamat.trim(), "kontak_nama": b.kontak_nama.trim(), "kontak_email": b.kontak_email.trim() })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status, &pengguna, id).await?))
}

// ---------------------------------------------------------------- aksi BKS

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiMitra {
    Verifikasi,
    Aktifkan,
}

impl AksiMitra {
    fn sebagai_str(self) -> &'static str {
        match self {
            Self::Verifikasi => "verifikasi",
            Self::Aktifkan => "aktifkan",
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiMitra {
    pub aksi: AksiMitra,
}

/// BKS memverifikasi profil atau mengaktifkan mitra. Status tidak pernah dikirim klien.
#[utoipa::path(post, path = "/api/mitra/{id}/aksi", operation_id = "aksi_mitra", params(("id" = Uuid, Path)), request_body = BodyAksiMitra, responses(
    (status = 200, body = DetailMitra),
    (status = 403, body = crate::error::BodyGalat),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Aksi tidak sah dari status saat ini"),
    (status = 422, body = crate::error::BodyGalat, description = "Prasyarat belum terpenuhi"),
))]
pub async fn jalankan_aksi(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAksiMitra>,
) -> Result<Json<DetailMitra>, GalatApi> {
    let mut tx = status.db.begin().await?;
    let m = sqlx::query!(
        r#"SELECT status::text AS "status!", alamat, kontak_nama, kontak_email FROM mitra WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Mitra tidak ditemukan.".into()))?;

    let aksi = b.aksi.sebagai_str();
    let t = cari(MITRA, &m.status, aksi).ok_or_else(|| {
        GalatApi::UrutanTidakSah(format!(
            "Aksi \"{aksi}\" tidak dapat dilakukan saat mitra berstatus \"{}\". Muat ulang halaman untuk melihat aksi yang tersedia.",
            label_status(&m.status)
        ))
    })?;
    let peran = t.peran.ok_or(GalatApi::Internal)?;
    wajib_peran(&pengguna, &[peran]).map_err(|_| {
        GalatApi::Dilarang(format!(
            "Aksi \"{aksi}\" hanya dapat dilakukan oleh {}.",
            peran.label()
        ))
    })?;

    let mut belum: Vec<String> = Vec::new();
    match b.aksi {
        AksiMitra::Verifikasi => {
            if m.alamat.as_deref().is_none_or(|a| a.trim().is_empty()) {
                belum.push("alamat mitra belum diisi PIC".into());
            }
            if m.kontak_nama.as_deref().is_none_or(|a| a.trim().is_empty()) {
                belum.push("nama kontak belum diisi PIC".into());
            }
            if m.kontak_email
                .as_deref()
                .is_none_or(|a| a.trim().is_empty())
            {
                belum.push("email kontak belum diisi PIC".into());
            }
        }
        AksiMitra::Aktifkan => {
            let ada_pks = sqlx::query_scalar!(
                r#"SELECT EXISTS (
                     SELECT 1 FROM pks WHERE mitra_id = $1 AND status = 'berlaku'
                       AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN tanggal_mulai AND tanggal_berakhir
                   ) AS "ada!""#,
                id
            )
            .fetch_one(&mut *tx)
            .await?;
            if !ada_pks {
                belum.push(
                    "belum ada PKS yang berlaku hari ini (terbitkan atau perpanjang PKS dulu)"
                        .into(),
                );
            }
        }
    }
    if !belum.is_empty() {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(belum));
    }

    sqlx::query!(
        "UPDATE mitra SET status = $2::text::status_mitra WHERE id = $1",
        id,
        t.ke
    )
    .execute(&mut *tx)
    .await?;
    transisi::catat(
        &mut tx,
        &konteks,
        Perpindahan {
            entitas: "mitra",
            id,
            dari: &m.status,
            ke: t.ke,
            aksi,
            pelaku_id: Some(pengguna.id),
            peran: Some(peran),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(muat_detail(&status, &pengguna, id).await?))
}
