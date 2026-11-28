//! Prasyarat sebuah aksi, dibaca dari Aturan Skema program berkas (`aturan_skema`). Tidak ada `if skema == ...`:
//! perbedaan antarskema hanya ada pada isi aturan.
//!
//! Syarat dasar SEMUA skema: SKS lulus minimal `periode.min_sks_lulus` (80). Selalu diperiksa, ada atau tidak ada kunci
//! SKS di Aturan Skema; yang berlaku adalah angka tertinggi di antara keduanya. Tidak ada dispensasi atau override.
//!
//! Format `syarat_eligibilitas` (jsonb): `{ "ipk_minimum": 2.75, "sks_lulus_minimum": 100, "semester_minimum": 5 }`
//! dan `dokumen_wajib`: `["cv", "portofolio"]`. Kunci syarat yang belum dikenal membuat aksi DITOLAK
//! (gagal tertutup): syarat yang tidak bisa diperiksa tidak boleh dianggap lulus.
//!
//! Syarat waktu `ajukan` (`jendela_pengajuan`): Program masih `dibuka`, dan berkas hasil pengembalian belum melewati
//! tenggat revisi. Job kedaluwarsa membaca fungsi yang sama, jadi keduanya tidak bisa berbeda pendapat.

use chrono::NaiveDate;
use serde_json::Value;
use sqlx::{types::Uuid, PgConnection};

