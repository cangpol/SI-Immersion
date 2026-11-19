//! Ekspor laporan CSV dan PDF (M12). Satu pintu per laporan: `GET /api/laporan/ekspor/{jenis}`. Isinya TIDAK dihitung
//! ulang di sini; setiap jenis memanggil handler baca yang sama dengan layar (indikator periode, ketercapaian CPL,
//! evaluasi PPEPP, tindakan perbaikan, dashboard mitra), sehingga angka di berkas unduhan sama dengan di layar dan
//! peran serta cakupan ditegakkan oleh handler itu, bukan ditulis dua kali. Setiap unduhan dicatat di `jejak_audit`
//! sebelum data dikirim; bila pencatatan gagal, data tidak dikirim. Waktu dokumen dari server.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;
use sqlx::types::Uuid;
use utoipa::IntoParams;

use super::{
    dashboard_peran::{self, ParameterPeriode},
    indikator::{self, IndikatorPeriode, Rasio},
};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::Pengguna,
    error::GalatApi,
    konteks::KonteksPermintaan,
    modules::{
        gate::pdf::{BarisTabel, DokumenPdf, Gaya, Kolom, Rata, WaktuDokumen, LEBAR, MARGIN_X},
        outcome::{
            cpl::{self, ParameterCpl},
            ppepp::{self, ParameterPpepp},
            tindakan::{self, ParameterTindakan},
        },
    },
};

const KOSONG: &str = "Belum ada data";

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterEkspor {
    /// Periode yang dilaporkan.
    pub periode_id: Uuid,
    /// `csv` atau `pdf`.
    pub format: String,
}

struct Bagian {
    judul: String,
    kolom: Vec<&'static str>,
    baris: Vec<Vec<String>>,
}

struct Laporan {
    /// Nama jenis, juga dasar nama berkas.
    kunci: &'static str,
    judul: &'static str,
    periode: String,
    bagian: Vec<Bagian>,
}

fn koma(x: f64, digit: usize) -> String {
    format!("{x:.digit$}").replace('.', ",")
}

fn persen(r: &Rasio) -> String {
    r.persen
        .map_or(KOSONG.to_string(), |p| format!("{}%", koma(p, 1)))
}

fn dari(r: &Rasio) -> String {
    if r.penyebut == 0 {
        String::new()
    } else {
        format!("{} dari {}", r.pembilang, r.penyebut)
    }
}

fn baris<const N: usize>(sel: [String; N]) -> Vec<String> {
    sel.into_iter().collect()
}

fn s(x: impl ToString) -> String {
    x.to_string()
}

fn bagian_indikator(d: &IndikatorPeriode) -> Vec<Bagian> {
    let survei = |k: &indikator::Kepuasan| {
        if k.cukup {
            (
                k.rata
                    .map_or(KOSONG.to_string(), |r| format!("{} dari 5", koma(r, 2))),
                format!("{} responden", k.responden),
            )
        } else {
            (
                KOSONG.to_string(),
                format!(
                    "Belum cukup responden ({} dari minimal {})",
                    k.responden, k.minimal
                ),
            )
        }
    };
    let (mhs, mhs_ket) = survei(&d.kepuasan_mahasiswa);
    let (mitra, mitra_ket) = survei(&d.kepuasan_mitra);
    let mut hasil = vec![Bagian {
        judul: "Indikator utama".into(),
        kolom: vec!["Indikator", "Nilai", "Keterangan"],
        baris: vec![
            baris([
                s("Peserta"),
                s(d.total_peserta),
                s("Berkas yang sudah atau sedang menjalani pelaksanaan"),
            ]),
            baris([
                s("Tingkat penyelesaian"),
                persen(&d.penyelesaian),
                dari(&d.penyelesaian),
            ]),
            baris([
                s("Median hari pendaftaran sampai LA ditandatangani"),
                d.median_hari_ke_la
                    .hari
                    .map_or(KOSONG.to_string(), |h| koma(h, 1)),
                format!("Dari {} berkas", d.median_hari_ke_la.berkas),
            ]),
            baris([
                s("Logbook tepat waktu"),
                persen(&d.logbook_tepat_waktu),
                dari(&d.logbook_tepat_waktu),
            ]),
            baris([
                s("Kasus dibuka"),
                s(d.kasus.dibuka),
                format!(
                    "{} selesai, rata-rata {} hari",
                    d.kasus.selesai,
                    d.kasus
                        .rata_hari_selesai
                        .map_or("-".to_string(), |h| koma(h, 1))
                ),
            ]),
            baris([
                s("Rekognisi penuh 40 SKS"),
                persen(&d.rekognisi_penuh),
                dari(&d.rekognisi_penuh),
            ]),
            baris([s("Kepuasan mahasiswa"), mhs, mhs_ket]),
            baris([s("Kepuasan mitra"), mitra, mitra_ket]),
            baris([
                s("Lulusan bekerja atau lanjut studi (tracer)"),
                if d.tracer.cukup {
                    d.tracer
                        .persen
                        .map_or(KOSONG.to_string(), |p| format!("{}%", koma(p, 1)))
                } else {
                    KOSONG.to_string()
                },
                if d.tracer.cukup {
                    format!("{} responden", d.tracer.responden)
                } else {
                    format!(
                        "Belum cukup responden ({} dari minimal {})",
                        d.tracer.responden, d.tracer.minimal
                    )
                },
            ]),
        ],
    }];
    hasil.push(Bagian {
        judul: "Berkas lolos tiap gate".into(),
        kolom: vec!["Gate", "Lolos", "Berkas", "Paket ditetapkan"],
        baris: d
            .gate
            .iter()
            .map(|g| {
                baris([
                    s(if g.jenis == "eligibility" {
                        "Gate Eligibility"
                    } else {
                        "Gate Placement"
                    }),
                    persen(&g.lolos),
                    dari(&g.lolos),
                    s(g.paket),
                ])
            })
            .collect(),
    });
    hasil.push(Bagian {
        judul: "Peserta per skema dan fakultas".into(),
        kolom: vec!["Skema", "Fakultas", "Peserta"],
        baris: d
            .peserta
            .iter()
            .map(|p| baris([p.skema.clone(), p.fakultas.clone(), s(p.jumlah)]))
            .collect(),
    });
    if let Some(t) = &d.tindakan {
        hasil.push(Bagian {
            judul: "Tindakan perbaikan periode ini".into(),
            kolom: vec!["Status", "Jumlah"],
            baris: vec![
                baris([s("Terbuka"), s(t.terbuka)]),
                baris([s("Dikerjakan"), s(t.dikerjakan)]),
                baris([s("Selesai"), s(t.selesai)]),
                baris([s("Ditolak"), s(t.ditolak)]),
                baris([s("Lewat tenggat"), s(t.lewat_tenggat)]),
            ],
        });
    }
    hasil
}

