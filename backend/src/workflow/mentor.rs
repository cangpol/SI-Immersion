//! Aksi Mentor oleh PIC Mitra: `tautkan_mentor` (lowongan), `tunjuk_mentor` dan `ganti_mentor` (penempatan aktif),
//! `nonaktifkan_mentor` dan `aktifkan_mentor` (akun). Satu-satunya jalan mengubah `lowongan.mentor_id` dan
//! `penempatan.mentor_id` sesudah penempatan dibuat.
//!
//! Aksi-aksi ini tidak memindahkan status Berkas, sehingga tidak lewat `jalankan_aksi` (CLAUDE.md aturan 3). Peran,
//! cakupan mitra, alasan saat mengganti, `riwayat_status`, dan `jejak_audit` diperiksa dan dicatat di sini.
//!
//! Antrean logbook, laporan, absen, izin, dan progress report diturunkan dari `penempatan.mentor_id` saat dibaca,
//! jadi ikut pindah sendiri begitu Mentor diganti. Umur tugas sengaja tidak direset. Learning Agreement yang sudah
//! dibuat tidak diubah.
//!
//! Urutan kunci: peran Mentor lebih dulu, baru lowongan atau penempatan, sama di semua aksi.

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::ToSchema;

use crate::{
    audit::{self, Entri},
    auth::{jeda, wajib_peran, Cakupan, Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
};

/// Status Berkas yang penempatannya masih memerlukan Mentor (termasuk masa penilaian).
pub const STATUS_BERKAS_BERMENTOR: [&str; 6] = [
    "ditempatkan",
    "la_lengkap",
    "berjalan",
    "intervensi",
    "selesai",
    "dinilai",
];

/// Paling banyak penempatan dalam satu permintaan.
pub const MAKS_PENEMPATAN: usize = 50;
const MAKS_ALASAN: usize = 1000;

pub fn status_bermentor_teks() -> Vec<String> {
    STATUS_BERKAS_BERMENTOR.map(String::from).to_vec()
}

/// Mitra tempat pengguna menjadi PIC (peran yang berlaku saat ini).
pub fn mitra_pic(pengguna: &Pengguna) -> Vec<Uuid> {
    pengguna
        .peran
        .iter()
        .filter_map(|p| match (&p.peran, &p.cakupan) {
            (Peran::PicMitra, Cakupan::Mitra(id)) => Some(*id),
            _ => None,
        })
        .collect()
}

/// Hanya PIC mitra tersebut (403 bagi peran lain dan PIC mitra lain).
pub fn wajib_pic_mitra(pengguna: &Pengguna, mitra_id: Uuid) -> Result<(), GalatApi> {
    wajib_peran(pengguna, &[Peran::PicMitra])?;
    if mitra_pic(pengguna).contains(&mitra_id) {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Anda hanya dapat mengelola Mentor di organisasi tempat Anda menjadi PIC.".into(),
        ))
    }
}

fn periksa_alasan(alasan: Option<&str>, wajib: bool) -> Result<Option<&str>, GalatApi> {
    let alasan = alasan.map(str::trim).filter(|a| !a.is_empty());
    if wajib && alasan.is_none() {
        return Err(GalatApi::DataTidakValid(
            "Alasan wajib diisi. Tulis alasan singkat agar riwayatnya jelas.".into(),
        ));
    }
    if alasan.is_some_and(|a| a.chars().count() > MAKS_ALASAN) {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan terlalu panjang. Ringkas hingga maksimal {MAKS_ALASAN} karakter."
        )));
    }
    Ok(alasan)
}

fn mentor_tidak_memenuhi() -> GalatApi {
    GalatApi::DataTidakValid(
        "Orang ini bukan Mentor aktif di mitra tersebut. Pilih Mentor dari daftar Tim Mentor, atau aktifkan kembali akunnya.".into(),
    )
}