use super::{aksi::Aksi, tenggat::tenggat_revisi};
use crate::{error::GalatApi, modules::monitoring::kunjungan::tanggal_indonesia};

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
        "SELECT a.syarat_eligibilitas, pe.min_sks_lulus
         FROM program p
         JOIN aturan_skema a ON a.id = p.aturan_skema_id
         JOIN periode pe ON pe.id = p.periode_id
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
    // Batas SKS lebih ketat dari Aturan Skema, bila ada. Barisnya disusun sesudah putaran ini bersama batas periode.
    let mut sks_skema: Option<f64> = None;
    let mut sks_rusak = false;
    match &aturan.syarat_eligibilitas {
        Value::Object(syarat) => {
            for (kunci, nilai) in syarat {
                let Some(minimum) = nilai.as_f64() else {
                    sks_rusak |= kunci == "sks_lulus_minimum";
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
                    "sks_lulus_minimum" => {
                        sks_skema = Some(minimum);
                        continue;
                    }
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
    if !sks_rusak {
        // Aturan Skema hanya bisa memperketat: batas periode tidak pernah turun.
        let dasar = f64::from(aturan.min_sks_lulus);
        let batas = sks_skema.map_or(dasar, |s| s.max(dasar));
        let lolos = f64::from(m.sks_lulus) >= batas;
        hasil.push(HasilSyarat {
            kunci: "sks_lulus_minimum".into(),
            lolos,
            nilai_dibaca: Some(m.sks_lulus.to_string()),
            nilai_syarat: Some(koma(batas)),
            pesan: (!lolos).then(|| {
                format!(
                    "SKS lulus {} kurang dari minimum {}",
                    m.sks_lulus,
                    koma(batas)
                )
            }),
        });
    }
    Ok(hasil)
}

/// Pesan untuk mahasiswa pemilik berkas bila SKS lulusnya di bawah batas universitas.
pub fn pesan_sks_pemilik(sks_lulus: i16, minimum: i32) -> String {
    format!(
        "SKS lulus Anda {sks_lulus} dari minimal {minimum}. Anda bisa mendaftar setelah nilai semester ini masuk SIAKAD."
    )
}

/// Syarat dasar universitas (409 `SKS_BELUM_CUKUP`), diperiksa sebelum syarat lain saat mengajukan dan saat Kaprodi
/// menyetujui. Dibaca dari periode berkas, jadi tidak bergantung pada Program atau Aturan Skema.
async fn periksa_sks_dasar(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
    aksi: Aksi,
) -> Result<(), GalatApi> {
    let r = sqlx::query!(
        "SELECT m.sks_lulus, m.nama, pe.min_sks_lulus
         FROM berkas_immersion b
         JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
         JOIN periode pe ON pe.id = b.periode_id
         WHERE b.id = $1",
        berkas_id
    )
    .fetch_one(koneksi)
    .await?;
    if i32::from(r.sks_lulus) >= r.min_sks_lulus {
        return Ok(());
    }
    Err(GalatApi::SksBelumCukup(if aksi == Aksi::Ajukan {
        pesan_sks_pemilik(r.sks_lulus, r.min_sks_lulus)
    } else {
        format!(
            "SKS lulus {} baru {} dari minimal {}, sehingga berkas belum bisa disetujui. Bila angka di SIAKAD keliru, mahasiswa melapor ke BAA; aplikasi membaca angka baru pada sinkronisasi berikutnya.",
            r.nama, r.sks_lulus, r.min_sks_lulus
        )
    }))
}

/// Boleh tidaknya sebuah draf diajukan menurut waktu (waktu server, WIB).
pub struct JendelaPengajuan {
    /// Perubahan terakhir berkas adalah pengembalian untuk revisi.
    pub hasil_pengembalian: bool,
    pub halangan: Option<Halangan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halangan {
    /// Tanggal terakhir mengajukan ulang sudah lewat.
    LewatTenggatRevisi(NaiveDate),
    /// Program berkas tidak lagi berstatus `dibuka`.
    PendaftaranDitutup,
}

impl Halangan {
    fn galat(self) -> GalatApi {
        GalatApi::DataTidakValid(match self {
            Self::LewatTenggatRevisi(batas) => format!(
                "Tenggat revisi sudah lewat ({} pukul 23.59 WIB), sehingga berkas tidak bisa diajukan ulang dan akan \
                 menjadi Kedaluwarsa. Anda bisa mendaftar lagi pada periode berikutnya.",
                tanggal_indonesia(batas)
            ),
            Self::PendaftaranDitutup => "Pendaftaran program pada berkas ini sedang tidak dibuka, sehingga berkas \
                 tidak bisa diajukan. Bila program lain di periode yang sama masih dibuka, pilih program itu di \
                 formulir; bila tidak, hubungi Biro Layanan Immersion."
                .into(),
        })
    }
}

/// Dipanggil sesudah baris berkas dikunci, supaya riwayat yang dibaca adalah yang terbaru. Tenggat revisi hanya
/// berlaku untuk hasil pengembalian dan didahulukan atas penutupan pendaftaran. Berkas tanpa program tidak dianggap
/// tertutup (ditolak oleh prasyarat "belum memilih program").
pub async fn jendela_pengajuan(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
) -> Result<JendelaPengajuan, sqlx::Error> {
    let r = sqlx::query!(
        r#"SELECT r.aksi AS "aksi?", (r.waktu AT TIME ZONE 'Asia/Jakarta')::date AS "tanggal?",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  COALESCE(pg.status <> 'dibuka', false) AS "tutup!"
           FROM berkas_immersion b
           LEFT JOIN LATERAL (SELECT aksi, waktu FROM riwayat_status
                              WHERE entitas = 'berkas_immersion' AND entitas_id = b.id
                              ORDER BY id DESC LIMIT 1) r ON true
           LEFT JOIN program pg ON pg.id = b.program_id
           WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_one(koneksi)
    .await?;
    let dikembalikan = r
        .tanggal
        .filter(|_| r.aksi.as_deref() == Some("kembalikan"));
    let halangan = match dikembalikan.map(tenggat_revisi) {
        Some(batas) if r.hari_ini > batas => Some(Halangan::LewatTenggatRevisi(batas)),
        _ => r.tutup.then_some(Halangan::PendaftaranDitutup),
    };
    Ok(JendelaPengajuan {
        hasil_pengembalian: dikembalikan.is_some(),
        halangan,
    })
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

/// Memeriksa prasyarat `aksi` untuk berkas ini. `ajukan` di luar jendela pengajuan: 422 dengan sebabnya (diperiksa
/// paling dulu, karena melengkapi syarat lain tidak menolong). SKS di bawah batas universitas: 409
/// `SKS_BELUM_CUKUP`. Selain itu mengembalikan 422 berisi SEMUA syarat yang belum terpenuhi.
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
    if aksi == Aksi::Ajukan {
        if let Some(halangan) = jendela_pengajuan(&mut *koneksi, berkas_id).await?.halangan {
            return Err(halangan.galat());
        }
    }
    if cek_akademik {
        periksa_sks_dasar(&mut *koneksi, berkas_id, aksi).await?;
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
