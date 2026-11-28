//! Bagian pendaftaran pada detail Berkas (M4): data akademik dari SIAKAD (hanya baca), isian formulir,
//! dokumen wajib menurut Aturan Skema, dan hasil cek eligibilitas. Satu endpoint detail untuk mahasiswa
//! maupun peninjau (`GET /api/berkas/{id}`); tidak ada endpoint kedua untuk data yang sama.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{types::Uuid, PgPool};
use utoipa::ToSchema;

use crate::{
    auth::{ObjekBerkas, Pengguna, Peran},
    error::GalatApi,
    workflow::{prasyarat, tenggat, StatusBerkas},
};

pub const MAKS_MINAT: usize = 500;
pub const MAKS_MOTIVASI: usize = 3000;

/// Isian formulir pendaftaran. Sengaja tanpa IPK/SKS/semester: data akademik hanya dari SIAKAD.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct IsianBerkas {
    /// Bidang atau topik yang diminati.
    pub minat: Option<String>,
    /// Alasan dan tujuan mengikuti Immersion.
    pub motivasi: Option<String>,
}

/// Data akademik apa adanya dari cermin SIAKAD. Tidak pernah diisi atau diubah pengguna.
#[derive(Serialize, ToSchema)]
pub struct DataAkademik {
    pub ipk: f64,
    pub sks_lulus: i16,
    pub semester: i16,
    pub status_aktif: bool,
    /// Waktu sinkron SIAKAD terakhir (WIB), `YYYY-MM-DDTHH:MM:SS`.
    pub disinkronkan_pada: String,
}

