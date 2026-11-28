//! Layar "Sinkron SIAKAD" (BAA atau Biro IT). Unggahan CSV memakai `SiakadSource` dan fungsi impor yang sama dengan
//! job harian (`jobs::siakad`), ditulis lewat role `immersion_sinkron`. Satu instalasi hanya punya SATU pintu masuk:
//! bila sinkron folder aktif (`SIAKAD_CSV_DIR`), unggahan dimatikan, karena job harian akan menimpanya dengan isi folder.

use std::sync::Mutex;

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::GalatApi,
    jobs::siakad::{
        impor_oleh, urai_csv, BacaanSiakad, GalatImpor, HasilImpor, Pemicu, SiakadSource,
    },
    konteks::KonteksPermintaan,
    middleware::dengan_pembatas,
    modules::{berkas::dokumen::MAKS_BYTE, pengguna::ModeImpor},
};

const PERAN: [Peran; 2] = [Peran::Baa, Peran::BiroIt];
const UNGGAH_PER_MENIT: u32 = 20;

pub fn rute() -> Router<Status> {
    Router::new().route("/api/siakad/sinkron", get(lihat))
}

/// Unggah dipisah: batas ukurannya 5 MB dan punya batas laju sendiri.
pub fn rute_unggah(percaya_proxy: bool) -> Router<Status> {
    let r = Router::new()
        .route("/api/siakad/sinkron", post(unggah))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAKS_BYTE));
    dengan_pembatas(r, UNGGAH_PER_MENIT, percaya_proxy)
}

/// Berkas unggahan yang sudah diurai, sebagai sumber SIAKAD sekali baca.
struct SumberUnggahan(Mutex<Option<BacaanSiakad>>);

impl SiakadSource for SumberUnggahan {
    async fn baca(&self) -> Result<Option<BacaanSiakad>, GalatImpor> {
        Ok(self.0.lock().ok().and_then(|mut b| b.take()))
    }
}

#[derive(Serialize, ToSchema)]
pub struct ImporTerakhir {
    /// Waktu UTC.
    pub waktu: String,
    pub sumber: Option<String>,
    /// Nama pengunggah; kosong untuk job otomatis.
    pub oleh: Option<String>,
    pub dibuat: i64,
    pub diperbarui: i64,
    pub tetap: i64,
    pub ditolak: i64,
}

#[derive(Serialize, ToSchema)]
pub struct StatusSinkron {
    /// Waktu UTC data mahasiswa terakhir disinkronkan, termasuk yang tidak berubah.
    pub terakhir_pada: Option<String>,
    pub jumlah_mahasiswa: i64,
    pub jumlah_aktif: i64,
    /// Impor terakhir yang tercatat di jejak audit.
    pub impor_terakhir: Option<ImporTerakhir>,
    /// Job harian membaca folder CSV; unggahan lewat layar dimatikan.
    pub sinkron_folder: bool,
    pub boleh_unggah: bool,
    /// Alasan unggahan tidak tersedia.
    pub alasan_tidak_bisa_unggah: Option<String>,
}

fn alasan_tidak_bisa_unggah(status: &Status) -> Option<String> {
    if status.konfig.siakad_csv_dir.is_some() {
        Some("Sinkron otomatis dari folder sedang aktif. Taruh berkas CSV terbaru di folder SIAKAD; unggahan lewat layar dimatikan supaya tidak tertimpa job harian.".into())
    } else if status.db_sinkron.is_none() {
        Some("Koneksi sinkron belum dikonfigurasi. Minta Biro IT mengisi DATABASE_URL_SINKRON lalu memulai ulang backend.".into())
    } else {
        None
    }
}

