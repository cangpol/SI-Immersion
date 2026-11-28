//! Impor CSV dosen dan pejabat: satu-satunya pintu mendaftarkan pengguna kampus baru dari layar. Satu baris = satu
//! peran. Pratinjau menjalankan impor sungguhan lalu membatalkannya, sehingga hasilnya sama dengan saat diterapkan
//! (selama datanya belum berubah). Baris yang ditolak tidak menggagalkan baris lain.
//!
//! Kolom (baris judul wajib, urutan bebas, pemisah koma atau titik koma, UTF-8):
//! `nama,email,peran,kode_prodi,fakultas,nidn,berlaku_mulai,berlaku_sampai` (tiga yang pertama wajib).

use axum::{
    body::Bytes,
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, Acquire, PgConnection};
use utoipa::{IntoParams, ToSchema};

use super::{tanggal, ModeImpor};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{wajib_peran, Pengguna, Peran},
    error::GalatApi,
    jobs::siakad::BarisDitolak,
    konteks::KonteksPermintaan,
    workflow::peran::{self, HasilBeri, PeranBaru, PERAN_MANUAL},
};

const MAKS_BARIS: usize = 2000;
const WAJIB: [&str; 3] = ["nama", "email", "peran"];

#[derive(Debug, Default)]
struct Baris {
    nomor: usize,
    nama: String,
    email: String,
    peran: String,
    kode_prodi: String,
    fakultas: String,
    nidn: String,
    berlaku_mulai: String,
    berlaku_sampai: String,
}

#[derive(Serialize, ToSchema)]
pub struct BarisDiterima {
    /// Nomor baris di berkas (1 = baris judul).
    pub nomor: usize,
    pub email: String,
    pub peran: &'static str,
    /// Apa yang terjadi, mis. "Pengguna baru didaftarkan; peran ditambahkan".
    pub keterangan: String,
}

#[derive(Serialize, ToSchema)]
pub struct HasilImporPengguna {
    /// `false` untuk pratinjau.
    pub diterapkan: bool,
    pub diterima: Vec<BarisDiterima>,
    pub ditolak: Vec<BarisDitolak>,
}

fn urai(teks: &str) -> Result<Vec<Result<Baris, BarisDitolak>>, GalatApi> {
    let teks = teks.strip_prefix('\u{feff}').unwrap_or(teks);
    let pemisah = match teks.lines().next() {
        Some(h) if h.contains(';') && !h.contains(',') => b';',
        _ => b',',
    };
    let mut pembaca = csv::ReaderBuilder::new()
        .delimiter(pemisah)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(teks.as_bytes());
    let judul: Vec<String> = pembaca
        .headers()
        .map_err(|e| GalatApi::DataTidakValid(format!("Judul kolom tidak terbaca ({e}).")))?
        .iter()
        .map(str::to_lowercase)
        .collect();
    let kurang: Vec<&str> = WAJIB
        .iter()
        .copied()
        .filter(|k| !judul.iter().any(|h| h == k))
        .collect();
    if !kurang.is_empty() {
        return Err(GalatApi::DataTidakValid(format!(
            "Kolom {} tidak ada di baris judul. Judul: nama,email,peran,kode_prodi,fakultas,nidn,berlaku_mulai,berlaku_sampai.",
            kurang.join(", ")
        )));
    }

    let mut hasil = Vec::new();
    for (n, rekaman) in pembaca.records().enumerate() {
        let nomor = n + 2;
        let rekaman = match rekaman {
            Ok(r) => r,
            Err(e) => {
                hasil.push(Err(BarisDitolak {
                    nomor,
                    alasan: format!("baris tidak terbaca ({e})"),
                }));
                continue;
            }
        };
        if rekaman.iter().all(str::is_empty) {
            continue;
        }
        let ambil = |kolom: &str| {
            judul
                .iter()
                .position(|h| h == kolom)
                .and_then(|i| rekaman.get(i))
                .unwrap_or("")
                .to_string()
        };
        hasil.push(Ok(Baris {
            nomor,
            nama: ambil("nama"),
            email: ambil("email").to_lowercase(),
            peran: ambil("peran").to_lowercase(),
            kode_prodi: ambil("kode_prodi"),
            fakultas: ambil("fakultas"),
            nidn: ambil("nidn"),
            berlaku_mulai: ambil("berlaku_mulai"),
            berlaku_sampai: ambil("berlaku_sampai"),
        }));
        if hasil.len() > MAKS_BARIS {
            return Err(GalatApi::DataTidakValid(format!(
                "Berkas lebih dari {MAKS_BARIS} baris. Pecah menjadi beberapa berkas."
            )));
        }
    }
    if hasil.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Berkas tidak berisi baris data. Tambahkan minimal satu baris di bawah judul.".into(),
        ));
    }
    Ok(hasil)
}

fn email_sah(e: &str) -> bool {
    e.len() <= 254
        && !e.chars().any(char::is_whitespace)
        && matches!(e.split_once('@'), Some((a, b)) if !a.is_empty() && b.contains('.') && !b.contains('@'))
}

