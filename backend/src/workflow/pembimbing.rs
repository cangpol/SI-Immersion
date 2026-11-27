//! Penunjukan Dosen Pembimbing (`tunjuk_pembimbing`, `ganti_pembimbing`). Satu-satunya jalan mengubah
//! `berkas_immersion.dosen_pembimbing_id`.
//!
//! Aksi ini TIDAK memindahkan status Berkas, sehingga tidak lewat `jalankan_aksi` (`transisi_berkas` menolak status
//! asal yang sama dengan tujuan). Pemeriksaan status, peran, dan cakupannya tetap berada di satu fungsi di sini, dan
//! frontend hanya mengirim aksi.
//!
//! Antrean logbook, laporan, penilaian, dan Inbox Dosen diturunkan dari kolom ini saat dibaca, jadi ikut pindah
//! sendiri begitu pembimbing diganti. Umur tugas (`status_sejak`) sengaja tidak direset: mahasiswa sudah menunggu.

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::ToSchema;

use super::StatusBerkas;
use crate::{
    audit::{self, Entri},
    auth::{wajib_peran, Cakupan, Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
};

/// Status Berkas yang pembimbingnya boleh ditunjuk atau diganti: Eligible sampai Berjalan, termasuk Intervensi
/// (masih masa pelaksanaan). Dipakai juga untuk menghitung "bimbingan aktif" seorang dosen.
pub const STATUS_BIMBINGAN: [StatusBerkas; 7] = [
    StatusBerkas::Eligible,
    StatusBerkas::Matching,
    StatusBerkas::DiterimaMitra,
    StatusBerkas::Ditempatkan,
    StatusBerkas::LaLengkap,
    StatusBerkas::Berjalan,
    StatusBerkas::Intervensi,
];

/// Paling banyak berkas dalam satu permintaan.
pub const MAKS_BERKAS: usize = 50;
const MAKS_ALASAN: usize = 1000;

pub fn status_bimbingan_teks() -> Vec<String> {
    STATUS_BIMBINGAN
        .iter()
        .map(|s| s.sebagai_str().to_string())
        .collect()
}

/// Prodi yang dipimpin pengguna (peran Kaprodi yang berlaku saat ini).
pub fn prodi_kaprodi(pengguna: &Pengguna) -> Vec<Uuid> {
    pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::Kaprodi, Cakupan::Prodi(id)) => Some(*id),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiPembimbing {
    /// Berkas yang belum punya pembimbing.
    TunjukPembimbing,
    /// Berkas yang sudah punya pembimbing; alasan wajib.
    GantiPembimbing,
}

impl AksiPembimbing {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::TunjukPembimbing => "tunjuk_pembimbing",
            Self::GantiPembimbing => "ganti_pembimbing",
        }
    }
}

pub struct Perintah<'a> {
    pub aksi: AksiPembimbing,
    pub berkas_ids: &'a [Uuid],
    pub dosen_id: Uuid,
    pub alasan: Option<&'a str>,
}

pub struct Hasil {
    pub jumlah: usize,
    pub dosen: String,
}

struct Baris {
    id: Uuid,
    status: StatusBerkas,
    dosen_lama_id: Option<Uuid>,
    dosen_lama: Option<String>,
    dosen_lama_pengguna_id: Option<Uuid>,
    mahasiswa: String,
    nim: String,
    prodi_id: Uuid,
    mahasiswa_pengguna_id: Option<Uuid>,
}

struct DosenBaru {
    nama: String,
    pengguna_id: Uuid,
    /// Prodi tempat peran Dosen Pembimbingnya berlaku sekarang.
    prodi: Vec<Uuid>,
}