async fn susun(
    status: &Status,
    pengguna: &Pengguna,
    jenis: &str,
    periode_id: Uuid,
) -> Result<Laporan, GalatApi> {
    match jenis {
        "rekap_periode" => {
            let c = indikator::cakupan_baca(pengguna)?;
            let d = indikator::hitung(&status.db, &c, periode_id).await?;
            Ok(Laporan {
                kunci: "rekap-periode",
                judul: "Rekap Periode Immersion",
                periode: d.periode.clone(),
                bagian: bagian_indikator(&d),
            })
        }
        "akreditasi" => {
            let c = indikator::cakupan_baca(pengguna)?;
            let d = indikator::hitung(&status.db, &c, periode_id).await?;
            let cpl = cpl::ketercapaian(
                State(status.clone()),
                pengguna.clone(),
                Query(ParameterCpl {
                    periode_id,
                    prodi_id: None,
                }),
            )
            .await?
            .0;
            let mut bagian = bagian_indikator(&d);
            bagian.push(Bagian {
                judul: format!(
                    "Ketercapaian CPL (ambang nilai akhir {})",
                    koma(cpl.ambang, 1)
                ),
                kolom: vec![
                    "Prodi",
                    "CPL",
                    "Peserta",
                    "Tercapai",
                    "Persen",
                    "Rata-rata nilai",
                ],
                baris: cpl
                    .baris
                    .iter()
                    .map(|b| {
                        baris([
                            b.prodi.clone(),
                            b.kode.clone(),
                            s(b.peserta),
                            s(b.tercapai),
                            b.persen
                                .map_or(KOSONG.to_string(), |p| format!("{}%", koma(p, 1))),
                            b.rata_nilai.map_or(KOSONG.to_string(), |r| koma(r, 1)),
                        ])
                    })
                    .collect(),
            });
            Ok(Laporan {
                kunci: "akreditasi",
                judul: "Data Pendukung Akreditasi dan IKU",
                periode: d.periode,
                bagian,
            })
        }
        "ppepp" => {
            let ev = ppepp::baca(
                State(status.clone()),
                pengguna.clone(),
                Query(ParameterPpepp { periode_id }),
            )
            .await?
            .0;
            let tindakan = tindakan::daftar(
                State(status.clone()),
                pengguna.clone(),
                Query(ParameterTindakan {
                    periode_id: Some(periode_id),
                    status: None,
                    menunggu_saya: None,
                }),
            )
            .await?
            .0;
            let nilai = |n: Option<i16>| match n {
                Some(1) => s("1 Kurang"),
                Some(2) => s("2 Cukup"),
                Some(3) => s("3 Baik"),
                Some(4) => s("4 Sangat baik"),
                _ => KOSONG.to_string(),
            };
            Ok(Laporan {
                kunci: "ppepp",
                judul: "Laporan Evaluasi PPEPP",
                periode: ev.periode.clone(),
                bagian: vec![
                    Bagian {
                        judul: format!(
                            "Evaluasi PPEPP (status: {})",
                            match ev.status.as_str() {
                                "ditetapkan" => "ditetapkan",
                                "draf" => "draf, belum ditetapkan",
                                _ => "belum diisi",
                            }
                        ),
                        kolom: vec!["Standar", "Penilaian", "Catatan"],
                        baris: ev
                            .butir
                            .iter()
                            .map(|b| {
                                baris([
                                    s(b.label),
                                    nilai(b.penilaian),
                                    b.catatan.clone().unwrap_or_default(),
                                ])
                            })
                            .collect(),
                    },
                    Bagian {
                        judul: "Tindakan perbaikan".into(),
                        kolom: vec!["Temuan", "Sasaran", "Status", "Tenggat", "Hasil"],
                        baris: tindakan
                            .iter()
                            .map(|t| {
                                baris([
                                    t.temuan.clone(),
                                    format!(
                                        "{}{}",
                                        if t.sasaran == "m1" {
                                            "M1 Kurikulum"
                                        } else {
                                            "M2 Desain Program"
                                        },
                                        t.prodi
                                            .as_ref()
                                            .map(|p| format!(" ({p})"))
                                            .unwrap_or_default()
                                    ),
                                    t.status.clone(),
                                    t.tenggat.clone(),
                                    t.hasil.clone().unwrap_or_default(),
                                ])
                            })
                            .collect(),
                    },
                ],
            })
        }
        "mitra" => {
            let d = dashboard_peran::mitra(
                State(status.clone()),
                pengguna.clone(),
                Query(ParameterPeriode { periode_id }),
            )
            .await?
            .0;

            Ok(Laporan {
                kunci: "mitra",
                judul: "Daftar Mitra dan Kinerja",
                periode: d.periode.clone(),
                bagian: vec![Bagian {
                    judul: format!(
                        "Mitra aktif (periode berikutnya: {})",
                        d.periode_berikutnya
                            .as_deref()
                            .unwrap_or("belum dijadwalkan")
                    ),
                    kolom: vec![
                        "Mitra",
                        "Kandidat diajukan",
                        "Kandidat diterima",
                        "Peserta",
                        "Kapasitas periode berikutnya",
                    ],
                    baris: d
                        .mitra
                        .iter()
                        .map(|m| {
                            baris([
                                m.nama.clone(),
                                s(m.kandidat_diajukan),
                                s(m.kandidat_diterima),
                                s(m.peserta),
                                s(m.kapasitas_berikutnya),
                            ])
                        })
                        .collect(),
                }],
            })
        }
        _ => Err(GalatApi::TidakDitemukan(
            "Jenis laporan tidak dikenal. Pilih rekap_periode, akreditasi, ppepp, atau mitra."
                .into(),
        )),
    }
}

