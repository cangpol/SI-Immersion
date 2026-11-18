//! Kriteria kelayakan berkas untuk tiap gate. Satu fungsi per jenis gate; tidak ada percabangan per skema (aturan
//! skema dibaca dari Aturan Skema oleh `workflow::prasyarat`). Fungsi ini hanya membaca: penyusunan paket memakainya
//! di dalam transaksi setelah berkas dikunci, supaya kelayakan yang dinilai sama dengan yang tersimpan.

use sqlx::{types::Uuid, PgConnection};

use super::JenisGate;
use crate::{error::GalatApi, workflow::prasyarat::hitung_syarat};

/// Satu berkas yang dinilai untuk sebuah gate.
pub struct Penilaian {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub fakultas: String,
    pub status: String,
    /// Kosong bila layak. Berisi semua alasan (bukan hanya yang pertama) bila tidak layak.
    pub alasan: Vec<String>,
}

impl Penilaian {
    pub fn layak(&self) -> bool {
        self.alasan.is_empty()
    }
}

/// Butir isi paket yang datanya belum ada di aplikasi. Ditampilkan apa adanya, tidak dinilai dan tidak dikarang.
pub fn butir_belum_tersedia(jenis: JenisGate) -> Vec<String> {
    match jenis {
        JenisGate::Eligibility => vec![],
        JenisGate::Placement => vec![
            "KRS paket Immersion belum tersedia: menunggu integrasi SIAKAD dan BAA.".into(),
            "Status biaya belum tersedia: menunggu modul Keuangan.".into(),
        ],
    }
}

/// Status berkas yang masih berada "sebelum" gate; hanya berkas pada status ini yang dinilai.
fn status_sebelum_gate(jenis: JenisGate) -> Vec<String> {
    let daftar: &[&str] = match jenis {
        JenisGate::Eligibility => &["draf", "diajukan", "terverifikasi", "eligible"],
        JenisGate::Placement => &["matching", "diterima_mitra", "ditempatkan", "la_lengkap"],
    };
    daftar.iter().map(|s| (*s).to_string()).collect()
}

fn status_layak(jenis: JenisGate) -> &'static str {
    match jenis {
        JenisGate::Eligibility => "eligible",
        JenisGate::Placement => "la_lengkap",
    }
}

fn label_status(status: &str) -> &'static str {
    match status {
        "draf" => "Draf",
        "diajukan" => "Diajukan",
        "terverifikasi" => "Terverifikasi",
        "eligible" => "Eligible",
        "matching" => "Matching",
        "diterima_mitra" => "Diterima Mitra",
        "ditempatkan" => "Ditempatkan",
        "la_lengkap" => "LA Lengkap",
        _ => "status lain",
    }
}

/// Mengunci dan menilai semua berkas periode ini yang berada sebelum gate. Pemanggil harus berada dalam transaksi:
/// kunci baris dipegang sampai transaksi berakhir.
pub async fn nilai_periode(
    koneksi: &mut PgConnection,
    jenis: JenisGate,
    periode_id: Uuid,
) -> Result<Vec<Penilaian>, GalatApi> {
    nilai(koneksi, jenis, periode_id, None, None).await
}

/// Menilai ulang berkas tertentu (isi sebuah paket) saat keputusan, apa pun statusnya sekarang. Berkas di paket
/// itu sendiri tidak dihitung sebagai "sudah di paket lain".
pub async fn nilai_ulang(
    koneksi: &mut PgConnection,
    jenis: JenisGate,
    periode_id: Uuid,
    berkas_ids: &[Uuid],
    paket_id: Uuid,
) -> Result<Vec<Penilaian>, GalatApi> {
    nilai(koneksi, jenis, periode_id, Some(berkas_ids), Some(paket_id)).await
}

