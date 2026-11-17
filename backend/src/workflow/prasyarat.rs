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

fn lebih_kecil(nilai: f64, minimum: f64) -> bool {
    // Dibulatkan ke dua desimal agar perbandingan IPK tidak terganggu galat pecahan biner.
    (nilai * 100.0).round() < (minimum * 100.0).round()
}

/// Memeriksa prasyarat `aksi` untuk berkas ini. Mengembalikan 422 berisi SEMUA syarat yang belum terpenuhi.
pub async fn periksa_prasyarat(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
    mahasiswa_id: Uuid,
    program_id: Option<Uuid>,
    aksi: Aksi,
) -> Result<(), GalatApi> {
    let cek_dokumen = matches!(aksi, Aksi::Ajukan | Aksi::Verifikasi);
    let cek_akademik = matches!(aksi, Aksi::SetujuiEligibilitas);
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
        "SELECT a.syarat_eligibilitas, a.dokumen_wajib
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
        let m = sqlx::query!(
            r#"SELECT ipk::float8 AS "ipk!", sks_lulus, semester, status_aktif
               FROM mahasiswa_siakad WHERE id = $1"#,
            mahasiswa_id
        )
        .fetch_one(&mut *koneksi)
        .await?;

        if !m.status_aktif {
            belum.push("mahasiswa tidak berstatus aktif di SIAKAD".into());
        }
        match &aturan.syarat_eligibilitas {
            Value::Object(syarat) => {
                for (kunci, nilai) in syarat {
                    let Some(minimum) = nilai.as_f64() else {
                        belum.push(format!("syarat \"{kunci}\" pada Aturan Skema bukan angka"));
                        continue;
                    };
                    match kunci.as_str() {
                        "ipk_minimum" if lebih_kecil(m.ipk, minimum) => {
                            belum.push(format!("IPK {} kurang dari minimum {}", koma(m.ipk), koma(minimum)));
                        }
                        "sks_lulus_minimum" if f64::from(m.sks_lulus) < minimum => {
                            belum.push(format!("SKS lulus {} kurang dari minimum {}", m.sks_lulus, koma(minimum)));
                        }
                        "semester_minimum" if f64::from(m.semester) < minimum => {
                            belum.push(format!("semester {} kurang dari minimum {}", m.semester, koma(minimum)));
                        }
                        "ipk_minimum" | "sks_lulus_minimum" | "semester_minimum" => {}
                        lain => belum.push(format!(
                            "syarat \"{lain}\" pada Aturan Skema belum dapat diperiksa otomatis; hubungi Biro Layanan Immersion"
                        )),
                    }
                }
            }
            _ => belum.push("Aturan Skema salah format pada syarat eligibilitas".into()),
        }
    }

    if belum.is_empty() {
        Ok(())
    } else {
        Err(GalatApi::PrasyaratBelumTerpenuhi(belum))
    }
}
