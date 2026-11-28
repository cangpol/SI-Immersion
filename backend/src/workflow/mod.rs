//! Mesin status Berkas Immersion. Satu-satunya jalan mengubah `berkas_immersion.status`:
//! `jalankan_aksi` memvalidasi aksi terhadap status saat ini, peran, cakupan, dan prasyarat,
//! lalu mengubah status, menulis riwayat, audit, dan antrean notifikasi dalam SATU transaksi.
//! Status tujuan dan pemilik aksi dibaca dari tabel `transisi_berkas`, tidak ditulis ulang di kode.

pub mod aksi;
pub mod mentor;
pub mod notifikasi;
pub mod pembimbing;
pub mod peran;
pub mod prasyarat;
pub mod status;
pub mod tenggat;

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::ToSchema;

pub use aksi::Aksi;
pub use status::StatusBerkas;

use crate::{
    audit::{self, Entri},
    auth::{
        cakupan::{muat_objek_berkas, peran_boleh_lihat_berkas, wajib_dalam_cakupan, ObjekBerkas},
        Pengguna, Peran,
    },
    error::GalatApi,
    konteks::KonteksPermintaan,
};

/// Siapa/apa yang memicu aksi. Endpoint publik HANYA membuat `Pengguna`; jenis lain dipakai modul
/// yang berwenang (Gate, Kasus, Matching/LA, job sistem) setelah menjalankan validasi miliknya sendiri.
pub enum Pemicu<'a> {
    /// Aksi langsung oleh pengguna (POST /api/berkas/{id}/aksi).
    Pengguna(&'a Pengguna),
    /// Keputusan pimpinan lewat Paket Gate (per angkatan, bukan per mahasiswa). Dipanggil modul Gate, yang sudah
    /// memeriksa paketnya. `peran` adalah peran penetap yang berlaku (dari konfigurasi gate, dibekukan di paket):
    /// peran pada baris `transisi_berkas` hanyalah nilai bawaan (Rektor) dan diganti oleh peran ini.
    Gate {
        pengguna: &'a Pengguna,
        peran: Peran,
    },
    /// Aksi yang butuh data modul lain (shortlist, lowongan, LA). Pemanggil WAJIB sudah memeriksa
    /// cakupan sesuai modulnya; di sini hanya peran yang diperiksa.
    Modul(&'a Pengguna),
    /// Aksi yang pemiliknya mengikuti jenis kasus (akademik, nonakademik, mitra). Dipanggil modul Kasus.
    /// Penanggung jawab kasus ditetapkan per kasus saat triase, bukan diturunkan dari cakupan berkas; karena itu
    /// pemanggil WAJIB sudah memastikan pelaku adalah penanggung jawab kasus ini. Di sini hanya peran yang diperiksa.
    Kasus {
        pengguna: &'a Pengguna,
        kondisi: &'a str,
    },
    /// Dijalankan job terjadwal (mis. kedaluwarsa).
    Sistem,
}

impl Pemicu<'_> {
    fn pengguna(&self) -> Option<&Pengguna> {
        match self {
            Self::Pengguna(p) | Self::Modul(p) => Some(p),
            Self::Gate { pengguna, .. } => Some(pengguna),
            Self::Kasus { pengguna, .. } => Some(pengguna),
            Self::Sistem => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kategori {
    Biasa,
    Gate,
    Sistem,
    Kasus,
    Modul,
}

#[derive(Debug, Clone)]
pub struct BarisTransisi {
    pub dari: StatusBerkas,
    pub aksi: String,
    pub ke: StatusBerkas,
    pub peran: Option<Peran>,
    pub kondisi: Option<String>,
    pub oleh_sistem: bool,
    pub melalui_paket_gate: bool,
    pub hanya_modul: bool,
    pub wajib_alasan: bool,
    pub wajib_beda_dari: Vec<String>,
}

impl BarisTransisi {
    fn kategori(&self) -> Kategori {
        if self.oleh_sistem {
            Kategori::Sistem
        } else if self.melalui_paket_gate {
            Kategori::Gate
        } else if self.kondisi.is_some() {
            Kategori::Kasus
        } else if self.hanya_modul {
            Kategori::Modul
        } else {
            Kategori::Biasa
        }
    }
}

async fn baris_untuk_aksi(
    koneksi: &mut PgConnection,
    dari: StatusBerkas,
    aksi: &str,
) -> Result<Vec<BarisTransisi>, sqlx::Error> {
    sqlx::query_as!(
        BarisTransisi,
        r#"SELECT dari_status AS "dari: StatusBerkas", aksi, ke_status AS "ke: StatusBerkas",
                  peran AS "peran?: Peran", kondisi, oleh_sistem, melalui_paket_gate, hanya_modul,
                  wajib_alasan, wajib_beda_dari AS "wajib_beda_dari!"
           FROM transisi_berkas
           WHERE dari_status = $1::text::status_berkas AND aksi = $2"#,
        dari.sebagai_str(),
        aksi
    )
    .fetch_all(koneksi)
    .await
}

async fn baris_dari_status(
    koneksi: &mut PgConnection,
    dari: StatusBerkas,
) -> Result<Vec<BarisTransisi>, sqlx::Error> {
    sqlx::query_as!(
        BarisTransisi,
        r#"SELECT dari_status AS "dari: StatusBerkas", aksi, ke_status AS "ke: StatusBerkas",
                  peran AS "peran?: Peran", kondisi, oleh_sistem, melalui_paket_gate, hanya_modul,
                  wajib_alasan, wajib_beda_dari AS "wajib_beda_dari!"
           FROM transisi_berkas
           WHERE dari_status = $1::text::status_berkas
           ORDER BY aksi, kondisi NULLS FIRST"#,
        dari.sebagai_str()
    )
    .fetch_all(koneksi)
    .await
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HasilAksi {
    pub berkas_id: Uuid,
    pub dari: StatusBerkas,
    pub ke: StatusBerkas,
    pub versi: i32,
}

struct BerkasKunci {
    id: Uuid,
    status: StatusBerkas,
    program_id: Option<Uuid>,
    mahasiswa_id: Uuid,
    mahasiswa_pengguna_id: Option<Uuid>,
}

const MAKS_ALASAN: usize = 1000;

/// Menjalankan satu aksi pada satu berkas. Urutan pemeriksaan (dan galatnya):
/// berkas ada (404) → pelaku boleh melihat berkas (403) → aksi sah dari status ini (409) → pelaku memegang peran
/// pemilik dan berada di cakupannya (403) → alasan bila wajib (422) → pengaju bukan penyetuju (403) →
/// prasyarat Aturan Skema (422) → ubah status + riwayat + audit + notifikasi, semuanya atomik.
pub async fn jalankan_aksi(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pemicu: Pemicu<'_>,
    berkas_id: Uuid,
    aksi: Aksi,
    alasan: Option<&str>,
) -> Result<HasilAksi, GalatApi> {
    let mut tx = db.begin().await?;
    match proses(&mut tx, konteks, pemicu, berkas_id, aksi, alasan).await {
        Ok(hasil) => {
            tx.commit().await?;
            Ok(hasil)
        }
        Err(e) => {
            // Rollback eksplisit: kunci baris dan transaksi tidak boleh menggantung di pool.
            let _ = tx.rollback().await;
            Err(e)
        }
    }
}

/// Sama dengan `jalankan_aksi`, tetapi di dalam transaksi milik pemanggil. Dipakai modul yang harus mengubah
/// data modulnya dan status berkas secara atomik (mis. penerimaan kandidat). Pemanggil yang menerima `Err`
/// WAJIB membatalkan transaksinya (cukup menjatuhkannya); perubahan sebagian tidak boleh di-commit.
pub async fn jalankan_aksi_dalam(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pemicu: Pemicu<'_>,
    berkas_id: Uuid,
    aksi: Aksi,
    alasan: Option<&str>,
) -> Result<HasilAksi, GalatApi> {
    proses(tx, konteks, pemicu, berkas_id, aksi, alasan).await
}

async fn proses(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pemicu: Pemicu<'_>,
    berkas_id: Uuid,
    aksi: Aksi,
    alasan: Option<&str>,
) -> Result<HasilAksi, GalatApi> {
    // Kunci baris: dua aksi serentak pada berkas yang sama dijalankan bergantian; yang kedua melihat status baru.
    let berkas = sqlx::query_as!(
        BerkasKunci,
        r#"SELECT b.id, b.status AS "status: StatusBerkas", b.program_id, b.mahasiswa_id,
                  m.pengguna_id AS mahasiswa_pengguna_id
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.id = $1
           FOR UPDATE OF b"#,
        berkas_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into())
    })?;

    let objek = muat_objek_berkas(&mut *tx, berkas_id).await?;

    // Pelaku yang tidak boleh melihat berkas tidak boleh tahu apa pun tentang statusnya.
    // Modul dan Kasus memeriksa cakupan sendiri (lihat dokumentasi `Pemicu`).
    let cakupan_didelegasikan = matches!(pemicu, Pemicu::Modul(_) | Pemicu::Kasus { .. });
    if let (Some(p), false) = (pemicu.pengguna(), cakupan_didelegasikan) {
        wajib_dalam_cakupan(p, &objek)?;
    }

    let semua = baris_untuk_aksi(&mut *tx, berkas.status, aksi.sebagai_str()).await?;
    if semua.is_empty() {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Aksi \"{}\" tidak dapat dilakukan saat berkas berstatus \"{}\". Muat ulang berkas untuk melihat aksi yang tersedia.",
            aksi.sebagai_str(),
            berkas.status.label()
        )));
    }
    let baris = pilih_baris(&semua, &pemicu, aksi)?;

    // Gate: peran penetap dari konfigurasi menggantikan nilai bawaan pada baris transisi.
    let peran_berlaku = match &pemicu {
        Pemicu::Gate { peran, .. } => Some(*peran),
        _ => baris.peran,
    };
    if let Some(p) = pemicu.pengguna() {
        periksa_peran_dan_cakupan(p, peran_berlaku, &objek, cakupan_didelegasikan, aksi)?;
    }

    let alasan = alasan.map(str::trim).filter(|a| !a.is_empty());
    if baris.wajib_alasan && alasan.is_none() {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan wajib diisi untuk aksi \"{}\". Tulis alasan singkat agar pihak terkait tahu apa yang harus dilakukan.",
            aksi.sebagai_str()
        )));
    }
    if alasan.is_some_and(|a| a.chars().count() > MAKS_ALASAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan terlalu panjang. Ringkas hingga maksimal {MAKS_ALASAN} karakter."
        )));
    }

    if let Some(p) = pemicu.pengguna() {
        for nama in &baris.wajib_beda_dari {
            if pelaku_terakhir(&mut *tx, berkas_id, nama).await? == Some(p.id) {
                return Err(GalatApi::Dilarang(format!(
                    "Anda sendiri yang melakukan langkah \"{nama}\" pada berkas ini, sehingga Anda tidak dapat \
                     melakukan \"{}\". Langkah ini harus dilakukan orang lain.",
                    aksi.sebagai_str()
                )));
            }
        }
    }

    prasyarat::periksa_prasyarat(
        &mut *tx,
        berkas.id,
        berkas.mahasiswa_id,
        berkas.program_id,
        aksi,
    )
    .await?;

    // Perubahan status. Pagar `status = dari` melindungi bila ada jalur lain yang menyentuh baris ini.
    let versi = sqlx::query_scalar!(
        "UPDATE berkas_immersion SET status = $2::text::status_berkas
         WHERE id = $1 AND status = $3::text::status_berkas
         RETURNING versi",
        berkas.id,
        baris.ke.sebagai_str(),
        berkas.status.sebagai_str()
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::UrutanTidakSah(
            "Status berkas baru saja berubah. Muat ulang lalu coba lagi.".into(),
        )
    })?;

    // Snapshot data SIAKAD saat pengajuan yang lolos cek otomatis (transaksi yang sama).
    if aksi == Aksi::Ajukan {
        sqlx::query!(
            "UPDATE berkas_immersion b
             SET sks_lulus_saat_ajukan = m.sks_lulus, ipk_saat_ajukan = m.ipk
             FROM mahasiswa_siakad m
             WHERE b.id = $1 AND m.id = b.mahasiswa_id",
            berkas.id
        )
        .execute(&mut *tx)
        .await?;
    }

    let pelaku_id = pemicu.pengguna().map(|p| p.id);
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('berkas_immersion', $1, $2, $3, $4, $5, $6::text::peran, $7)",
        berkas.id,
        berkas.status.sebagai_str(),
        baris.ke.sebagai_str(),
        aksi.sebagai_str(),
        pelaku_id,
        peran_berlaku.map(Peran::sebagai_str),
        alasan
    )
    .execute(&mut *tx)
    .await?;

    audit::catat(
        &mut *tx,
        konteks,
        Entri {
            aksi: aksi.sebagai_str(),
            entitas: "berkas_immersion",
            entitas_id: Some(berkas.id),
            peran: peran_berlaku,
            nilai_lama: Some(serde_json::json!({ "status": berkas.status.sebagai_str() })),
            nilai_baru: Some(serde_json::json!({ "status": baris.ke.sebagai_str() })),
            alasan,
        },
    )
    .await?;

    notifikasi::antre(
        &mut *tx,
        notifikasi::PerubahanStatus {
            berkas_id: berkas.id,
            mahasiswa_pengguna_id: berkas.mahasiswa_pengguna_id,
            pelaku_id,
            aksi,
            ke: baris.ke,
            alasan,
        },
    )
    .await?;

    Ok(HasilAksi {
        berkas_id: berkas.id,
        dari: berkas.status,
        ke: baris.ke,
        versi,
    })
}