/// Nama Mentor bila ia aktif di mitra itu. Baris perannya dikunci (berbagi) supaya tidak dinonaktifkan di tengah aksi.
async fn kunci_mentor_aktif(
    tx: &mut PgConnection,
    mentor_id: Uuid,
    mitra_id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT p.nama FROM pengguna p
           JOIN peran_pengguna pp ON pp.pengguna_id = p.id AND pp.peran = 'mentor_mitra' AND pp.mitra_id = $2
           WHERE p.id = $1 AND mentor_aktif($1, $2)
           FOR SHARE OF pp"#,
        mentor_id,
        mitra_id
    )
    .fetch_optional(tx)
    .await
}

struct Riwayat<'a> {
    entitas: &'a str,
    id: Uuid,
    dari: &'a str,
    ke: &'a str,
    aksi: &'a str,
    pelaku: Uuid,
    alasan: Option<&'a str>,
}

async fn catat_riwayat(tx: &mut PgConnection, r: Riwayat<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ($1, $2, $3, $4, $5, $6, 'pic_mitra', $7)",
        r.entitas,
        r.id,
        r.dari,
        r.ke,
        r.aksi,
        r.pelaku,
        r.alasan
    )
    .execute(tx)
    .await?;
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

// ---------------------------------------------------------------- lowongan