/// Sel CSV: dikutip bila perlu, dan awalan rumus (`=`, `+`, `-`, `@`) dinetralkan supaya tidak dijalankan Excel.
fn sel_csv(nilai: &str) -> String {
    let aman = if nilai.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{nilai}")
    } else {
        nilai.to_string()
    };
    if aman.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", aman.replace('"', "\"\""))
    } else {
        aman
    }
}

fn csv(l: &Laporan) -> Vec<u8> {
    // BOM supaya Excel membaca UTF-8; pemisah titik koma dan desimal koma mengikuti format Indonesia.
    let mut t = String::from('\u{feff}');
    let mut tulis = |sel: &[String]| {
        t.push_str(&sel.iter().map(|x| sel_csv(x)).collect::<Vec<_>>().join(";"));
        t.push_str("\r\n");
    };
    tulis(&[s("Laporan"), s(l.judul)]);
    tulis(&[s("Periode"), l.periode.clone()]);
    for b in &l.bagian {
        tulis(&[]);
        tulis(std::slice::from_ref(&b.judul));
        tulis(&b.kolom.iter().map(s).collect::<Vec<_>>());
        for r in &b.baris {
            tulis(r);
        }
    }
    t.into_bytes()
}

fn pdf(l: &Laporan, waktu: &WaktuDokumen) -> Vec<u8> {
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
        &l.judul.to_uppercase(),
        13.0,
        Gaya::Tebal,
        Rata::Tengah,
        0.0,
        0.0,
    );
    d.paragraf(
        &format!("Periode {}", l.periode),
        10.5,
        Gaya::Biasa,
        Rata::Tengah,
        0.0,
        10.0,
    );
    let lebar_total = LEBAR - 2.0 * MARGIN_X;
    for b in &l.bagian {
        d.paragraf(&b.judul, 11.0, Gaya::Tebal, Rata::Kiri, 0.0, 3.0);
        let n = b.kolom.len().max(1);
        // Kolom pertama lebih lebar karena memuat nama; sisanya berbagi rata.
        let lebar_pertama = if n == 1 {
            lebar_total
        } else {
            lebar_total * 0.34
        };
        let lebar_lain = if n == 1 {
            0.0
        } else {
            (lebar_total - lebar_pertama) / (n - 1) as f32
        };
        let mut x = MARGIN_X;
        let kolom: Vec<Kolom> = b
            .kolom
            .iter()
            .enumerate()
            .map(|(i, judul)| {
                let lebar = if i == 0 { lebar_pertama } else { lebar_lain };
                let k = Kolom {
                    judul,
                    x,
                    lebar: lebar - 6.0,
                };
                x += lebar;
                k
            })
            .collect();
        if b.baris.is_empty() {
            d.paragraf(
                "Belum ada data untuk bagian ini.",
                10.0,
                Gaya::Biasa,
                Rata::Kiri,
                0.0,
                8.0,
            );
            continue;
        }
        let isi: Vec<BarisTabel> = b
            .baris
            .iter()
            .map(|r| BarisTabel {
                sel: r.clone(),
                keterangan: None,
            })
            .collect();
        d.tabel(&kolom, &isi);
        d.spasi(10.0);
    }
    d.selesai(
        l.judul,
        "Dihitung langsung dari data operasional Portal Immersion",
        waktu,
    )
}

