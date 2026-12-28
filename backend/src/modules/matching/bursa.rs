//! Bursa lowongan: satu tempat mahasiswa mencari dan membandingkan lowongan yang tayang, juga sebelum mendaftar.
//! Hanya membaca. Memilih tetap lewat satu pintu, `PUT /api/berkas/{id}/preferensi` (maksimal 3); tidak ada lamaran.
//! Kecocokan memakai perhitungan yang sama dengan rekomendasi untuk Staf Biro (`kecocokan::nilai`), tanpa bonus pilihan.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use super::{
    kecocokan::{self, Lowongan},
    preferensi::status_boleh,
    rekomendasi::muat_profil,
};
use crate::{
    app::Status,
    auth::Pengguna,
    error::{BodyGalat, GalatApi},
    modules::{
        berkas::pendaftaran::{berkas_terkini, mahasiswa_saya},
        presensi::jadwal::{self, SlotJadwal},
    },
};

const UKURAN_BAWAAN: usize = 10;
const UKURAN_MAKS: usize = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UrutanBursa {
    /// Skor kecocokan tertinggi lebih dulu.
    #[default]
    Cocok,
    /// Lowongan terbaru lebih dulu.
    Terbaru,
    /// Uang saku tertinggi lebih dulu; yang belum diumumkan di akhir.
    UangSaku,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterBursa {
    /// Mulai dari 1.
    pub halaman: Option<usize>,
    /// 1 sampai 50 (bawaan 10).
    pub ukuran: Option<usize>,
    /// Setiap kata harus muncul di posisi, mitra, kompetensi, deskripsi, atau lokasi.
    pub cari: Option<String>,
    /// Batasi pada satu program (skema dan periode).
    pub program_id: Option<Uuid>,
    /// Batasi pada satu lokasi dari `pilihan_lokasi`.
    pub lokasi: Option<String>,
    /// Hanya yang uang sakunya diumumkan dan lebih dari nol.
    #[serde(default)]
    pub ada_uang_saku: bool,
    /// Hanya yang bisa Anda jadikan preferensi sekarang.
    #[serde(default)]
    pub bisa_dipilih: bool,
    pub urut: Option<UrutanBursa>,
}

#[derive(Serialize, ToSchema)]
pub struct TitikBursa {
    pub nama: String,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: i32,
}

#[derive(Serialize, ToSchema)]
pub struct LowonganBursa {
    pub id: Uuid,
    pub judul: String,
    pub mitra: String,
    pub program_id: Uuid,
    pub skema: String,
    pub periode: String,
    pub lokasi: Option<String>,
    pub deskripsi: Option<String>,
    pub kompetensi: Option<String>,
    pub kuota: i32,
    /// Kuota dikurangi mahasiswa yang sudah ditempatkan.
    pub sisa_kuota: i64,
    /// Rupiah per bulan; kosong bila mitra belum mengumumkannya.
    pub uang_saku: Option<i64>,
    pub jadwal_kerja: Option<Vec<SlotJadwal>>,
    /// Titik absen yang sudah diverifikasi Biro Immersion.
    pub titik: Vec<TitikBursa>,
    /// 0 sampai 100. Hanya petunjuk; keputusan ada pada mitra dan Biro Immersion.
    pub skor: u8,
    /// Kata dari minat dan motivasi Anda yang muncul di lowongan ini.
    pub istilah_minat: Vec<String>,
    /// Kata dari CPL prodi Anda yang muncul di lowongan ini.
    pub istilah_cpl: Vec<String>,
    /// Mengapa lowongan ini belum bisa dijadikan preferensi dan apa langkahnya; kosong bila sudah bisa.
    pub alasan_belum_bisa: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ProgramBursa {
    pub id: Uuid,
    pub skema: String,
    pub periode: String,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanBursa {
    pub lowongan: Vec<LowonganBursa>,
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
    /// Isi saringan, dari semua lowongan yang tayang.
    pub pilihan_program: Vec<ProgramBursa>,
    pub pilihan_lokasi: Vec<String>,
    /// Berkas Anda yang terkini; kosong bila belum mendaftar.
    pub berkas_id: Option<Uuid>,
    /// Anda belum ditempatkan: belum mendaftar, atau berkas Anda masih Draf sampai Matching.
    pub masih_memilih: bool,
    /// Minat atau motivasi sudah diisi di formulir pendaftaran, sehingga kecocokan tidak hanya dari CPL prodi.
    pub minat_terisi: bool,
}

struct BerkasSaya {
    status: String,
    program_id: Option<Uuid>,
    skema: Option<String>,
}

fn alasan(b: Option<&BerkasSaya>, program: Uuid) -> Option<String> {
    let Some(b) = b else {
        return Some("Mulai pendaftaran di Berkas Saya lebih dulu. Lowongan bisa dipilih setelah berkas Anda Eligible.".into());
    };
    match b.status.as_str() {
        "draf" | "diajukan" | "terverifikasi" => Some(
            "Lowongan bisa dipilih setelah berkas Anda Eligible. Pantau statusnya di Berkas Saya."
                .into(),
        ),
        s if !status_boleh(s) => Some(
            "Tahap memilih lowongan untuk berkas Anda sudah lewat. Lihat posisinya di Berkas Saya."
                .into(),
        ),
        _ if b.program_id != Some(program) => Some(format!(
            "Lowongan ini untuk program lain. Berkas Anda terdaftar di {}.",
            b.skema.as_deref().unwrap_or("program yang belum dipilih")
        )),
        _ => None,
    }
}

/// Lowongan yang sedang tayang beserta kecocokannya dengan Anda. Hanya untuk mahasiswa.
#[utoipa::path(get, path = "/api/lowongan/bursa", operation_id = "lowongan_bursa", params(ParameterBursa), responses(
    (status = 200, body = HalamanBursa),
    (status = 401, body = BodyGalat, description = "Belum masuk"),
    (status = 403, body = BodyGalat, description = "Bukan mahasiswa, atau akun belum tertaut ke SIAKAD"),
))]
pub async fn bursa(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterBursa>,
) -> Result<Json<HalamanBursa>, GalatApi> {
    let mahasiswa = mahasiswa_saya(&status, &pengguna).await?.id;
    let berkas_id = berkas_terkini(&status.db, mahasiswa).await?;
    let berkas = match berkas_id {
        Some(id) => Some(
            sqlx::query_as!(
                BerkasSaya,
                r#"SELECT b.status::text AS "status!", b.program_id AS "program_id?", s.nama AS "skema?"
                   FROM berkas_immersion b
                   LEFT JOIN program pr ON pr.id = b.program_id LEFT JOIN skema s ON s.id = pr.skema_id
                   WHERE b.id = $1"#,
                id
            )
            .fetch_one(&status.db)
            .await?,
        ),
        None => None,
    };
    let prodi = sqlx::query_scalar!(
        "SELECT prodi_id FROM mahasiswa_siakad WHERE id = $1",
        mahasiswa
    )
    .fetch_one(&status.db)
    .await?;
    let profil = muat_profil(&status.db, berkas_id, prodi).await?;

    let baris = sqlx::query!(
        r#"SELECT l.id, l.judul, m.nama AS mitra, l.program_id, s.nama AS skema, pe.nama AS periode, l.lokasi,
                  l.deskripsi, l.kompetensi, l.kuota, l.uang_saku::int8 AS "uang_saku?", l.jadwal_kerja AS "jadwal_kerja?",
                  l.kuota - (SELECT count(*) FROM penempatan pn WHERE pn.lowongan_id = l.id AND pn.status = 'aktif') AS "sisa!"
           FROM lowongan l
           JOIN mitra m ON m.id = l.mitra_id
           JOIN program pr ON pr.id = l.program_id
           JOIN skema s ON s.id = pr.skema_id
           JOIN periode pe ON pe.id = pr.periode_id
           WHERE lowongan_tayang(l.id) AND pe.tanggal_tutup >= (now() AT TIME ZONE 'Asia/Jakarta')::date
           ORDER BY l.dibuat_pada DESC, l.id"#
    )
    .fetch_all(&status.db)
    .await?;

    let pilihan_program: BTreeMap<(String, String), Uuid> = baris
        .iter()
        .map(|l| ((l.skema.clone(), l.periode.clone()), l.program_id))
        .collect();
    let pilihan_lokasi: BTreeSet<String> = baris.iter().filter_map(|l| l.lokasi.clone()).collect();

    let kata: Vec<String> = q
        .cari
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let mut cocok: Vec<LowonganBursa> = baris
        .into_iter()
        .filter(|l| q.program_id.is_none_or(|p| p == l.program_id))
        .filter(|l| {
            q.lokasi
                .as_deref()
                .filter(|x| !x.is_empty())
                .is_none_or(|x| l.lokasi.as_deref() == Some(x))
        })
        .filter(|l| !q.ada_uang_saku || l.uang_saku.is_some_and(|u| u > 0))
        .filter(|l| {
            let teks = [
                Some(l.judul.as_str()),
                Some(l.mitra.as_str()),
                l.kompetensi.as_deref(),
                l.deskripsi.as_deref(),
                l.lokasi.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
            kata.iter().all(|k| teks.contains(k))
        })
        .map(|l| {
            let h = kecocokan::nilai(
                &profil.sebagai_mahasiswa(),
                &Lowongan {
                    judul: &l.judul,
                    deskripsi: l.deskripsi.as_deref(),
                    kompetensi: l.kompetensi.as_deref(),
                },
                None,
            );
            LowonganBursa {
                alasan_belum_bisa: alasan(berkas.as_ref(), l.program_id),
                id: l.id,
                judul: l.judul,
                mitra: l.mitra,
                program_id: l.program_id,
                skema: l.skema,
                periode: l.periode,
                lokasi: l.lokasi,
                deskripsi: l.deskripsi,
                kompetensi: l.kompetensi,
                kuota: l.kuota,
                sisa_kuota: l.sisa,
                uang_saku: l.uang_saku,
                jadwal_kerja: l.jadwal_kerja.as_ref().and_then(jadwal::dari_json),
                titik: Vec::new(),
                skor: h.skor,
                istilah_minat: h.istilah_minat,
                istilah_cpl: h.istilah_cpl,
            }
        })
        .filter(|l| !q.bisa_dipilih || l.alasan_belum_bisa.is_none())
        .collect();
    // Urutan dari basis data sudah terbaru lebih dulu, dan pengurutan ini stabil.
    match q.urut.unwrap_or_default() {
        UrutanBursa::Cocok => cocok.sort_by_key(|l| std::cmp::Reverse(l.skor)),
        UrutanBursa::Terbaru => {}
        UrutanBursa::UangSaku => cocok.sort_by_key(|l| std::cmp::Reverse(l.uang_saku)),
    }

    let total = cocok.len() as i64;
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);
    let mut lowongan: Vec<LowonganBursa> = cocok
        .into_iter()
        .skip((halaman - 1).saturating_mul(ukuran))
        .take(ukuran)
        .collect();
    let ids: Vec<Uuid> = lowongan.iter().map(|l| l.id).collect();
    let mut titik: HashMap<Uuid, Vec<TitikBursa>> = HashMap::new();
    for t in sqlx::query!(
        r#"SELECT lowongan_id, nama, latitude::float8 AS "latitude!", longitude::float8 AS "longitude!", radius_m
           FROM titik_absen WHERE lowongan_id = ANY($1) AND diverifikasi_pada IS NOT NULL ORDER BY nama, id"#,
        &ids
    )
    .fetch_all(&status.db)
    .await?
    {
        titik.entry(t.lowongan_id).or_default().push(TitikBursa {
            nama: t.nama,
            latitude: t.latitude,
            longitude: t.longitude,
            radius_m: t.radius_m,
        });
    }
    for l in &mut lowongan {
        l.titik = titik.remove(&l.id).unwrap_or_default();
    }

    Ok(Json(HalamanBursa {
        lowongan,
        total,
        halaman: halaman as i64,
        ukuran: ukuran as i64,
        pilihan_program: pilihan_program
            .into_iter()
            .map(|((skema, periode), id)| ProgramBursa { id, skema, periode })
            .collect(),
        pilihan_lokasi: pilihan_lokasi.into_iter().collect(),
        berkas_id,
        masih_memilih: berkas.as_ref().is_none_or(|b| {
            status_boleh(&b.status)
                || matches!(b.status.as_str(), "draf" | "diajukan" | "terverifikasi")
        }),
        minat_terisi: profil.minat_terisi(),
    }))
}