/// `tautkan_mentor`: menetapkan Mentor sebuah lowongan (status apa pun). Dipakai penempatan BERIKUTNYA; penempatan yang
/// sudah ada diubah lewat `ganti_mentor`. Alasan wajib bila mengganti.
///
/// Urutan pemeriksaan: PIC (403) → lowongan ada (404) → mitra miliknya (403) → bukan Mentor yang sama (409) → alasan
/// bila mengganti (422) → Mentor aktif di mitra itu (422).
pub async fn tautkan_lowongan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    lowongan_id: Uuid,
    mentor_id: Uuid,
    alasan: Option<&str>,
) -> Result<(), GalatApi> {
    wajib_peran(pengguna, &[Peran::PicMitra])?;
    let mitra_id = sqlx::query_scalar!("SELECT mitra_id FROM lowongan WHERE id = $1", lowongan_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| GalatApi::TidakDitemukan("Lowongan tidak ditemukan.".into()))?;
    wajib_pic_mitra(pengguna, mitra_id)?;

    let mut tx = db.begin().await?;
    let mentor = kunci_mentor_aktif(&mut tx, mentor_id, mitra_id).await?;
    let l = sqlx::query!(
        r#"SELECT mentor_id, status::text AS "status!" FROM lowongan WHERE id = $1 FOR UPDATE"#,
        lowongan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if l.mentor_id == Some(mentor_id) {
        return Err(GalatApi::UrutanTidakSah(
            "Orang ini sudah menjadi Mentor lowongan tersebut. Pilih Mentor lain.".into(),
        ));
    }
    let alasan = periksa_alasan(alasan, l.mentor_id.is_some())?;
    if mentor.is_none() {
        return Err(mentor_tidak_memenuhi());
    }

    sqlx::query!(
        "UPDATE lowongan SET mentor_id = $2 WHERE id = $1",
        lowongan_id,
        mentor_id
    )
    .execute(&mut *tx)
    .await?;
    catat_riwayat(
        &mut tx,
        Riwayat {
            entitas: "lowongan",
            id: lowongan_id,
            dari: &l.status,
            ke: &l.status,
            aksi: "tautkan_mentor",
            pelaku: pengguna.id,
            alasan,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        konteks,
        Entri {
            aksi: "tautkan_mentor",
            entitas: "lowongan",
            entitas_id: Some(lowongan_id),
            peran: Some(Peran::PicMitra),
            nilai_lama: Some(json!({ "mentor_id": l.mentor_id })),
            nilai_baru: Some(json!({ "mentor_id": mentor_id })),
            alasan,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

// ---------------------------------------------------------------- penempatan

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiMentorPenempatan {
    /// Penempatan yang belum punya Mentor.
    TunjukMentor,
    /// Penempatan yang sudah punya Mentor; alasan wajib.
    GantiMentor,
}

impl AksiMentorPenempatan {
    pub fn sebagai_str(self) -> &'static str {
        match self {
            Self::TunjukMentor => "tunjuk_mentor",
            Self::GantiMentor => "ganti_mentor",
        }
    }
}

pub struct Perintah<'a> {
    pub aksi: AksiMentorPenempatan,
    pub penempatan_ids: &'a [Uuid],
    pub mentor_id: Uuid,
    pub alasan: Option<&'a str>,
}

pub struct Hasil {
    pub jumlah: usize,
    pub mentor: String,
}

struct Baris {
    id: Uuid,
    berkas_id: Uuid,
    penempatan_aktif: bool,
    status_berkas: String,
    mentor_lama_id: Option<Uuid>,
    mentor_lama: Option<String>,
    mahasiswa: String,
    mahasiswa_pengguna_id: Option<Uuid>,
}

/// `tunjuk_mentor` / `ganti_mentor` pada satu atau banyak penempatan dalam SATU transaksi: semua berhasil atau tidak
/// ada yang berubah. Tiap penempatan punya `riwayat_status` dan `jejak_audit` sendiri.
///
/// Urutan pemeriksaan: PIC (403) → jumlah (422) → penempatan ada (404) → semua di mitra PIC (403) → penempatan masih
/// berjalan dan keberadaan Mentor sesuai aksi (409) → alasan bila mengganti (422) → Mentor aktif di mitra itu (422) →
/// Mentor berbeda dari yang lama (409).
pub async fn jalankan_penempatan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    perintah: Perintah<'_>,
) -> Result<Hasil, GalatApi> {
    wajib_peran(pengguna, &[Peran::PicMitra])?;
    let mut ids = perintah.penempatan_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAKS_PENEMPATAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Pilih 1 sampai {MAKS_PENEMPATAN} mahasiswa dalam satu kali simpan."
        )));
    }

    // Cakupan diperiksa untuk SEMUA lebih dulu, agar data mitra lain tidak terungkap lewat galat. Mitra sebuah
    // penempatan tidak pernah berubah, jadi aman dibaca sebelum penguncian.
    let mitra: Vec<Uuid> = sqlx::query_scalar!(
        "SELECT l.mitra_id FROM penempatan pe JOIN lowongan l ON l.id = pe.lowongan_id WHERE pe.id = ANY($1)",
        &ids
    )
    .fetch_all(db)
    .await?;
    if mitra.len() != ids.len() {
        return Err(GalatApi::TidakDitemukan(
            "Ada penempatan yang tidak ditemukan. Muat ulang daftar lalu pilih kembali.".into(),
        ));
    }
    for m in &mitra {
        wajib_pic_mitra(pengguna, *m)?;
    }

    let mut tx = db.begin().await?;
    let mut daftar_mitra = mitra.clone();
    daftar_mitra.sort_unstable();
    daftar_mitra.dedup();
    let mut nama_mentor = None;
    let mut mentor_sah = true;
    for m in daftar_mitra {
        match kunci_mentor_aktif(&mut tx, perintah.mentor_id, m).await? {
            Some(nama) => nama_mentor = Some(nama),
            None => mentor_sah = false,
        }
    }
    let baris = kunci_dan_muat(&mut tx, &ids).await?;

    for b in &baris {
        if !b.penempatan_aktif || !STATUS_BERKAS_BERMENTOR.contains(&b.status_berkas.as_str()) {
            return Err(GalatApi::UrutanTidakSah(format!(
                "Penempatan {} sudah tidak berjalan, sehingga Mentornya tidak dapat diubah. Hapus dari pilihan.",
                b.mahasiswa
            )));
        }
        match (perintah.aksi, b.mentor_lama_id) {
            (AksiMentorPenempatan::TunjukMentor, Some(_)) => {
                return Err(GalatApi::UrutanTidakSah(format!(
                    "{} sudah punya Mentor. Pakai aksi ganti Mentor dan tulis alasannya.",
                    b.mahasiswa
                )))
            }
            (AksiMentorPenempatan::GantiMentor, None) => {
                return Err(GalatApi::UrutanTidakSah(format!(
                    "{} belum punya Mentor. Pakai aksi tunjuk Mentor.",
                    b.mahasiswa
                )))
            }
            _ => {}
        }
    }
    let alasan = periksa_alasan(
        perintah.alasan,
        perintah.aksi == AksiMentorPenempatan::GantiMentor,
    )?;
    let nama_mentor = nama_mentor
        .filter(|_| mentor_sah)
        .ok_or_else(mentor_tidak_memenuhi)?;
    if let Some(b) = baris
        .iter()
        .find(|b| b.mentor_lama_id == Some(perintah.mentor_id))
    {
        return Err(GalatApi::UrutanTidakSah(format!(
            "{nama_mentor} sudah menjadi Mentor {}. Pilih Mentor lain atau hapus dari pilihan.",
            b.mahasiswa
        )));
    }

    for b in &baris {
        sqlx::query!(
            "UPDATE penempatan SET mentor_id = $2 WHERE id = $1",
            b.id,
            perintah.mentor_id
        )
        .execute(&mut *tx)
        .await?;
        catat_riwayat(
            &mut tx,
            Riwayat {
                entitas: "penempatan",
                id: b.id,
                dari: "aktif",
                ke: "aktif",
                aksi: perintah.aksi.sebagai_str(),
                pelaku: pengguna.id,
                alasan,
            },
        )
        .await?;
        audit::catat(
            &mut tx,
            konteks,
            Entri {
                aksi: perintah.aksi.sebagai_str(),
                entitas: "penempatan",
                entitas_id: Some(b.id),
                peran: Some(Peran::PicMitra),
                nilai_lama: Some(json!({ "berkas_id": b.berkas_id, "mentor_id": b.mentor_lama_id, "mentor": b.mentor_lama })),
                nilai_baru: Some(json!({ "berkas_id": b.berkas_id, "mentor_id": perintah.mentor_id, "mentor": nama_mentor })),
                alasan,
            },
        )
        .await?;
        beri_tahu(&mut tx, b, perintah.mentor_id, &nama_mentor).await?;
    }
    tx.commit().await?;
    Ok(Hasil {
        jumlah: baris.len(),
        mentor: nama_mentor,
    })
}