#[derive(Serialize, ToSchema)]
pub struct DokumenWajib {
    pub jenis: String,
    /// `belum`, `menunggu`, `terverifikasi`, atau `ditolak` (versi terbaru dokumen jenis ini).
    pub status: String,
    pub dokumen_id: Option<Uuid>,
    pub nama_asli: Option<String>,
    pub ukuran_byte: Option<i32>,
    pub versi: Option<i32>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilSyaratDto {
    pub kunci: String,
    /// Teks untuk ditampilkan.
    pub label: String,
    pub lolos: bool,
    pub nilai_dibaca: Option<String>,
    pub nilai_syarat: Option<String>,
    /// Penjelasan bila tidak lolos.
    pub keterangan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct DetailPendaftaran {
    pub skema: Option<String>,
    pub akademik: DataAkademik,
    pub isian: IsianBerkas,
    pub dokumen_wajib: Vec<DokumenWajib>,
    pub eligibilitas: Vec<HasilSyaratDto>,
    /// `true` = dihitung sekarang dari SIAKAD (berkas masih draf); `false` = catatan saat diajukan/divalidasi.
    pub eligibilitas_langsung: bool,
    /// Waktu catatan eligibilitas disimpan (WIB); kosong bila dihitung langsung.
    pub eligibilitas_dicek_pada: Option<String>,
    /// Pemilik berkas boleh mengisi formulir dan mengunggah dokumen: hanya saat berstatus draf.
    pub boleh_ubah: bool,
    /// Alasan pengembalian terakhir bila berkas kembali ke draf untuk revisi.
    pub alasan_pengembalian: Option<String>,
    /// Tanggal terakhir (TTTT-BB-HH, sampai 23.59 WIB) mengajukan ulang berkas yang dikembalikan. Lewat tanggal ini,
    /// atau bila pendaftaran program ditutup lebih dulu, berkas menjadi Kedaluwarsa.
    pub tenggat_revisi: Option<String>,
    /// Alasan penolakan bila berkas Tidak Lolos karena aksi `tolak` (Staf Biro atau Kaprodi). Kosong untuk
    /// pencoretan pada paket Gate.
    pub alasan_penolakan: Option<String>,
}

pub fn label_syarat(kunci: &str) -> String {
    match kunci {
        "status_aktif" => "Status aktif di SIAKAD",
        "ipk_minimum" => "IPK minimum",
        "sks_lulus_minimum" => "SKS lulus minimum",
        "semester_minimum" => "Semester minimum",
        "aturan_skema" => "Aturan Skema",
        lain => lain,
    }
    .to_string()
}

/// Peran yang tidak berurusan dengan data pendaftaran mahasiswa (mitra dan kerja sama).
pub(crate) fn boleh_lihat_data_pendaftaran(pengguna: &Pengguna) -> bool {
    pengguna.peran.iter().any(|p| {
        !matches!(
            p.peran,
            Peran::PicMitra | Peran::MentorMitra | Peran::BiroKerjaSama | Peran::BiroIt
        )
    })
}

pub fn isian_dari_json(v: &Value) -> IsianBerkas {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

pub async fn muat(
    db: &PgPool,
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
    berkas_id: Uuid,
    mahasiswa_id: Uuid,
    program_id: Option<Uuid>,
    status: StatusBerkas,
) -> Result<Option<DetailPendaftaran>, GalatApi> {
    if !boleh_lihat_data_pendaftaran(pengguna) {
        return Ok(None);
    }

    let m = sqlx::query!(
        r#"SELECT ipk::float8 AS "ipk!", sks_lulus, semester, status_aktif,
                  to_char(disinkronkan_pada AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD"T"HH24:MI:SS') AS "disinkronkan_pada!"
           FROM mahasiswa_siakad WHERE id = $1"#,
        mahasiswa_id
    )
    .fetch_one(db)
    .await?;

    let isian = sqlx::query_scalar!(
        "SELECT isi FROM isian_berkas WHERE berkas_id = $1",
        berkas_id
    )
    .fetch_optional(db)
    .await?
    .map(|v| isian_dari_json(&v))
    .unwrap_or_default();

    let (skema, dokumen_wajib) = match program_id {
        Some(p) => {
            let a = sqlx::query!(
                "SELECT s.nama AS skema, a.dokumen_wajib
                 FROM program p JOIN skema s ON s.id = p.skema_id
                 JOIN aturan_skema a ON a.id = p.aturan_skema_id
                 WHERE p.id = $1",
                p
            )
            .fetch_one(db)
            .await?;
            let jenis: Vec<String> = serde_json::from_value(a.dokumen_wajib).unwrap_or_default();
            let ada = sqlx::query!(
                r#"SELECT DISTINCT ON (jenis) jenis, id, nama_asli, ukuran_byte, versi, status_verifikasi::text AS "status!"
                   FROM dokumen_berkas WHERE berkas_id = $1 ORDER BY jenis, versi DESC"#,
                berkas_id
            )
            .fetch_all(db)
            .await?;
            let daftar = jenis
                .into_iter()
                .map(|j| match ada.iter().find(|d| d.jenis == j) {
                    Some(d) => DokumenWajib {
                        jenis: j,
                        status: d.status.clone(),
                        dokumen_id: Some(d.id),
                        nama_asli: Some(d.nama_asli.clone()),
                        ukuran_byte: Some(d.ukuran_byte),
                        versi: Some(d.versi),
                    },
                    None => DokumenWajib {
                        jenis: j,
                        status: "belum".into(),
                        dokumen_id: None,
                        nama_asli: None,
                        ukuran_byte: None,
                        versi: None,
                    },
                })
                .collect();
            (Some(a.skema), daftar)
        }
        None => (None, Vec::new()),
    };

    let pemilik = objek.mahasiswa_pengguna_id == Some(pengguna.id)
        && pengguna.peran.iter().any(|p| p.peran == Peran::Mahasiswa);

    let langsung = status == StatusBerkas::Draf && program_id.is_some();
    let (eligibilitas, dicek_pada) = if let (true, Some(p)) = (langsung, program_id) {
        let mut sambungan = db.acquire().await?;
        let mut hasil = prasyarat::hitung_syarat(&mut sambungan, mahasiswa_id, p).await?;
        if pemilik {
            // Pemilik mendapat pesan yang menjelaskan posisinya; peninjau dan paket gate memakai kalimat netral.
            let minimum = sqlx::query_scalar!(
                "SELECT pe.min_sks_lulus FROM program pr JOIN periode pe ON pe.id = pr.periode_id WHERE pr.id = $1",
                p
            )
            .fetch_one(&mut *sambungan)
            .await?;
            if i32::from(m.sks_lulus) < minimum {
                for h in hasil.iter_mut().filter(|h| h.kunci == "sks_lulus_minimum") {
                    h.pesan = Some(prasyarat::pesan_sks_pemilik(m.sks_lulus, minimum));
                }
            }
        }
        let dto = hasil
            .into_iter()
            .map(|h| HasilSyaratDto {
                label: label_syarat(&h.kunci),
                kunci: h.kunci,
                lolos: h.lolos,
                nilai_dibaca: h.nilai_dibaca,
                nilai_syarat: h.nilai_syarat,
                keterangan: h.pesan,
            })
            .collect();
        (dto, None)
    } else {
        let baris = sqlx::query!(
            r#"SELECT kunci, lolos, nilai_dibaca, nilai_syarat, keterangan,
                      to_char(dicek_pada AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD"T"HH24:MI:SS') AS "dicek_pada!"
               FROM hasil_eligibilitas WHERE berkas_id = $1 ORDER BY kunci"#,
            berkas_id
        )
        .fetch_all(db)
        .await?;
        let waktu = baris.first().map(|b| b.dicek_pada.clone());
        let dto = baris
            .into_iter()
            .map(|b| HasilSyaratDto {
                label: label_syarat(&b.kunci),
                kunci: b.kunci,
                lolos: b.lolos,
                nilai_dibaca: b.nilai_dibaca,
                nilai_syarat: b.nilai_syarat,
                keterangan: b.keterangan,
            })
            .collect();
        (dto, waktu)
    };

    // Catatan perubahan terakhir: sumber alasan pengembalian (draf) dan alasan penolakan (tidak lolos).
    let terakhir = if matches!(status, StatusBerkas::Draf | StatusBerkas::TidakLolos) {
        sqlx::query!(
            r#"SELECT aksi, alasan, (waktu AT TIME ZONE 'Asia/Jakarta')::date AS "tanggal!" FROM riwayat_status
             WHERE entitas = 'berkas_immersion' AND entitas_id = $1 ORDER BY id DESC LIMIT 1"#,
            berkas_id
        )
        .fetch_optional(db)
        .await?
    } else {
        None
    };
    let (pengembalian, penolakan) = match terakhir {
        Some(r) if r.aksi == "kembalikan" => (Some(r), None),
        Some(r) if r.aksi == "tolak" => (None, r.alasan),
        _ => (None, None),
    };
    let tenggat_revisi = pengembalian
        .as_ref()
        .map(|r| tenggat::tenggat_revisi(r.tanggal).to_string());
    let alasan_pengembalian = pengembalian.and_then(|r| r.alasan);

    Ok(Some(DetailPendaftaran {
        skema,
        akademik: DataAkademik {
            ipk: m.ipk,
            sks_lulus: m.sks_lulus,
            semester: m.semester,
            status_aktif: m.status_aktif,
            disinkronkan_pada: m.disinkronkan_pada,
        },
        isian,
        dokumen_wajib,
        eligibilitas,
        eligibilitas_langsung: langsung,
        eligibilitas_dicek_pada: dicek_pada,
        boleh_ubah: pemilik && status == StatusBerkas::Draf,
        alasan_pengembalian,
        tenggat_revisi,
        alasan_penolakan: penolakan,
    }))
}