/// Menjalankan satu aksi pembimbing pada satu atau banyak berkas dalam SATU transaksi: semua berhasil atau tidak ada
/// yang berubah. Tiap berkas tetap punya baris `riwayat_status` dan `jejak_audit` sendiri.
///
/// Urutan pemeriksaan (dan galatnya): peran Kaprodi (403) → jumlah berkas (422) → berkas ada (404) → semua di prodi
/// Kaprodi (403) → status dan keberadaan pembimbing (409) → alasan (422) → dosen memenuhi syarat (422) → dosen
/// berbeda dari yang lama (409).
pub async fn jalankan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    perintah: Perintah<'_>,
) -> Result<Hasil, GalatApi> {
    wajib_peran(pengguna, &[Peran::Kaprodi])?;
    let mut ids = perintah.berkas_ids.to_vec();
    // Urut dan unik: urutan kunci yang tetap mencegah dua permintaan saling mengunci.
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAKS_BERKAS {
        return Err(GalatApi::DataTidakValid(format!(
            "Pilih 1 sampai {MAKS_BERKAS} berkas dalam satu kali simpan."
        )));
    }

    let mut tx = db.begin().await?;
    let baris = kunci_dan_muat(&mut tx, &ids).await?;
    if baris.len() != ids.len() {
        return Err(GalatApi::TidakDitemukan(
            "Ada berkas yang tidak ditemukan. Muat ulang daftar lalu pilih kembali.".into(),
        ));
    }

    // Cakupan diperiksa untuk SEMUA berkas lebih dulu, agar status berkas prodi lain tidak terungkap lewat galat.
    let prodi = prodi_kaprodi(pengguna);
    if baris.iter().any(|b| !prodi.contains(&b.prodi_id)) {
        return Err(GalatApi::Dilarang(
            "Anda hanya dapat menunjuk pembimbing untuk mahasiswa di prodi yang Anda pimpin."
                .into(),
        ));
    }

    for b in &baris {
        if !STATUS_BIMBINGAN.contains(&b.status) {
            return Err(GalatApi::UrutanTidakSah(format!(
                "Berkas {} ({}) berstatus \"{}\". Pembimbing hanya dapat ditunjuk atau diganti dari Eligible sampai pelaksanaan berjalan. Hapus berkas ini dari pilihan.",
                b.mahasiswa,
                b.nim,
                b.status.label()
            )));
        }
        match (perintah.aksi, b.dosen_lama_id) {
            (AksiPembimbing::TunjukPembimbing, Some(_)) => {
                return Err(GalatApi::UrutanTidakSah(format!(
                    "{} ({}) sudah punya Dosen Pembimbing. Pakai aksi ganti pembimbing dan tulis alasannya.",
                    b.mahasiswa, b.nim
                )))
            }
            (AksiPembimbing::GantiPembimbing, None) => {
                return Err(GalatApi::UrutanTidakSah(format!(
                    "{} ({}) belum punya Dosen Pembimbing. Pakai aksi tunjuk pembimbing.",
                    b.mahasiswa, b.nim
                )))
            }
            _ => {}
        }
    }

    let alasan = perintah.alasan.map(str::trim).filter(|a| !a.is_empty());
    if perintah.aksi == AksiPembimbing::GantiPembimbing && alasan.is_none() {
        return Err(GalatApi::DataTidakValid(
            "Alasan wajib diisi saat mengganti pembimbing. Tulis alasan singkat agar riwayatnya jelas.".into(),
        ));
    }
    if alasan.is_some_and(|a| a.chars().count() > MAKS_ALASAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan terlalu panjang. Ringkas hingga maksimal {MAKS_ALASAN} karakter."
        )));
    }

    let dosen = muat_dosen(&mut tx, perintah.dosen_id)
        .await?
        .ok_or_else(|| {
            GalatApi::DataTidakValid(
                "Dosen ini tidak berperan Dosen Pembimbing aktif. Pilih dosen dari daftar, atau minta Biro IT mengaktifkan perannya.".into(),
            )
        })?;
    for b in &baris {
        if !dosen.prodi.contains(&b.prodi_id) {
            return Err(GalatApi::DataTidakValid(format!(
                "{} tidak berperan Dosen Pembimbing di prodi {} ({}). Pilih dosen dari prodi mahasiswa itu.",
                dosen.nama, b.mahasiswa, b.nim
            )));
        }
        if b.dosen_lama_id == Some(perintah.dosen_id) {
            return Err(GalatApi::UrutanTidakSah(format!(
                "{} sudah menjadi pembimbing {} ({}). Pilih dosen lain atau hapus berkas ini dari pilihan.",
                dosen.nama, b.mahasiswa, b.nim
            )));
        }
    }

    for b in &baris {
        sqlx::query!(
            "UPDATE berkas_immersion SET dosen_pembimbing_id = $2 WHERE id = $1",
            b.id,
            perintah.dosen_id
        )
        .execute(&mut *tx)
        .await?;
        // Status tidak berubah: dari dan ke sama. Yang dicatat adalah aksinya.
        sqlx::query!(
            "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
             VALUES ('berkas_immersion', $1, $2, $2, $3, $4, 'kaprodi', $5)",
            b.id,
            b.status.sebagai_str(),
            perintah.aksi.sebagai_str(),
            pengguna.id,
            alasan
        )
        .execute(&mut *tx)
        .await?;
        audit::catat(
            &mut tx,
            konteks,
            Entri {
                aksi: perintah.aksi.sebagai_str(),
                entitas: "berkas_immersion",
                entitas_id: Some(b.id),
                peran: Some(Peran::Kaprodi),
                nilai_lama: Some(json!({ "dosen_pembimbing_id": b.dosen_lama_id, "dosen_pembimbing": b.dosen_lama })),
                nilai_baru: Some(json!({ "dosen_pembimbing_id": perintah.dosen_id, "dosen_pembimbing": dosen.nama })),
                alasan,
            },
        )
        .await?;
        beri_tahu(&mut tx, b, &dosen).await?;
    }
    tx.commit().await?;
    Ok(Hasil {
        jumlah: baris.len(),
        dosen: dosen.nama,
    })
}