fn tolak(pesan: impl Into<String>) -> GalatApi {
    GalatApi::DataTidakValid(pesan.into())
}

/// Satu baris, di dalam savepoint pemanggil: galat apa pun membatalkan seluruh perubahan baris ini.
async fn terapkan_baris(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pelaku: &Pengguna,
    b: &Baris,
) -> Result<BarisDiterima, GalatApi> {
    if b.nama.is_empty() || b.nama.chars().count() > 200 {
        return Err(tolak("nama kosong atau lebih dari 200 karakter"));
    }
    if !email_sah(&b.email) {
        return Err(tolak(format!("email \"{}\" tidak sah", b.email)));
    }
    if b.email.eq_ignore_ascii_case(&pelaku.email) {
        return Err(tolak(
            "Anda tidak dapat memberi peran kepada diri sendiri. Minta petugas Biro IT lain.",
        ));
    }
    let Some((peran, _)) = PERAN_MANUAL
        .iter()
        .find(|(p, _)| p.sebagai_str() == b.peran)
    else {
        return Err(tolak(format!(
            "peran \"{}\" tidak dapat diimpor. Pilihan: {}",
            b.peran,
            PERAN_MANUAL.map(|(p, _)| p.sebagai_str()).join(", ")
        )));
    };
    let peran: Peran = *peran;

    let prodi_id = if b.kode_prodi.is_empty() {
        None
    } else {
        Some(
            sqlx::query_scalar!("SELECT id FROM prodi WHERE kode = $1", b.kode_prodi)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| tolak(format!("kode_prodi \"{}\" tidak dikenal", b.kode_prodi)))?,
        )
    };

    let mut keterangan: Vec<String> = Vec::new();
    let ada = sqlx::query!(
        r#"SELECT id, nama, tipe::text AS "tipe!", aktif FROM pengguna WHERE lower(email) = $1"#,
        b.email
    )
    .fetch_optional(&mut *tx)
    .await?;
    let (pengguna_id, nama) = match ada {
        Some(u) if u.tipe != "kampus" => {
            return Err(tolak("email ini dipakai akun mitra; gunakan email kampus"))
        }
        Some(u) if !u.aktif => return Err(tolak("akun dengan email ini nonaktif")),
        Some(u) => {
            if u.nama != b.nama {
                keterangan.push(format!("nama tersimpan dipertahankan: {}", u.nama));
            }
            (u.id, u.nama)
        }
        None => {
            let id: Uuid = sqlx::query_scalar!(
                "INSERT INTO pengguna (tipe, nama, email) VALUES ('kampus', $1, $2) RETURNING id",
                b.nama,
                b.email
            )
            .fetch_one(&mut *tx)
            .await?;
            audit::catat(
                tx,
                konteks,
                Entri {
                    aksi: "daftarkan_pengguna",
                    entitas: "pengguna",
                    entitas_id: Some(id),
                    peran: Some(Peran::BiroIt),
                    nilai_lama: None,
                    nilai_baru: Some(json!({ "sumber": "impor_csv", "tipe": "kampus" })),
                    alasan: None,
                },
            )
            .await?;
            keterangan.push("pengguna baru didaftarkan".into());
            (id, b.nama.clone())
        }
    };

    if peran == Peran::DosenPembimbing {
        let Some(prodi) = prodi_id else {
            return Err(tolak("dosen_pembimbing wajib mengisi kode_prodi"));
        };
        if siapkan_dosen(tx, konteks, pengguna_id, &nama, prodi, &b.nidn).await? {
            keterangan.push("data dosen dicatat".into());
        }
    } else if !b.nidn.is_empty() {
        return Err(tolak("nidn hanya diisi pada baris dosen_pembimbing"));
    }

    let baru = PeranBaru {
        peran,
        prodi_id,
        fakultas: Some(b.fakultas.clone()).filter(|f| !f.is_empty()),
        berlaku_mulai: tanggal(Some(&b.berlaku_mulai), "berlaku_mulai")?,
        berlaku_sampai: tanggal(Some(&b.berlaku_sampai), "berlaku_sampai")?,
    };
    keterangan.push(
        match peran::beri(tx, konteks, pelaku, pengguna_id, &baru).await? {
            HasilBeri::Ditambahkan(_) => "peran ditambahkan",
            HasilBeri::DiaktifkanKembali(_) => "peran diaktifkan kembali",
            HasilBeri::Tetap(_) => "peran sudah ada, tidak berubah",
        }
        .into(),
    );
    let mut teks = keterangan.join("; ");
    if let Some(awal) = teks.get(..1) {
        teks = awal.to_uppercase() + &teks[1..];
    }
    Ok(BarisDiterima {
        nomor: b.nomor,
        email: b.email.clone(),
        peran: peran.label(),
        keterangan: teks,
    })
}