/// Status sinkron SIAKAD (BAA atau Biro IT). Tanpa data akademik per orang.
#[utoipa::path(get, path = "/api/siakad/sinkron", operation_id = "siakad_status", responses(
    (status = 200, body = StatusSinkron),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya BAA atau Biro IT"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<StatusSinkron>, GalatApi> {
    wajib_peran(&pengguna, &PERAN)?;
    let ringkas = sqlx::query!(
        r#"SELECT to_char(max(disinkronkan_pada) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS terakhir,
                  count(*) AS "jumlah!", count(*) FILTER (WHERE status_aktif) AS "aktif!"
           FROM mahasiswa_siakad"#
    )
    .fetch_one(&status.db)
    .await?;
    let impor_terakhir = sqlx::query!(
        r#"SELECT to_char(a.waktu AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "waktu!",
                  a.nilai_baru, p.nama AS "oleh?"
           FROM jejak_audit a LEFT JOIN pengguna p ON p.id = a.pelaku_id
           WHERE a.aksi = 'sinkron_siakad'
           ORDER BY a.id DESC LIMIT 1"#
    )
    .fetch_optional(&status.db)
    .await?
    .map(|r| {
        let n = r.nilai_baru.unwrap_or(Value::Null);
        let angka = |k: &str| n[k].as_i64().unwrap_or(0);
        ImporTerakhir {
            waktu: r.waktu,
            sumber: n["sumber"].as_str().map(str::to_string),
            oleh: r.oleh,
            dibuat: angka("dibuat"),
            diperbarui: angka("diperbarui"),
            tetap: angka("tetap"),
            ditolak: angka("ditolak"),
        }
    });
    let alasan = alasan_tidak_bisa_unggah(&status);
    Ok(Json(StatusSinkron {
        terakhir_pada: ringkas.terakhir,
        jumlah_mahasiswa: ringkas.jumlah,
        jumlah_aktif: ringkas.aktif,
        impor_terakhir,
        sinkron_folder: status.konfig.siakad_csv_dir.is_some(),
        boleh_unggah: alasan.is_none(),
        alasan_tidak_bisa_unggah: alasan,
    }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterSinkron {
    pub mode: ModeImpor,
    /// Nama berkas asli, untuk dicatat sebagai sumber.
    pub nama: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilSinkron {
    /// `false` untuk pratinjau.
    pub diterapkan: bool,
    pub hasil: HasilImpor,
}

fn nama_sumber(nama: Option<&str>) -> String {
    let bersih: String = nama
        .unwrap_or("siakad.csv")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .take(100)
        .collect();
    format!("unggahan: {bersih}")
}

/// Unggah CSV SIAKAD (BAA atau Biro IT): `mode=pratinjau` tidak menyimpan apa pun; `mode=terapkan` menyimpan.
#[utoipa::path(post, path = "/api/siakad/sinkron", operation_id = "siakad_unggah", params(ParameterSinkron),
    request_body(content = String, content_type = "text/csv"), responses(
    (status = 200, body = HasilSinkron),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya BAA atau Biro IT"),
    (status = 409, body = crate::error::BodyGalat, description = "Sinkron folder aktif"),
    (status = 413, body = crate::error::BodyGalat, description = "Lebih dari 5 MB"),
    (status = 422, body = crate::error::BodyGalat, description = "Bukan CSV UTF-8 atau judul kolom salah"),
    (status = 503, body = crate::error::BodyGalat, description = "Koneksi sinkron belum dikonfigurasi"),
))]
pub async fn unggah(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Query(q): Query<ParameterSinkron>,
    isi: Bytes,
) -> Result<Json<HasilSinkron>, GalatApi> {
    wajib_peran(&pengguna, &PERAN)?;
    if status.konfig.siakad_csv_dir.is_some() {
        return Err(GalatApi::Konflik(
            alasan_tidak_bisa_unggah(&status).unwrap_or_default(),
        ));
    }
    let Some(db_sinkron) = status.db_sinkron.clone() else {
        return Err(GalatApi::LayananLuarGagal(
            alasan_tidak_bisa_unggah(&status).unwrap_or_default(),
        ));
    };
    let teks = std::str::from_utf8(&isi).map_err(|_| {
        GalatApi::DataTidakValid("Berkas bukan CSV UTF-8. Ekspor ulang sebagai CSV UTF-8.".into())
    })?;
    let bacaan = urai_csv(&nama_sumber(q.nama.as_deref()), teks)
        .map_err(|e| GalatApi::DataTidakValid(e.to_string()))?;
    if bacaan.baris.is_empty() && bacaan.ditolak.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Berkas tidak berisi baris data. Pastikan ada baris di bawah judul kolom.".into(),
        ));
    }
    let terapkan = q.mode == ModeImpor::Terapkan;
    let hasil = impor_oleh(
        &db_sinkron,
        &SumberUnggahan(Mutex::new(Some(bacaan))),
        Pemicu {
            konteks,
            peran: peran_pemakai(&pengguna, &PERAN),
            terapkan,
        },
    )
    .await
    .map_err(|e| match e {
        GalatImpor::Sumber(pesan) => GalatApi::DataTidakValid(pesan),
        GalatImpor::Db(e) => e.into(),
    })?;
    Ok(Json(HasilSinkron {
        diterapkan: terapkan,
        hasil,
    }))
}