async fn kunci_dan_muat(tx: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Baris>, sqlx::Error> {
    // Kunci dulu, baru baca gabungannya: dengan begitu nama dosen lama selalu cocok dengan baris yang terkunci.
    sqlx::query!(
        "SELECT id FROM berkas_immersion WHERE id = ANY($1) ORDER BY id FOR UPDATE",
        ids
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query_as!(
        Baris,
        r#"SELECT b.id, b.status AS "status: StatusBerkas", b.dosen_pembimbing_id AS dosen_lama_id,
                  d.nama AS "dosen_lama?", d.pengguna_id AS "dosen_lama_pengguna_id?",
                  m.nama AS mahasiswa, m.nim, m.prodi_id, m.pengguna_id AS mahasiswa_pengguna_id
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id
           WHERE b.id = ANY($1)
           ORDER BY m.nama, b.id"#,
        ids
    )
    .fetch_all(tx)
    .await
}

/// Dosen yang boleh dipilih: data dosen dan akunnya aktif, dan peran `dosen_pembimbing` masih berlaku.
async fn muat_dosen(
    tx: &mut PgConnection,
    dosen_id: Uuid,
) -> Result<Option<DosenBaru>, sqlx::Error> {
    sqlx::query_as!(
        DosenBaru,
        r#"SELECT d.nama, p.id AS pengguna_id, array_agg(pp.prodi_id) AS "prodi!: Vec<Uuid>"
           FROM dosen d
           JOIN pengguna p ON p.id = d.pengguna_id
           JOIN peran_pengguna pp ON pp.pengguna_id = p.id AND pp.peran = 'dosen_pembimbing'
                AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
           WHERE d.id = $1 AND d.aktif AND p.aktif AND pp.prodi_id IS NOT NULL
           GROUP BY d.id, p.id"#,
        dosen_id
    )
    .fetch_optional(tx)
    .await
}

/// Memberi tahu dosen baru (berikut tugas yang sudah menunggunya), dosen lama, dan mahasiswa. Notifikasi yang
/// terlanjur dikirim ke dosen lama (mis. peringatan dini) tidak terulang sendiri, jadi ringkasannya disertakan di sini.
async fn beri_tahu(tx: &mut PgConnection, b: &Baris, dosen: &DosenBaru) -> Result<(), sqlx::Error> {
    let menunggu = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM logbook WHERE berkas_id = $1 AND status = 'dikonfirmasi_mentor')
                + (SELECT count(*) FROM laporan WHERE berkas_id = $1 AND status = 'diperiksa_mentor') AS "tugas!",
                  (SELECT count(*) FROM peringatan_tercatat WHERE berkas_id = $1 AND selesai_pada IS NULL) AS "peringatan!""#,
        b.id
    )
    .fetch_one(&mut *tx)
    .await?;
    let mut pesan = format!(
        "Anda ditunjuk sebagai Dosen Pembimbing {} ({}).",
        b.mahasiswa, b.nim
    );
    if menunggu.tugas > 0 {
        pesan.push_str(&format!(
            " {} logbook atau laporan menunggu pemeriksaan Anda.",
            menunggu.tugas
        ));
    }
    if menunggu.peringatan > 0 {
        pesan.push_str(&format!(
            " {} peringatan dini masih terbuka.",
            menunggu.peringatan
        ));
    }
    antre(
        tx,
        b.id,
        "pembimbing_ditunjuk",
        dosen.pengguna_id,
        &pesan,
        "/modul/pelaksanaan",
    )
    .await?;
    if let Some(lama) = b.dosen_lama_pengguna_id {
        let pesan = format!(
            "Anda tidak lagi menjadi Dosen Pembimbing {} ({}). Tugas pemeriksaannya dipindahkan ke {}.",
            b.mahasiswa, b.nim, dosen.nama
        );
        antre(tx, b.id, "pembimbing_diganti", lama, &pesan, "/").await?;
    }
    if let Some(mahasiswa) = b.mahasiswa_pengguna_id {
        let pesan = format!("Dosen Pembimbing Anda: {}.", dosen.nama);
        antre(
            tx,
            b.id,
            "pembimbing_ditunjuk",
            mahasiswa,
            &pesan,
            "/modul/berkas",
        )
        .await?;
    }
    Ok(())
}

async fn antre(
    tx: &mut PgConnection,
    berkas_id: Uuid,
    jenis: &str,
    penerima: Uuid,
    pesan: &str,
    tautan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan)
         VALUES ($1, $2, $3, $4, $5)",
        jenis,
        berkas_id,
        penerima,
        pesan,
        tautan
    )
    .execute(tx)
    .await?;
    Ok(())
}