async fn kunci_dan_muat(tx: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Baris>, sqlx::Error> {
    // Kunci dulu, baru baca gabungannya: nama Mentor lama selalu cocok dengan baris yang terkunci.
    sqlx::query!(
        "SELECT id FROM penempatan WHERE id = ANY($1) ORDER BY id FOR UPDATE",
        ids
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query_as!(
        Baris,
        r#"SELECT pe.id, pe.berkas_id, (pe.status = 'aktif') AS "penempatan_aktif!",
                  b.status::text AS "status_berkas!", pe.mentor_id AS mentor_lama_id, men.nama AS "mentor_lama?",
                  m.nama AS mahasiswa, m.pengguna_id AS mahasiswa_pengguna_id
           FROM penempatan pe
           JOIN berkas_immersion b ON b.id = pe.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN pengguna men ON men.id = pe.mentor_id
           WHERE pe.id = ANY($1)
           ORDER BY m.nama, pe.id"#,
        ids
    )
    .fetch_all(tx)
    .await
}

/// Memberi tahu Mentor baru (berikut tugas yang sudah menunggunya), Mentor lama, dan mahasiswa.
async fn beri_tahu(
    tx: &mut PgConnection,
    b: &Baris,
    mentor_id: Uuid,
    mentor: &str,
) -> Result<(), sqlx::Error> {
    let menunggu = sqlx::query_scalar!(
        r#"SELECT (SELECT count(*) FROM logbook WHERE berkas_id = $1 AND status = 'diajukan')
                + (SELECT count(*) FROM laporan WHERE berkas_id = $1 AND status = 'diunggah')
                + (SELECT count(*) FROM presensi WHERE berkas_id = $1 AND konfirmasi = 'menunggu')
                + (SELECT count(*) FROM izin_presensi WHERE berkas_id = $1 AND status = 'diajukan') AS "n!""#,
        b.berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let mut pesan = format!("Anda ditunjuk sebagai Mentor {}.", b.mahasiswa);
    if menunggu > 0 {
        pesan.push_str(&format!(" {menunggu} tugas menunggu tindakan Anda."));
    }
    antre(
        tx,
        b.berkas_id,
        "mentor_ditunjuk",
        mentor_id,
        &pesan,
        "/modul/pelaksanaan",
    )
    .await?;
    if let Some(lama) = b.mentor_lama_id {
        let pesan = format!(
            "Anda tidak lagi menjadi Mentor {}. Tugasnya dipindahkan ke {mentor}.",
            b.mahasiswa
        );
        antre(tx, b.berkas_id, "mentor_diganti", lama, &pesan, "/").await?;
    }
    if let Some(mahasiswa) = b.mahasiswa_pengguna_id {
        let pesan = format!("Mentor Anda di tempat magang: {mentor}.");
        antre(
            tx,
            b.berkas_id,
            "mentor_ditunjuk",
            mahasiswa,
            &pesan,
            "/modul/pelaksanaan",
        )
        .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- akun

struct AkunMentor {
    peran_id: Uuid,
    berlaku: bool,
    akun_aktif: bool,
    email: String,
}

/// Baris peran Mentor orang ini di mitra tersebut (berlaku atau sudah berakhir), terkunci.
async fn kunci_akun(
    tx: &mut PgConnection,
    mitra_id: Uuid,
    mentor_id: Uuid,
) -> Result<AkunMentor, GalatApi> {
    sqlx::query_as!(
        AkunMentor,
        r#"SELECT pp.id AS peran_id, (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now()) AS "berlaku!",
                  p.aktif AS akun_aktif, p.email
           FROM peran_pengguna pp JOIN pengguna p ON p.id = pp.pengguna_id
           WHERE pp.pengguna_id = $1 AND pp.peran = 'mentor_mitra' AND pp.mitra_id = $2
           FOR UPDATE OF pp, p"#,
        mentor_id,
        mitra_id
    )
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Orang ini bukan anggota Tim Mentor organisasi Anda.".into())
    })
}

/// `nonaktifkan_mentor`: peran Mentor di mitra ini berakhir SEKARANG, tautan lowongannya dilepas, dan bila akun tidak
/// punya peran lain (mis. bukan PIC) akunnya dimatikan: tidak bisa masuk, sesi terbuka dan OTP yang belum dipakai
/// dibatalkan. Penempatan yang masih dipegangnya tidak diubah; ditandai perlu Mentor baru. Alasan wajib.
pub async fn nonaktifkan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    mitra_id: Uuid,
    mentor_id: Uuid,
    alasan: Option<&str>,
) -> Result<(), GalatApi> {
    wajib_pic_mitra(pengguna, mitra_id)?;
    let mut tx = db.begin().await?;
    let akun = kunci_akun(&mut tx, mitra_id, mentor_id).await?;
    if !akun.berlaku {
        return Err(GalatApi::UrutanTidakSah(
            "Mentor ini sudah nonaktif. Muat ulang daftar.".into(),
        ));
    }
    let alasan = periksa_alasan(alasan, true)?;

    sqlx::query!(
        "UPDATE peran_pengguna SET berlaku_sampai = now() WHERE id = $1",
        akun.peran_id
    )
    .execute(&mut *tx)
    .await?;
    let punya_peran_lain = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM peran_pengguna
             WHERE pengguna_id = $1 AND berlaku_mulai <= now()
               AND (berlaku_sampai IS NULL OR berlaku_sampai > now())) AS "ada!""#,
        mentor_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !punya_peran_lain {
        sqlx::query!("UPDATE pengguna SET aktif = false WHERE id = $1", mentor_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "UPDATE sesi SET dicabut_pada = now() WHERE pengguna_id = $1 AND dicabut_pada IS NULL",
            mentor_id
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE otp_login SET terpakai_pada = now() WHERE pengguna_id = $1 AND terpakai_pada IS NULL",
            mentor_id
        )
        .execute(&mut *tx)
        .await?;
    }

    let lowongan = sqlx::query!(
        r#"SELECT id, status::text AS "status!" FROM lowongan
           WHERE mentor_id = $1 AND mitra_id = $2 ORDER BY id FOR UPDATE"#,
        mentor_id,
        mitra_id
    )
    .fetch_all(&mut *tx)
    .await?;
    for l in &lowongan {
        sqlx::query!("UPDATE lowongan SET mentor_id = NULL WHERE id = $1", l.id)
            .execute(&mut *tx)
            .await?;
        catat_riwayat(
            &mut tx,
            Riwayat {
                entitas: "lowongan",
                id: l.id,
                dari: &l.status,
                ke: &l.status,
                aksi: "lepas_mentor",
                pelaku: pengguna.id,
                alasan,
            },
        )
        .await?;
    }

    catat_riwayat(
        &mut tx,
        Riwayat {
            entitas: "mentor_mitra",
            id: mentor_id,
            dari: "aktif",
            ke: "nonaktif",
            aksi: "nonaktifkan_mentor",
            pelaku: pengguna.id,
            alasan,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        konteks,
        Entri {
            aksi: "nonaktifkan_mentor",
            entitas: "mentor_mitra",
            entitas_id: Some(mentor_id),
            peran: Some(Peran::PicMitra),
            nilai_lama: Some(json!({ "mitra_id": mitra_id, "aktif": true })),
            nilai_baru: Some(json!({
                "mitra_id": mitra_id,
                "aktif": false,
                "akun_dimatikan": !punya_peran_lain,
                "lowongan_dilepas": lowongan.iter().map(|l| l.id).collect::<Vec<_>>(),
            })),
            alasan,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// `aktifkan_mentor`: peran Mentor berlaku lagi. Bila akunnya dimatikan, akun hidup kembali dengan kata sandi
/// sementara baru (`hash_sandi_baru`); mengembalikan `true` bila kata sandi itu dipakai. Tautan lowongan dan
/// penempatan tidak dipulihkan otomatis.
pub async fn aktifkan(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    mitra_id: Uuid,
    mentor_id: Uuid,
    alasan: Option<&str>,
    hash_sandi_baru: &str,
) -> Result<bool, GalatApi> {
    wajib_pic_mitra(pengguna, mitra_id)?;
    let mut tx = db.begin().await?;
    let akun = kunci_akun(&mut tx, mitra_id, mentor_id).await?;
    if akun.berlaku && akun.akun_aktif {
        return Err(GalatApi::UrutanTidakSah(
            "Mentor ini masih aktif. Muat ulang daftar.".into(),
        ));
    }
    let alasan = periksa_alasan(alasan, false)?;
    if !akun.akun_aktif {
        // PIC hanya boleh menghidupkan akun yang memang hanya berperan Mentor di organisasinya.
        let peran_lain = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM peran_pengguna WHERE pengguna_id = $1 AND id <> $2) AS "ada!""#,
            mentor_id,
            akun.peran_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if peran_lain {
            return Err(GalatApi::UrutanTidakSah(
                "Akun ini punya peran lain dan dinonaktifkan di luar Tim Mentor. Hubungi Biro IT."
                    .into(),
            ));
        }
        sqlx::query!(
            "UPDATE pengguna SET aktif = true, kata_sandi_hash = $2, wajib_ganti_sandi = true WHERE id = $1",
            mentor_id,
            hash_sandi_baru
        )
        .execute(&mut *tx)
        .await?;
        // Kata sandinya baru, jadi jeda dari percobaan dengan kata sandi lama dilepas.
        jeda::hapus_email(&mut *tx, &akun.email).await?;
    }
    sqlx::query!(
        "UPDATE peran_pengguna SET berlaku_sampai = NULL WHERE id = $1",
        akun.peran_id
    )
    .execute(&mut *tx)
    .await?;
    catat_riwayat(
        &mut tx,
        Riwayat {
            entitas: "mentor_mitra",
            id: mentor_id,
            dari: "nonaktif",
            ke: "aktif",
            aksi: "aktifkan_mentor",
            pelaku: pengguna.id,
            alasan,
        },
    )
    .await?;
    audit::catat(
        &mut tx,
        konteks,
        Entri {
            aksi: "aktifkan_mentor",
            entitas: "mentor_mitra",
            entitas_id: Some(mentor_id),
            peran: Some(Peran::PicMitra),
            nilai_lama: Some(json!({ "mitra_id": mitra_id, "aktif": false })),
            // Kata sandi sementara TIDAK dicatat di mana pun.
            nilai_baru: Some(json!({ "mitra_id": mitra_id, "aktif": true, "kata_sandi_diganti": !akun.akun_aktif })),
            alasan,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(!akun.akun_aktif)
}