fn pilih_baris<'a>(
    semua: &'a [BarisTransisi],
    pemicu: &Pemicu<'_>,
    aksi: Aksi,
) -> Result<&'a BarisTransisi, GalatApi> {
    let cocok: Vec<&BarisTransisi> = semua
        .iter()
        .filter(|b| match (pemicu, b.kategori()) {
            (Pemicu::Pengguna(_), Kategori::Biasa)
            | (Pemicu::Gate { .. }, Kategori::Gate)
            | (Pemicu::Modul(_), Kategori::Modul)
            | (Pemicu::Sistem, Kategori::Sistem) => true,
            (Pemicu::Kasus { kondisi, .. }, Kategori::Kasus) => {
                b.kondisi.as_deref() == Some(*kondisi)
            }
            _ => false,
        })
        .collect();

    match cocok.as_slice() {
        [satu] => Ok(satu),
        [] => Err(GalatApi::AksiTidakTersedia(match semua[0].kategori() {
            Kategori::Gate => format!(
                "Aksi \"{}\" diputuskan per angkatan lewat Paket Gate oleh pimpinan, bukan per berkas.",
                aksi.sebagai_str()
            ),
            Kategori::Sistem => format!("Aksi \"{}\" dijalankan otomatis oleh sistem.", aksi.sebagai_str()),
            Kategori::Kasus => format!(
                "Aksi \"{}\" dilakukan lewat penanganan kasus, karena pemiliknya bergantung pada jenis kasus.",
                aksi.sebagai_str()
            ),
            Kategori::Modul => format!(
                "Aksi \"{}\" dilakukan lewat modul matching dan penandatanganan Learning Agreement.",
                aksi.sebagai_str()
            ),
            Kategori::Biasa => format!("Aksi \"{}\" tidak dapat dijalankan dengan cara ini.", aksi.sebagai_str()),
        })),
        _ => {
            tracing::error!(aksi = aksi.sebagai_str(), "lebih dari satu baris transisi cocok; periksa transisi_berkas");
            Err(GalatApi::Internal)
        }
    }
}