/// Memastikan akun punya baris `dosen`. Mengembalikan `true` bila ada yang dicatat.
async fn siapkan_dosen(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna_id: Uuid,
    nama: &str,
    prodi_id: Uuid,
    nidn: &str,
) -> Result<bool, GalatApi> {
    if !nidn.is_empty() && (nidn.len() > 30 || !nidn.chars().all(|c| c.is_ascii_alphanumeric())) {
        return Err(tolak("nidn hanya huruf dan angka, maksimal 30 karakter"));
    }
    let milik = sqlx::query_scalar!("SELECT nidn FROM dosen WHERE pengguna_id = $1", pengguna_id)
        .fetch_optional(&mut *tx)
        .await?;
    if let Some(tersimpan) = milik {
        return if nidn.is_empty() || nidn == tersimpan {
            Ok(false)
        } else {
            Err(tolak(format!(
                "akun ini sudah tercatat dengan NIDN {tersimpan}"
            )))
        };
    }
    if nidn.is_empty() {
        return Err(tolak("nidn wajib diisi untuk dosen yang belum terdaftar"));
    }
    let id = match sqlx::query!(
        "SELECT id, pengguna_id FROM dosen WHERE nidn = $1 FOR UPDATE",
        nidn
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        Some(d) if d.pengguna_id.is_some() => {
            return Err(tolak(format!("NIDN {nidn} sudah dipakai akun lain")))
        }
        Some(d) => {
            sqlx::query!(
                "UPDATE dosen SET pengguna_id = $2 WHERE id = $1",
                d.id,
                pengguna_id
            )
            .execute(&mut *tx)
            .await?;
            d.id
        }
        None => {
            sqlx::query_scalar!(
                "INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id) VALUES ($1, $2, $3, $4) RETURNING id",
                nidn,
                nama,
                prodi_id,
                pengguna_id
            )
            .fetch_one(&mut *tx)
            .await?
        }
    };
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: "catat_dosen",
            entitas: "dosen",
            entitas_id: Some(id),
            peran: Some(Peran::BiroIt),
            nilai_lama: None,
            nilai_baru: Some(json!({ "pengguna_id": pengguna_id, "nidn": nidn })),
            alasan: None,
        },
    )
    .await?;
    Ok(true)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterImpor {
    pub mode: ModeImpor,
}

/// Impor CSV dosen dan pejabat: `mode=pratinjau` tidak menyimpan apa pun; `mode=terapkan` menyimpan baris yang lolos.
#[utoipa::path(post, path = "/api/pengguna/impor", operation_id = "pengguna_impor", params(ParameterImpor),
    request_body(content = String, content_type = "text/csv"), responses(
    (status = 200, body = HasilImporPengguna),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Hanya Biro IT"),
    (status = 413, body = crate::error::BodyGalat, description = "Berkas terlalu besar"),
    (status = 422, body = crate::error::BodyGalat, description = "Berkas bukan CSV yang sah"),
))]
pub async fn impor(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Query(q): Query<ParameterImpor>,
    isi: Bytes,
) -> Result<Json<HasilImporPengguna>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::BiroIt])?;
    let teks = std::str::from_utf8(&isi)
        .map_err(|_| tolak("Berkas bukan CSV UTF-8. Ekspor ulang sebagai CSV UTF-8."))?;
    let baris = urai(teks)?;

    let mut tx = status.db.begin().await?;
    // Satu impor pada satu waktu.
    sqlx::query!("SELECT pg_advisory_xact_lock(7305102)")
        .execute(&mut *tx)
        .await?;
    let mut hasil = HasilImporPengguna {
        diterapkan: q.mode == ModeImpor::Terapkan,
        diterima: Vec::new(),
        ditolak: Vec::new(),
    };
    for b in baris {
        let b = match b {
            Ok(b) => b,
            Err(d) => {
                hasil.ditolak.push(d);
                continue;
            }
        };
        let mut titik = (*tx).begin().await?;
        match terapkan_baris(&mut titik, &konteks, &pengguna, &b).await {
            Ok(d) => {
                titik.commit().await?;
                hasil.diterima.push(d);
            }
            // Kesalahan isi baris dilaporkan; kegagalan server atau database menghentikan seluruh impor.
            Err(e) if e.status().is_client_error() => {
                titik.rollback().await?;
                hasil.ditolak.push(BarisDitolak {
                    nomor: b.nomor,
                    alasan: e.pesan(),
                });
            }
            Err(e) => return Err(e),
        }
    }
    if hasil.diterapkan {
        audit::catat(
            &mut tx,
            &konteks,
            Entri {
                aksi: "impor_pengguna",
                entitas: "pengguna",
                entitas_id: None,
                peran: Some(Peran::BiroIt),
                nilai_lama: None,
                nilai_baru: Some(
                    json!({ "diterima": hasil.diterima.len(), "ditolak": hasil.ditolak.len() }),
                ),
                alasan: None,
            },
        )
        .await?;
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(Json(hasil))
}
