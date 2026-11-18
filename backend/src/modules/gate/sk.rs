//! SK gate sebagai PDF. Dibangkitkan dari data keputusan di database setiap kali diunduh (bukan unggahan), jadi
//! tidak ada salinan yang bisa melenceng dari keputusan yang tercatat. Hanya paket yang sudah ditetapkan.
//! Tanggal dokumen diambil dari waktu penetapan, bukan jam unduh, sehingga dua unduhan menghasilkan byte yang sama.
//! Dokumen tidak memuat gambar tanda tangan atau stempel: penetapan elektronik dinyatakan apa adanya, sebagai
//! keputusan yang dicatat sistem atas nama penetap pada waktu server.

use axum::{
    extract::{Path, State},
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
};
use serde_json::json;
use sqlx::types::Uuid;

use super::{
    paket::PERAN_BIRO,
    pdf::{BarisTabel, DokumenPdf, Gaya, Kolom, Rata, WaktuDokumen},
    JenisGate,
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{peran_pemakai, wajib_peran, Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
};

const BULAN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

fn peran_unduh() -> Vec<Peran> {
    let mut p = PERAN_BIRO.to_vec();
    p.extend([Peran::WrAkademik, Peran::Rektor]);
    p
}

struct Berkas {
    nim: String,
    nama: String,
    prodi: String,
    alasan_coret: Option<String>,
}

fn jabatan(peran: &str) -> (&'static str, &'static str) {
    match peran {
        "wr_akademik" => ("WAKIL REKTOR AKADEMIK", "Wakil Rektor Akademik"),
        _ => ("REKTOR", "Rektor"),
    }
}

/// Mengunduh SK gate dalam bentuk PDF. Hanya paket yang sudah ditetapkan. Staf dan Kepala Biro, WR Akademik,
/// dan Rektor; SK memuat nama dan NIM seluruh paket, jadi Dekan melihat berkas fakultasnya lewat rincian paket.
#[utoipa::path(get, path = "/api/gate/paket/{id}/sk.pdf", operation_id = "gate_sk_pdf",
    params(("id" = Uuid, Path, description = "ID paket")), responses(
    (status = 200, description = "Berkas PDF SK gate", content_type = "application/pdf", body = Vec<u8>),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak mengunduh SK"),
    (status = 404, body = crate::error::BodyGalat, description = "Paket tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Paket belum ditetapkan"),
))]
pub async fn unduh(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
) -> Result<Response, GalatApi> {
    wajib_peran(&pengguna, &peran_unduh())?;
    let peran = peran_pemakai(&pengguna, &peran_unduh());

    let p = sqlx::query!(
        r#"SELECT pk.jenis::text AS "jenis!", pk.status::text AS "status!", pk.nomor_sk, pk.susulan,
                  pe.nama AS periode, pk.peran_penetap::text AS "peran_penetap?",
                  pn.nama AS "penetap?", pu.nama AS penyusun, pa.nama AS "pengaju?", pr.nama AS "peninjau?",
                  to_char(pk.ditetapkan_pada AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD HH24:MI:SS') AS "waktu?"
           FROM paket_gate pk
           JOIN periode pe ON pe.id = pk.periode_id
           JOIN pengguna pu ON pu.id = pk.disusun_oleh
           LEFT JOIN pengguna pa ON pa.id = pk.diajukan_oleh
           LEFT JOIN pengguna pr ON pr.id = pk.direkomendasikan_oleh
           LEFT JOIN pengguna pn ON pn.id = pk.ditetapkan_oleh
           WHERE pk.id = $1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Paket gate tidak ditemukan. Periksa kembali nomor paketnya.".into()))?;
    let (Some(nomor_sk), Some(penetap), Some(waktu_teks), "ditetapkan") = (
        p.nomor_sk.clone(),
        p.penetap.clone(),
        p.waktu.clone(),
        p.status.as_str(),
    ) else {
        return Err(GalatApi::UrutanTidakSah(format!(
            "SK hanya tersedia setelah paket ditetapkan; paket ini berstatus \"{}\". Tunggu keputusan penetap, lalu unduh kembali.",
            p.status
        )));
    };
    let jenis = JenisGate::dari_str(&p.jenis).ok_or(GalatApi::Internal)?;

    let berkas: Vec<Berkas> = sqlx::query!(
        r#"SELECT m.nim, m.nama, pr.nama AS prodi, pb.alasan_coret
           FROM paket_gate_berkas pb
           JOIN berkas_immersion b ON b.id = pb.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           WHERE pb.paket_id = $1 ORDER BY m.nama, m.nim"#,
        id
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| Berkas {
        nim: r.nim,
        nama: r.nama,
        prodi: r.prodi,
        alasan_coret: r.alasan_coret,
    })
    .collect();
    let catatan = sqlx::query!(
        r#"SELECT c.fakultas, c.isi, u.nama AS dekan FROM catatan_dekan c JOIN pengguna u ON u.id = c.dibuat_oleh
           WHERE c.paket_id = $1 ORDER BY c.dibuat_pada, c.id"#,
        id
    )
    .fetch_all(&status.db)
    .await?;

    // "YYYY-MM-DD HH24:MI:SS" (WIB) dari server.
    let angka = |dari: usize, sampai: usize| {
        waktu_teks
            .get(dari..sampai)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0)
    };
    let waktu = WaktuDokumen {
        tahun: angka(0, 4),
        bulan: u8::try_from(angka(5, 7)).unwrap_or(1),
        hari: u8::try_from(angka(8, 10)).unwrap_or(1),
        jam: u8::try_from(angka(11, 13)).unwrap_or(0),
        menit: u8::try_from(angka(14, 16)).unwrap_or(0),
        detik: u8::try_from(angka(17, 19)).unwrap_or(0),
    };
    let tanggal = format!(
        "{} {} {}, {:02}.{:02} WIB",
        waktu.hari,
        BULAN[usize::from(waktu.bulan.clamp(1, 12)) - 1],
        waktu.tahun,
        waktu.jam,
        waktu.menit
    );
    let (jabatan_besar, jabatan_biasa) = jabatan(p.peran_penetap.as_deref().unwrap_or("rektor"));
    let (nama_gate, tahap_tujuan) = match jenis {
        JenisGate::Eligibility => ("Eligibility", "Matching dan Penempatan (Tahap 4)"),
        JenisGate::Placement => ("Placement", "Pelaksanaan (Tahap 5)"),
    };
    let lolos: Vec<&Berkas> = berkas.iter().filter(|b| b.alasan_coret.is_none()).collect();
    let dicoret: Vec<&Berkas> = berkas.iter().filter(|b| b.alasan_coret.is_some()).collect();

    let mut d = DokumenPdf::baru();
    d.paragraf(
        "UNIVERSITAS PIGNATELLI TRIPUTRA",
        14.0,
        Gaya::Tebal,
        Rata::Tengah,
        0.0,
        0.0,
    );
    d.paragraf(
        "Program Immersion - Biro Immersion",
        10.0,
        Gaya::Biasa,
        Rata::Tengah,
        0.0,
        4.0,
    );
    d.garis();
    d.spasi(6.0);
    d.paragraf(
        &format!("SURAT KEPUTUSAN {jabatan_besar}"),
        13.0,
        Gaya::Tebal,
        Rata::Tengah,
        0.0,
        0.0,
    );
    d.paragraf(
        &format!("Nomor: {nomor_sk}"),
        10.5,
        Gaya::Biasa,
        Rata::Tengah,
        0.0,
        6.0,
    );
    d.paragraf("tentang", 10.5, Gaya::Biasa, Rata::Tengah, 0.0, 0.0);
    d.paragraf(
        &format!(
            "PENETAPAN GATE {} PROGRAM IMMERSION PERIODE {}{}",
            nama_gate.to_uppercase(),
            p.periode.to_uppercase(),
            if p.susulan { " (PAKET SUSULAN)" } else { "" }
        ),
        11.5,
        Gaya::Tebal,
        Rata::Tengah,
        0.0,
        12.0,
    );

    d.paragraf("Menimbang:", 10.5, Gaya::Tebal, Rata::Kiri, 0.0, 2.0);
    let dasar = match jenis {
        JenisGate::Eligibility => "bahwa berkas pendaftaran yang tercantum dalam keputusan ini telah diverifikasi Biro Immersion, divalidasi Kaprodi, dan lolos pemeriksaan otomatis persyaratan akademik.",
        JenisGate::Placement => "bahwa berkas yang tercantum dalam keputusan ini telah memiliki penempatan dan Learning Agreement yang ditandatangani mahasiswa, PIC Mitra, dan Kaprodi.",
    };
    d.paragraf(
        &format!("a. {dasar}"),
        10.5,
        Gaya::Biasa,
        Rata::Kiri,
        14.0,
        2.0,
    );
    d.paragraf(
        "b. bahwa paket gate ini disusun otomatis dari data berkas di Portal Immersion dan telah melalui rantai penelaahan yang berlaku.",
        10.5, Gaya::Biasa, Rata::Kiri, 14.0, 8.0,
    );
    d.paragraf(
        "Memutuskan, menetapkan:",
        10.5,
        Gaya::Tebal,
        Rata::Kiri,
        0.0,
        2.0,
    );
    d.paragraf(
        &format!(
            "KESATU: {} berkas dinyatakan lolos Gate {nama_gate} dan melanjutkan ke {tahap_tujuan}, sebagaimana daftar di bawah.",
            lolos.len()
        ),
        10.5, Gaya::Biasa, Rata::Kiri, 0.0, 2.0,
    );
    let mut nomor_butir = 2;
    if !dicoret.is_empty() {
        let akibat = match jenis {
            JenisGate::Eligibility => "dicoret dan dinyatakan tidak lolos, dengan alasan sebagaimana tercantum",
            JenisGate::Placement => "dicoret dari keputusan ini, tetap berada di Tahap 4, dan dapat diajukan kembali pada paket susulan, dengan alasan sebagaimana tercantum",
        };
        d.paragraf(
            &format!("KEDUA: {} berkas {akibat}.", dicoret.len()),
            10.5,
            Gaya::Biasa,
            Rata::Kiri,
            0.0,
            2.0,
        );
        nomor_butir = 3;
    }
    let urutan = if nomor_butir == 3 { "KETIGA" } else { "KEDUA" };
    d.paragraf(
        &format!("{urutan}: Keputusan ini berlaku sejak tanggal ditetapkan."),
        10.5,
        Gaya::Biasa,
        Rata::Kiri,
        0.0,
        10.0,
    );

    let kolom = [
        Kolom {
            judul: "No",
            x: 56.0,
            lebar: 24.0,
        },
        Kolom {
            judul: "NIM",
            x: 84.0,
            lebar: 80.0,
        },
        Kolom {
            judul: "Nama",
            x: 168.0,
            lebar: 200.0,
        },
        Kolom {
            judul: "Program studi",
            x: 372.0,
            lebar: 167.0,
        },
    ];
    d.paragraf(
        &format!("Daftar berkas lolos ({})", lolos.len()),
        10.5,
        Gaya::Tebal,
        Rata::Kiri,
        0.0,
        2.0,
    );
    let baris: Vec<BarisTabel> = lolos
        .iter()
        .enumerate()
        .map(|(i, b)| BarisTabel {
            sel: vec![
                (i + 1).to_string(),
                b.nim.clone(),
                b.nama.clone(),
                b.prodi.clone(),
            ],
            keterangan: None,
        })
        .collect();
    d.tabel(&kolom, &baris);
    if !dicoret.is_empty() {
        d.spasi(8.0);
        d.paragraf(
            &format!("Daftar berkas dicoret ({})", dicoret.len()),
            10.5,
            Gaya::Tebal,
            Rata::Kiri,
            0.0,
            2.0,
        );
        let baris: Vec<BarisTabel> = dicoret
            .iter()
            .enumerate()
            .map(|(i, b)| BarisTabel {
                sel: vec![
                    (i + 1).to_string(),
                    b.nim.clone(),
                    b.nama.clone(),
                    b.prodi.clone(),
                ],
                keterangan: b.alasan_coret.as_ref().map(|a| format!("Alasan: {a}")),
            })
            .collect();
        d.tabel(&kolom, &baris);
    }
    if !catatan.is_empty() {
        d.spasi(8.0);
        d.paragraf("Catatan Dekan", 10.5, Gaya::Tebal, Rata::Kiri, 0.0, 2.0);
        for c in &catatan {
            d.paragraf(
                &format!("{} ({}): {}", c.fakultas, c.dekan, c.isi),
                10.0,
                Gaya::Biasa,
                Rata::Kiri,
                14.0,
                2.0,
            );
        }
    }

    d.spasi(12.0);
    d.paragraf(
        &format!("Ditetapkan secara elektronik pada {tanggal}"),
        10.5,
        Gaya::Biasa,
        Rata::Kiri,
        0.0,
        0.0,
    );
    d.paragraf(
        &format!("oleh {penetap}, {jabatan_biasa}."),
        10.5,
        Gaya::Tebal,
        Rata::Kiri,
        0.0,
        6.0,
    );
    let mut proses = format!("Disusun oleh {}", p.penyusun);
    if let Some(a) = &p.pengaju {
        proses.push_str(&format!("; diajukan oleh {a}"));
    }
    if let Some(r) = &p.peninjau {
        proses.push_str(&format!("; direkomendasikan oleh {r}"));
    }
    d.paragraf(
        &format!("{proses}. Dokumen ini dibangkitkan dari keputusan yang tercatat di Portal Immersion UPITRA; nomor SK dapat dicocokkan dengan catatan Biro Immersion."),
        8.5, Gaya::Biasa, Rata::Kiri, 0.0, 0.0,
    );

    let judul = format!("SK Gate {nama_gate} {nomor_sk}");
    let berkas_pdf = d.selesai(&judul, &nomor_sk, &waktu);

    // Setiap unduhan tercatat: SK memuat data pribadi seluruh peserta paket.
    let mut tx = status.db.begin().await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "unduh_sk_gate",
            entitas: "paket_gate",
            entitas_id: Some(id),
            peran,
            nilai_lama: None,
            nilai_baru: Some(json!({ "nomor_sk": nomor_sk })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;

    let nama_berkas: String = nomor_sk
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let disposisi = HeaderValue::from_str(&format!("attachment; filename=\"{nama_berkas}.pdf\""))
        .map_err(|_| GalatApi::Internal)?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/pdf"),
            ),
            (header::CONTENT_DISPOSITION, disposisi),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        berkas_pdf,
    )
        .into_response())
}