fn slug(teks: &str) -> String {
    let t: String = teks
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    t.split('-')
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Mengunduh laporan sebagai CSV atau PDF. Peran dan cakupan mengikuti halaman yang sama; unduhan dicatat di audit.
#[utoipa::path(get, path = "/api/laporan/ekspor/{jenis}", operation_id = "laporan_ekspor",
    params(("jenis" = String, Path, description = "rekap_periode, akreditasi, ppepp, atau mitra"), ParameterEkspor),
    responses(
    (status = 200, description = "Berkas CSV (UTF-8, pemisah titik koma) atau PDF", content_type = "application/octet-stream"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berwenang"),
    (status = 404, body = crate::error::BodyGalat, description = "Jenis laporan atau periode tidak ada"),
    (status = 422, body = crate::error::BodyGalat, description = "Format bukan csv atau pdf"),
))]
pub async fn ekspor(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(jenis): Path<String>,
    Query(q): Query<ParameterEkspor>,
) -> Result<Response, GalatApi> {
    let (tipe, ekstensi) = match q.format.as_str() {
        "csv" => ("text/csv; charset=utf-8", "csv"),
        "pdf" => ("application/pdf", "pdf"),
        _ => {
            return Err(GalatApi::DataTidakValid(
                "Format harus csv atau pdf. Pilih salah satu dari tombol unduh.".into(),
            ))
        }
    };
    let laporan = susun(&status, &pengguna, &jenis, q.periode_id).await?;
    let isi = if ekstensi == "csv" {
        csv(&laporan)
    } else {
        let w = sqlx::query!(
            r#"SELECT EXTRACT(year FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "tahun!",
                      EXTRACT(month FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "bulan!",
                      EXTRACT(day FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "hari!",
                      EXTRACT(hour FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "jam!",
                      EXTRACT(minute FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "menit!",
                      EXTRACT(second FROM now() AT TIME ZONE 'Asia/Jakarta')::int AS "detik!""#
        )
        .fetch_one(&status.db)
        .await?;
        pdf(
            &laporan,
            &WaktuDokumen {
                tahun: w.tahun as u16,
                bulan: w.bulan as u8,
                hari: w.hari as u8,
                jam: w.jam as u8,
                menit: w.menit as u8,
                detik: w.detik as u8,
            },
        )
    };
    // Dicatat sebelum data dikirim: unduhan tanpa jejak tidak boleh terjadi.
    let mut koneksi = status.db.acquire().await?;
    audit::catat(
        &mut koneksi,
        &konteks,
        Entri {
            aksi: "ekspor_laporan",
            entitas: "laporan",
            entitas_id: Some(q.periode_id),
            peran: pengguna.peran.first().map(|p| p.peran),
            nilai_lama: None,
            nilai_baru: Some(
                json!({ "jenis": laporan.kunci, "format": ekstensi, "periode": laporan.periode }),
            ),
            alasan: None,
        },
    )
    .await?;
    let nama = format!("{}-{}.{ekstensi}", laporan.kunci, slug(&laporan.periode));
    let disposisi = HeaderValue::from_str(&format!("attachment; filename=\"{nama}\""))
        .map_err(|_| GalatApi::Internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(tipe)),
            (header::CONTENT_DISPOSITION, disposisi),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        isi,
    )
        .into_response())
}
