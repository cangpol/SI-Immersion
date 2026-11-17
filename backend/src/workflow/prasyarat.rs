//! Prasyarat sebuah aksi, dibaca dari Aturan Skema program berkas (`aturan_skema`). Tidak ada `if skema == ...`:
//! perbedaan antarskema hanya ada pada isi aturan.
//!
//! Format `syarat_eligibilitas` (jsonb): `{ "ipk_minimum": 2.75, "sks_lulus_minimum": 100, "semester_minimum": 5 }`
//! dan `dokumen_wajib`: `["cv", "portofolio"]`. Kunci syarat yang belum dikenal membuat aksi DITOLAK
//! (gagal tertutup): syarat yang tidak bisa diperiksa tidak boleh dianggap lulus.

use serde_json::Value;
use sqlx::{types::Uuid, PgConnection};

use super::aksi::Aksi;
use crate::error::GalatApi;

fn koma(n: f64) -> String {
    format!("{n}").replace('.', ",")
}

fn dua_desimal(n: f64) -> String {
    format!("{n:.2}").replace('.', ",")
}

fn lebih_kecil(nilai: f64, minimum: f64) -> bool {
    // Dibulatkan ke dua desimal agar perbandingan IPK tidak terganggu galat pecahan biner.
    (nilai * 100.0).round() < (minimum * 100.0).round()
}

/// Hasil pemeriksaan satu syarat eligibilitas. Pesan hanya ada bila syarat tidak terpenuhi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasilSyarat {
    /// `status_aktif`, `ipk_minimum`, `sks_lulus_minimum`, `semester_minimum`, atau kunci lain dari Aturan Skema.
    pub kunci: String,
    pub lolos: bool,
    /// Nilai mahasiswa yang dibaca dari SIAKAD, sudah berformat (desimal koma).
    pub nilai_dibaca: Option<String>,
    /// Nilai minimum menurut Aturan Skema.
    pub nilai_syarat: Option<String>,
    pub pesan: Option<String>,
}

fn gagal(kunci: &str, pesan: String) -> HasilSyarat {
    HasilSyarat {
        kunci: kunci.into(),
        lolos: false,
        nilai_dibaca: None,
        nilai_syarat: None,
        pesan: Some(pesan),
    }
}

/// Menghitung semua syarat akademik dari SIAKAD (cermin) dan Aturan Skema program. Tidak mengubah apa pun.
/// Satu-satunya tempat aturan eligibilitas dihitung: dipakai pemeriksaan aksi DAN tampilan ke pengguna.
pub async fn hitung_syarat(
    koneksi: &mut PgConnection,
    mahasiswa_id: Uuid,
    program_id: Uuid,
) -> Result<Vec<HasilSyarat>, GalatApi> {
    let aturan = sqlx::query!(
        "SELECT a.syarat_eligibilitas
         FROM program p JOIN aturan_skema a ON a.id = p.aturan_skema_id
         WHERE p.id = $1",
        program_id
    )
    .fetch_one(&mut *koneksi)
    .await?;
    let m = sqlx::query!(
        r#"SELECT ipk::float8 AS "ipk!", sks_lulus, semester, status_aktif
           FROM mahasiswa_siakad WHERE id = $1"#,
        mahasiswa_id
    )
    .fetch_one(&mut *koneksi)
    .await?;

    let mut hasil = vec![HasilSyarat {
        kunci: "status_aktif".into(),
        lolos: m.status_aktif,
        nilai_dibaca: Some(
            if m.status_aktif {
                "aktif"
            } else {
                "tidak aktif"
            }
            .into(),
        ),
        nilai_syarat: Some("aktif".into()),
        pesan: (!m.status_aktif).then(|| "mahasiswa tidak berstatus aktif di SIAKAD".into()),
    }];
    match &aturan.syarat_eligibilitas {
        Value::Object(syarat) => {
            for (kunci, nilai) in syarat {
                let Some(minimum) = nilai.as_f64() else {
                    hasil.push(gagal(
                        kunci,
                        format!("syarat \"{kunci}\" pada Aturan Skema bukan angka"),
                    ));
                    continue;
                };
                let (dibaca, syarat_teks, lolos, pesan_kurang) = match kunci.as_str() {
                    "ipk_minimum" => (
                        dua_desimal(m.ipk),
                        dua_desimal(minimum),
                        !lebih_kecil(m.ipk, minimum),
                        format!("IPK {} kurang dari minimum {}", koma(m.ipk), koma(minimum)),
                    ),
                    "sks_lulus_minimum" => (
                        m.sks_lulus.to_string(),
                        koma(minimum),
                        f64::from(m.sks_lulus) >= minimum,
                        format!(
                            "SKS lulus {} kurang dari minimum {}",
                            m.sks_lulus,
                            koma(minimum)
                        ),
                    ),
                    "semester_minimum" => (
                        m.semester.to_string(),
                        koma(minimum),
                        f64::from(m.semester) >= minimum,
                        format!(
                            "semester {} kurang dari minimum {}",
                            m.semester,
                            koma(minimum)
                        ),
                    ),
                    lain => {
                        hasil.push(gagal(
                            lain,
                            format!(
                                "syarat \"{lain}\" pada Aturan Skema belum dapat diperiksa otomatis; hubungi Biro Layanan Immersion"
                            ),
                        ));
                        continue;
                    }
                };
                hasil.push(HasilSyarat {
                    kunci: kunci.clone(),
                    lolos,
                    nilai_dibaca: Some(dibaca),
                    nilai_syarat: Some(syarat_teks),
                    pesan: (!lolos).then_some(pesan_kurang),
                });
            }
        }
        _ => hasil.push(gagal(
            "aturan_skema",
            "Aturan Skema salah format pada syarat eligibilitas".into(),
        )),
    }
    Ok(hasil)
}