fn periksa_peran_dan_cakupan(
    p: &Pengguna,
    peran_wajib: Option<Peran>,
    objek: &ObjekBerkas,
    cakupan_didelegasikan: bool,
    aksi: Aksi,
) -> Result<(), GalatApi> {
    let Some(peran_wajib) = peran_wajib else {
        return Ok(());
    };
    let dimiliki: Vec<_> = p.peran.iter().filter(|x| x.peran == peran_wajib).collect();
    if dimiliki.is_empty() {
        return Err(GalatApi::Dilarang(format!(
            "Aksi \"{}\" hanya dapat dilakukan oleh {}. Hubungi Biro IT bila seharusnya Anda memegang peran ini.",
            aksi.sebagai_str(),
            peran_wajib.label()
        )));
    }
    if !cakupan_didelegasikan
        && !dimiliki
            .iter()
            .any(|x| peran_boleh_lihat_berkas(p.id, x, objek))
    {
        return Err(GalatApi::Dilarang(format!(
            "Berkas ini di luar cakupan peran {} Anda, sehingga aksi \"{}\" tidak dapat dilakukan.",
            peran_wajib.label(),
            aksi.sebagai_str()
        )));
    }
    Ok(())
}

/// Pelaku aksi `nama` yang paling baru pada berkas ini (None bila belum pernah atau dilakukan sistem).
async fn pelaku_terakhir(
    koneksi: &mut PgConnection,
    berkas_id: Uuid,
    nama: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    let baris = sqlx::query_scalar!(
        "SELECT pelaku_id FROM riwayat_status
         WHERE entitas = 'berkas_immersion' AND entitas_id = $1 AND aksi = $2
         ORDER BY id DESC LIMIT 1",
        berkas_id,
        nama
    )
    .fetch_optional(koneksi)
    .await?;
    Ok(baris.flatten())
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AksiTersedia {
    pub aksi: String,
    pub ke_status: StatusBerkas,
    pub wajib_alasan: bool,
}

/// Aksi yang boleh dilakukan pengguna ini pada berkas ini SEKARANG lewat endpoint publik. Hanya petunjuk
/// untuk tampilan; `jalankan_aksi` tetap memeriksa ulang saat aksi dikirim.
pub async fn aksi_tersedia(
    db: &PgPool,
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
    status: StatusBerkas,
) -> Result<Vec<AksiTersedia>, GalatApi> {
    let mut koneksi = db.acquire().await?;
    let semua = baris_dari_status(&mut koneksi, status).await?;

    let terakhir: Vec<(String, Option<Uuid>)> = sqlx::query!(
        r#"SELECT DISTINCT ON (aksi) aksi, pelaku_id FROM riwayat_status
           WHERE entitas = 'berkas_immersion' AND entitas_id = $1
           ORDER BY aksi, id DESC"#,
        objek.berkas_id
    )
    .fetch_all(&mut *koneksi)
    .await?
    .into_iter()
    .map(|r| (r.aksi, r.pelaku_id))
    .collect();

    Ok(aksi_dari_data(pengguna, objek, &semua, &terakhir))
}

/// Pelaku terakhir tiap aksi, per berkas (untuk aturan pengaju != penyetuju).
pub type PelakuTerakhir = Vec<(String, Option<Uuid>)>;

/// Seluruh transisi yang boleh dipicu pengguna langsung (kategori biasa), dikelompokkan per status asal.
/// Dipakai Inbox agar tidak mengulang kueri per berkas.
pub async fn transisi_biasa_per_status(
    db: &PgPool,
) -> Result<HashMap<StatusBerkas, Vec<BarisTransisi>>, sqlx::Error> {
    let semua = sqlx::query_as!(
        BarisTransisi,
        r#"SELECT dari_status AS "dari: StatusBerkas", aksi, ke_status AS "ke: StatusBerkas",
                  peran AS "peran?: Peran", kondisi, oleh_sistem, melalui_paket_gate, hanya_modul,
                  wajib_alasan, wajib_beda_dari AS "wajib_beda_dari!"
           FROM transisi_berkas
           ORDER BY dari_status, aksi"#
    )
    .fetch_all(db)
    .await?;
    let mut peta: HashMap<StatusBerkas, Vec<BarisTransisi>> = HashMap::new();
    for b in semua
        .into_iter()
        .filter(|b| b.kategori() == Kategori::Biasa)
    {
        peta.entry(b.dari).or_default().push(b);
    }
    Ok(peta)
}

/// Pelaku terakhir tiap aksi untuk banyak berkas sekaligus.
pub async fn pelaku_terakhir_banyak(
    db: &PgPool,
    berkas_ids: &[Uuid],
) -> Result<HashMap<Uuid, PelakuTerakhir>, sqlx::Error> {
    let baris = sqlx::query!(
        r#"SELECT DISTINCT ON (entitas_id, aksi) entitas_id AS "entitas_id!", aksi, pelaku_id
           FROM riwayat_status
           WHERE entitas = 'berkas_immersion' AND entitas_id = ANY($1)
           ORDER BY entitas_id, aksi, id DESC"#,
        berkas_ids
    )
    .fetch_all(db)
    .await?;
    let mut peta: HashMap<Uuid, PelakuTerakhir> = HashMap::new();
    for r in baris {
        peta.entry(r.entitas_id)
            .or_default()
            .push((r.aksi, r.pelaku_id));
    }
    Ok(peta)
}

/// Aksi mundur/batal/kedaluwarsa adalah jalan keluar, bukan "tugas berikutnya" (sama dengan aturan notifikasi).
pub fn adalah_tugas(a: &AksiTersedia) -> bool {
    !matches!(a.aksi.as_str(), "mundur" | "batalkan" | "kedaluwarsa")
}

/// Inti aturan "aksi apa yang tersedia": satu tempat, dipakai detail berkas dan Inbox.
pub fn aksi_dari_data(
    pengguna: &Pengguna,
    objek: &ObjekBerkas,
    semua: &[BarisTransisi],
    terakhir: &[(String, Option<Uuid>)],
) -> Vec<AksiTersedia> {
    let mut hasil = Vec::new();
    for b in semua.iter().filter(|b| b.kategori() == Kategori::Biasa) {
        let Some(peran) = b.peran else { continue };
        let berhak = pengguna
            .peran
            .iter()
            .any(|x| x.peran == peran && peran_boleh_lihat_berkas(pengguna.id, x, objek));
        let pernah_mengerjakan = b.wajib_beda_dari.iter().any(|nama| {
            terakhir
                .iter()
                .any(|(a, pelaku)| a == nama && *pelaku == Some(pengguna.id))
        });
        if berhak && !pernah_mengerjakan {
            hasil.push(AksiTersedia {
                aksi: b.aksi.clone(),
                ke_status: b.ke,
                wajib_alasan: b.wajib_alasan,
            });
        }
    }
    hasil
}