async fn nilai(
    koneksi: &mut PgConnection,
    jenis: JenisGate,
    periode_id: Uuid,
    hanya: Option<&[Uuid]>,
    kecuali_paket: Option<Uuid>,
) -> Result<Vec<Penilaian>, GalatApi> {
    // Kunci berkas lebih dulu (urutan id) sebelum membaca apa pun yang bergantung padanya.
    let baris = sqlx::query!(
        r#"SELECT b.id, b.status::text AS "status!", b.mahasiswa_id, b.program_id,
                  m.nama AS mahasiswa, m.nim, pr.nama AS prodi, pr.fakultas
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE b.periode_id = $1
             AND CASE WHEN $3 THEN b.id = ANY($4) ELSE b.status::text = ANY($2) END
           ORDER BY b.id
           FOR UPDATE OF b"#,
        periode_id,
        &status_sebelum_gate(jenis),
        hanya.is_some(),
        hanya.unwrap_or(&[])
    )
    .fetch_all(&mut *koneksi)
    .await?;

    let mut hasil = Vec::with_capacity(baris.len());
    for b in baris {
        let mut alasan: Vec<String> = Vec::new();

        let paket_lain = sqlx::query_scalar!(
            r#"SELECT pk.susulan AS "susulan!"
               FROM paket_gate_berkas pb JOIN paket_gate pk ON pk.id = pb.paket_id
               WHERE pb.berkas_id = $1 AND pk.jenis::text = $2 AND pk.status <> 'dikembalikan'
                 AND NOT pb.dicoret AND ($3::uuid IS NULL OR pk.id <> $3)
               LIMIT 1"#,
            b.id,
            jenis.sebagai_str(),
            kecuali_paket
        )
        .fetch_optional(&mut *koneksi)
        .await?;
        if let Some(susulan) = paket_lain {
            alasan.push(format!(
                "sudah berada di paket gate {} yang masih berjalan",
                if susulan { "susulan" } else { "utama" }
            ));
        }

        if b.status != status_layak(jenis) {
            alasan.push(match jenis {
                JenisGate::Eligibility => format!(
                    "berstatus {}; berkas harus Eligible, yaitu sudah diverifikasi Staf Biro dan divalidasi Kaprodi",
                    label_status(&b.status)
                ),
                JenisGate::Placement => format!(
                    "berstatus {}; berkas harus LA Lengkap, yaitu Learning Agreement sudah ditandatangani mahasiswa, PIC Mitra, dan Kaprodi",
                    label_status(&b.status)
                ),
            });
        } else {
            match jenis {
                JenisGate::Eligibility => {
                    // Hasil cek otomatis dihitung ulang dari data SIAKAD saat ini, bukan dipercaya dari hasil lama.
                    match b.program_id {
                        None => alasan.push("belum memilih program (skema) Immersion".into()),
                        Some(program_id) => {
                            for s in
                                hitung_syarat(&mut *koneksi, b.mahasiswa_id, program_id).await?
                            {
                                if !s.lolos {
                                    alasan.push(s.pesan.unwrap_or_else(|| {
                                        format!("syarat {} belum terpenuhi", s.kunci)
                                    }));
                                }
                            }
                        }
                    }
                }
                JenisGate::Placement => {
                    let penempatan = sqlx::query_scalar!(
                        "SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
                        b.id
                    )
                    .fetch_optional(&mut *koneksi)
                    .await?;
                    match penempatan {
                        None => alasan.push("belum memiliki penempatan aktif".into()),
                        Some(penempatan_id) => {
                            let tanda_tangan = sqlx::query_scalar!(
                                r#"SELECT count(t.urutan) AS "jumlah!"
                                   FROM learning_agreement la
                                   LEFT JOIN tanda_tangan_la t ON t.la_id = la.id
                                   WHERE la.penempatan_id = $1 AND la.status = 'berlaku'
                                   GROUP BY la.id"#,
                                penempatan_id
                            )
                            .fetch_optional(&mut *koneksi)
                            .await?;
                            match tanda_tangan {
                                None => alasan.push(
                                    "tidak ada Learning Agreement yang berlaku; selesaikan tanda tangan atau amandemen yang sedang berjalan".into(),
                                ),
                                Some(n) if n < 3 => alasan.push(
                                    "Learning Agreement yang berlaku belum memiliki tiga tanda tangan".into(),
                                ),
                                Some(_) => {}
                            }
                        }
                    }
                }
            }
        }

        hasil.push(Penilaian {
            berkas_id: b.id,
            mahasiswa: b.mahasiswa,
            nim: b.nim,
            prodi: b.prodi,
            fakultas: b.fakultas,
            status: b.status,
            alasan,
        });
    }
    Ok(hasil)
}