/// Menyimpan hasil per syarat sebagai catatan terakhir berkas ini (menggantikan hasil sebelumnya).
pub async fn simpan_syarat(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
    hasil: &[HasilSyarat],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM hasil_eligibilitas WHERE berkas_id = $1",
        berkas_id
    )
    .execute(&mut *koneksi)
    .await?;
    for h in hasil {
        sqlx::query!(
            "INSERT INTO hasil_eligibilitas (berkas_id, kunci, lolos, nilai_dibaca, nilai_syarat, keterangan)
             VALUES ($1, $2, $3, $4, $5, $6)",
            berkas_id,
            h.kunci,
            h.lolos,
            h.nilai_dibaca,
            h.nilai_syarat,
            h.pesan
        )
        .execute(&mut *koneksi)
        .await?;
    }
    Ok(())
}

/// Memeriksa prasyarat `aksi` untuk berkas ini. Mengembalikan 422 berisi SEMUA syarat yang belum terpenuhi.
/// Pada `ajukan` dan `setujui_eligibilitas` yang lolos, hasil per syarat disimpan (catatan eligibilitas berkas).
pub async fn periksa_prasyarat(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
    mahasiswa_id: Uuid,
    program_id: Option<Uuid>,
    aksi: Aksi,
) -> Result<(), GalatApi> {
    let cek_dokumen = matches!(aksi, Aksi::Ajukan | Aksi::Verifikasi);
    let cek_akademik = matches!(aksi, Aksi::Ajukan | Aksi::SetujuiEligibilitas);
    // Prasyarat `selesaikan` (jam, logbook, kehadiran) menunggu modul pelaksanaan; belum ada data yang bisa diperiksa.
    if !cek_dokumen && !cek_akademik {
        return Ok(());
    }

    let Some(program_id) = program_id else {
        return Err(GalatApi::PrasyaratBelumTerpenuhi(vec![
            "belum memilih program (skema) Immersion".into(),
        ]));
    };

    let aturan = sqlx::query!(
        "SELECT a.dokumen_wajib
         FROM program p JOIN aturan_skema a ON a.id = p.aturan_skema_id
         WHERE p.id = $1",
        program_id
    )
    .fetch_one(&mut *koneksi)
    .await?;

    let mut belum: Vec<String> = Vec::new();

    if cek_dokumen {
        let Value::Array(wajib) = &aturan.dokumen_wajib else {
            return Err(GalatApi::PrasyaratBelumTerpenuhi(vec![
                "Aturan Skema salah format pada daftar dokumen wajib; hubungi Biro Layanan Immersion".into(),
            ]));
        };
        let ada: Vec<String> = sqlx::query_scalar!(
            "SELECT jenis FROM dokumen_berkas WHERE berkas_id = $1 AND status_verifikasi <> 'ditolak'",
            berkas_id
        )
        .fetch_all(&mut *koneksi)
        .await?;
        for d in wajib {
            match d.as_str() {
                Some(jenis) if !ada.iter().any(|a| a == jenis) => {
                    belum.push(format!("dokumen \"{jenis}\" belum diunggah"))
                }
                Some(_) => {}
                None => belum.push("Aturan Skema salah format pada daftar dokumen wajib".into()),
            }
        }
    }

    if cek_akademik {
        let hasil = hitung_syarat(koneksi, mahasiswa_id, program_id).await?;
        belum.extend(hasil.iter().filter_map(|h| h.pesan.clone()));
        if belum.is_empty() {
            simpan_syarat(koneksi, berkas_id, &hasil).await?;
        }
    }

    if belum.is_empty() {
        Ok(())
    } else {
        Err(GalatApi::PrasyaratBelumTerpenuhi(belum))
    }
}
