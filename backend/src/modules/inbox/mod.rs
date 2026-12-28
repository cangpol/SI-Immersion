//! Inbox tugas. Tugas DITURUNKAN dari status berkas saat ini (tabel `transisi_berkas` + cakupan peran),
//! bukan dari antrean notifikasi: begitu status berpindah, tugas hilang sendiri dan tidak ada tabel kedua
//! yang harus disinkronkan. Aturan "aksi apa yang tersedia" dan "siapa boleh melihat berkas" dipakai ulang
//! dari `workflow` dan `auth::cakupan`; tidak ditulis ulang di sini.

use std::collections::BTreeMap;

use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use utoipa::{IntoParams, ToSchema};

use crate::{
    app::Status,
    auth::{
        cakupan::{peran_boleh_lihat_berkas, ObjekBerkas},
        Pengguna,
    },
    error::GalatApi,
    modules::{
        berkas::pembimbing::jumlah_berjalan_tanpa_pembimbing,
        mitra::mentor::jumlah_penempatan_tanpa_mentor,
    },
    workflow::{self, tenggat::tenggat_pemeriksa, AksiTersedia, StatusBerkas},
};

pub fn rute() -> Router<Status> {
    Router::new().route("/api/inbox", get(inbox))
}

const UKURAN_BAWAAN: usize = 20;
const UKURAN_MAKS: usize = 50;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParameterInbox {
    /// Mulai dari 1.
    pub halaman: Option<usize>,
    /// 1 sampai 50 (bawaan 20).
    pub ukuran: Option<usize>,
    /// Cari pada nama atau NIM mahasiswa.
    pub cari: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct TugasInbox {
    pub berkas_id: Uuid,
    pub mahasiswa: String,
    pub nim: String,
    pub prodi: String,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    /// Tahap 3 sampai 8; kosong pada status akhir.
    pub tahap: Option<i16>,
    /// Waktu (UTC, ISO 8601) berkas masuk ke status ini; tugas terlama tampil lebih dulu.
    pub status_sejak: String,
    /// Tanggal terakhir (TTTT-BB-HH) pemeriksa bertindak: 3 hari kerja untuk verifikasi Staf Biro, 2 hari kerja untuk
    /// validasi Kaprodi. Kosong untuk status tanpa tenggat pemeriksa.
    pub tenggat: Option<String>,
    /// Hari ini (WIB) sudah melewati tanggal tenggat. Hanya penanda; tidak ada persetujuan otomatis.
    pub lewat_tenggat: bool,
    /// Aksi yang boleh Anda lakukan sekarang pada berkas ini.
    pub aksi_tersedia: Vec<AksiTersedia>,
}

#[derive(Serialize, ToSchema)]
pub struct JumlahPerStatus {
    pub status: StatusBerkas,
    pub status_label: &'static str,
    pub jumlah: i64,
}

#[derive(Serialize, ToSchema)]
pub struct HalamanInbox {
    pub tugas: Vec<TugasInbox>,
    /// Seluruh tugas yang cocok dengan pencarian (bukan hanya halaman ini).
    pub total: i64,
    pub halaman: i64,
    pub ukuran: i64,
    /// Rincian seluruh tugas per status, untuk ringkasan di Beranda.
    pub per_status: Vec<JumlahPerStatus>,
    /// Peringatan bagi Staf Biro: berkas Berjalan atau Intervensi di semua prodi yang belum punya Dosen Pembimbing
    /// (logbook dan laporannya tidak bisa divalidasi). 0 bagi peran lain; tidak ikut pencarian dan paginasi.
    pub berjalan_tanpa_pembimbing: i64,
    /// Peringatan bagi PIC Mitra: penempatan berjalan di organisasinya tanpa Mentor aktif. 0 bagi peran lain.
    pub penempatan_tanpa_mentor: i64,
}

struct Kandidat {
    id: Uuid,
    status: StatusBerkas,
    tahap: Option<i16>,
    status_sejak: String,
    tenggat: Option<NaiveDate>,
    hari_ini: NaiveDate,
    nim: String,
    mahasiswa: String,
    prodi: String,
    objek: ObjekBerkas,
}

pub(crate) fn pola_cari(cari: Option<&str>) -> Option<String> {
    let c = cari.map(str::trim).filter(|c| !c.is_empty())?;
    let aman: String = c
        .chars()
        .take(100)
        .flat_map(|k| match k {
            '%' | '_' | '\\' => vec!['\\', k],
            _ => vec![k],
        })
        .collect();
    Some(format!("%{aman}%"))
}

/// Tugas menunggu tindakan Anda: berkas yang statusnya sedang menunggu aksi dari peran Anda, di dalam cakupan Anda.
#[utoipa::path(get, path = "/api/inbox", params(ParameterInbox), responses(
    (status = 200, body = HalamanInbox),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
))]
pub async fn inbox(
    State(status): State<Status>,
    pengguna: Pengguna,
    Query(q): Query<ParameterInbox>,
) -> Result<Json<HalamanInbox>, GalatApi> {
    let halaman = q.halaman.unwrap_or(1).max(1);
    let ukuran = q.ukuran.unwrap_or(UKURAN_BAWAAN).clamp(1, UKURAN_MAKS);

    let berjalan_tanpa_pembimbing = jumlah_berjalan_tanpa_pembimbing(&status.db, &pengguna).await?;
    let penempatan_tanpa_mentor = jumlah_penempatan_tanpa_mentor(&status.db, &pengguna).await?;

    let transisi = workflow::transisi_biasa_per_status(&status.db).await?;
    // Status yang menunggu aksi salah satu peran pengguna (penyaring kasar; keputusan akhir di bawah).
    let status_relevan: Vec<String> = transisi
        .iter()
        .filter(|(_, baris)| {
            baris.iter().any(|b| {
                b.peran
                    .is_some_and(|p| pengguna.peran.iter().any(|x| x.peran == p))
            })
        })
        .map(|(s, _)| s.sebagai_str().to_string())
        .collect();
    if status_relevan.is_empty() {
        return Ok(Json(HalamanInbox {
            tugas: vec![],
            total: 0,
            halaman: halaman as i64,
            ukuran: ukuran as i64,
            per_status: vec![],
            berjalan_tanpa_pembimbing,
            penempatan_tanpa_mentor,
        }));
    }

    // Penyempit performa saja: pengguna yang HANYA mahasiswa tidak perlu memuat berkas orang lain.
    // Keputusan akses tetap dari `peran_boleh_lihat_berkas` di bawah.
    let hanya_mahasiswa = pengguna
        .peran
        .iter()
        .all(|p| p.peran == crate::auth::Peran::Mahasiswa);
    let pemilik = hanya_mahasiswa.then_some(pengguna.id);
    let pola = pola_cari(q.cari.as_deref());

    let baris = sqlx::query!(
        r#"SELECT b.id, b.status AS "status: StatusBerkas", b.tahap AS "tahap?",
                  to_char(b.status_sejak AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "status_sejak!",
                  (b.status_sejak AT TIME ZONE 'Asia/Jakarta')::date AS "sejak_wib!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  m.nim, m.nama AS mahasiswa, pr.nama AS prodi,
                  m.pengguna_id AS mahasiswa_pengguna_id, m.prodi_id, pr.fakultas,
                  d.pengguna_id AS "dosen_pengguna_id?",
                  l.mitra_id AS "mitra_id?",
                  pe.mentor_id AS "mentor_id?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = m.prodi_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = pe.lowongan_id
           WHERE b.status = ANY($1::text[]::status_berkas[])
             AND ($2::uuid IS NULL OR m.pengguna_id = $2)
             AND ($3::text IS NULL OR m.nama ILIKE $3 OR m.nim ILIKE $3)
           ORDER BY b.status_sejak, b.id"#,
        &status_relevan,
        pemilik,
        pola
    )
    .fetch_all(&status.db)
    .await?;

    let kandidat: Vec<Kandidat> = baris
        .into_iter()
        .map(|r| Kandidat {
            id: r.id,
            status: r.status,
            tahap: r.tahap,
            status_sejak: r.status_sejak,
            tenggat: tenggat_pemeriksa(r.status, r.sejak_wib),
            hari_ini: r.hari_ini,
            nim: r.nim,
            mahasiswa: r.mahasiswa,
            prodi: r.prodi,
            objek: ObjekBerkas {
                berkas_id: r.id,
                mahasiswa_pengguna_id: r.mahasiswa_pengguna_id,
                prodi_id: r.prodi_id,
                fakultas: r.fakultas,
                dosen_pembimbing_pengguna_id: r.dosen_pengguna_id,
                mitra_id: r.mitra_id,
                mentor_pengguna_id: r.mentor_id,
            },
        })
        // Cakupan: SATU aturan yang sama dengan detail berkas dan mesin status.
        .filter(|k| {
            pengguna
                .peran
                .iter()
                .any(|p| peran_boleh_lihat_berkas(pengguna.id, p, &k.objek))
        })
        .collect();

    let ids: Vec<Uuid> = kandidat.iter().map(|k| k.id).collect();
    let terakhir = workflow::pelaku_terakhir_banyak(&status.db, &ids).await?;
    let kosong = Vec::new();

    let mut semua: Vec<TugasInbox> = Vec::new();
    for k in kandidat {
        let Some(baris_status) = transisi.get(&k.status) else {
            continue;
        };
        let aksi: Vec<AksiTersedia> = workflow::aksi_dari_data(
            &pengguna,
            &k.objek,
            baris_status,
            terakhir.get(&k.id).unwrap_or(&kosong),
        );
        if !aksi.iter().any(workflow::adalah_tugas) {
            continue;
        }
        semua.push(TugasInbox {
            berkas_id: k.id,
            mahasiswa: k.mahasiswa,
            nim: k.nim,
            prodi: k.prodi,
            status: k.status,
            status_label: k.status.label(),
            tahap: k.tahap,
            status_sejak: k.status_sejak,
            tenggat: k.tenggat.map(|t| t.to_string()),
            lewat_tenggat: k.tenggat.is_some_and(|t| k.hari_ini > t),
            aksi_tersedia: aksi,
        });
    }

    let total = semua.len() as i64;
    // Urut menurut urutan status di alur (SEMUA), bukan abjad.
    let mut hitung: BTreeMap<usize, (StatusBerkas, i64)> = BTreeMap::new();
    for t in &semua {
        let idx = StatusBerkas::SEMUA
            .iter()
            .position(|s| *s == t.status)
            .unwrap_or(0);
        hitung.entry(idx).or_insert((t.status, 0)).1 += 1;
    }
    let per_status = hitung
        .into_values()
        .map(|(s, jumlah)| JumlahPerStatus {
            status: s,
            status_label: s.label(),
            jumlah,
        })
        .collect();

    let tugas = semua
        .into_iter()
        .skip((halaman - 1).saturating_mul(ukuran))
        .take(ukuran)
        .collect();

    Ok(Json(HalamanInbox {
        tugas,
        total,
        halaman: halaman as i64,
        ukuran: ukuran as i64,
        per_status,
        berjalan_tanpa_pembimbing,
        penempatan_tanpa_mentor,
    }))
}
