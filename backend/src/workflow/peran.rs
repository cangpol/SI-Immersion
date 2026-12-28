//! `beri_peran` dan `cabut_peran` oleh Biro IT (M0). Satu-satunya jalan Biro IT mengubah `peran_pengguna`; dipakai
//! layar Pengguna dan Peran serta impor CSV.
//!
//! Aksi-aksi ini tidak memindahkan status Berkas, sehingga tidak lewat `jalankan_aksi` (CLAUDE.md aturan 3). Peran
//! pelaku, larangan mengubah peran sendiri, cakupan, alasan saat mencabut, `riwayat_status`, dan `jejak_audit`
//! diperiksa dan dicatat di sini.
//!
//! Tiga peran punya pintu sendiri dan sengaja tidak bisa diatur di sini: Mahasiswa (dari SIAKAD saat login SSO
//! pertama), PIC Mitra (undangan Biro Kerja Sama), dan Mentor Mitra (Tim Mentor oleh PIC).

use chrono::NaiveDate;
use serde::Serialize;
use serde_json::json;
use sqlx::{types::Uuid, PgConnection, PgPool};
use utoipa::ToSchema;

use crate::{
    audit::{self, Entri},
    auth::{wajib_peran, Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
};

const MAKS_ALASAN: usize = 1000;

/// Cakupan yang wajib menyertai peran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisCakupan {
    /// Peran tingkat universitas; tanpa prodi atau fakultas.
    Tidak,
    Prodi,
    Fakultas,
}

/// Peran yang diberikan Biro IT, berikut cakupannya.
pub const PERAN_MANUAL: [(Peran, JenisCakupan); 13] = [
    (Peran::DosenPembimbing, JenisCakupan::Prodi),
    (Peran::Kaprodi, JenisCakupan::Prodi),
    (Peran::Dekan, JenisCakupan::Fakultas),
    (Peran::StafBiroImmersion, JenisCakupan::Tidak),
    (Peran::KepalaBiroImmersion, JenisCakupan::Tidak),
    (Peran::BiroKerjaSama, JenisCakupan::Tidak),
    (Peran::WrAkademik, JenisCakupan::Tidak),
    (Peran::Rektor, JenisCakupan::Tidak),
    (Peran::Baa, JenisCakupan::Tidak),
    (Peran::BiroKeuangan, JenisCakupan::Tidak),
    (Peran::BiroKemahasiswaan, JenisCakupan::Tidak),
    (Peran::Lpm, JenisCakupan::Tidak),
    (Peran::BiroIt, JenisCakupan::Tidak),
];

pub fn cakupan_manual(peran: Peran) -> Option<JenisCakupan> {
    PERAN_MANUAL
        .iter()
        .find(|(p, _)| *p == peran)
        .map(|(_, c)| *c)
}

/// Tempat peran non-manual dikelola, untuk pesan dan layar.
pub fn dikelola_di(peran: Peran) -> Option<&'static str> {
    match peran {
        Peran::Mahasiswa => Some("Peran Mahasiswa berasal dari SIAKAD dan dibuat otomatis saat mahasiswa aktif pertama kali masuk lewat SSO."),
        Peran::PicMitra => Some("PIC Mitra dikelola lewat undangan Biro Kerja Sama di modul Mitra."),
        Peran::MentorMitra => Some("Mentor Mitra dikelola PIC Mitra lewat layar Tim Mentor."),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct PeranBaru {
    pub peran: Peran,
    pub prodi_id: Option<Uuid>,
    pub fakultas: Option<String>,
    /// Tanggal WIB; kosong = mulai sekarang.
    pub berlaku_mulai: Option<NaiveDate>,
    /// Tanggal WIB, hari terakhir berlaku (termasuk); kosong = tanpa batas.
    pub berlaku_sampai: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HasilBeri {
    Ditambahkan(Uuid),
    /// Baris lama yang sudah berakhir dipakai lagi (riwayat lamanya ada di jejak audit).
    DiaktifkanKembali(Uuid),
    /// Pengguna sudah memegang peran yang persis sama; tidak ada yang ditulis.
    Tetap(Uuid),
}

fn wajib_bukan_diri(pelaku: &Pengguna, pengguna_id: Uuid) -> Result<(), GalatApi> {
    if pelaku.id == pengguna_id {
        Err(GalatApi::Dilarang(
            "Anda tidak dapat memberi atau mencabut peran milik Anda sendiri. Minta petugas Biro IT lain.".into(),
        ))
    } else {
        Ok(())
    }
}

/// `beri_peran` di dalam transaksi pemanggil. Semua pemeriksaan dilakukan sebelum menulis.
///
/// Urutan pemeriksaan: Biro IT (403) → bukan diri sendiri (403) → peran boleh diberikan manual dan cakupannya tepat
/// (422) → tanggal (422) → pengguna ada (404) dan akun kampus aktif (422) → cakupan dikenal dan data dosen (422) →
/// belum memegang peran itu dengan masa lain (409).
pub async fn beri(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pelaku: &Pengguna,
    pengguna_id: Uuid,
    baru: &PeranBaru,
) -> Result<HasilBeri, GalatApi> {
    wajib_peran(pelaku, &[Peran::BiroIt])?;
    wajib_bukan_diri(pelaku, pengguna_id)?;

    let Some(jenis) = cakupan_manual(baru.peran) else {
        return Err(GalatApi::DataTidakValid(format!(
            "Peran {} tidak diberikan di sini. {}",
            baru.peran.label(),
            dikelola_di(baru.peran).unwrap_or_default()
        )));
    };
    let fakultas = baru
        .fakultas
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty());
    let cakupan_tepat = match jenis {
        JenisCakupan::Tidak => baru.prodi_id.is_none() && fakultas.is_none(),
        JenisCakupan::Prodi => baru.prodi_id.is_some() && fakultas.is_none(),
        JenisCakupan::Fakultas => baru.prodi_id.is_none() && fakultas.is_some(),
    };
    if !cakupan_tepat {
        return Err(GalatApi::DataTidakValid(match jenis {
            JenisCakupan::Tidak => format!(
                "Peran {} berlaku untuk seluruh universitas. Kosongkan prodi dan fakultas.",
                baru.peran.label()
            ),
            JenisCakupan::Prodi => format!(
                "Peran {} wajib memilih satu prodi (tanpa fakultas).",
                baru.peran.label()
            ),
            JenisCakupan::Fakultas => format!(
                "Peran {} wajib memilih satu fakultas (tanpa prodi).",
                baru.peran.label()
            ),
        }));
    }

    // Tanggal dinilai dengan jam server dalam WIB.
    let hari_ini =
        sqlx::query_scalar!(r#"SELECT (now() AT TIME ZONE 'Asia/Jakarta')::date AS "d!""#)
            .fetch_one(&mut *tx)
            .await?;
    if let Some(sampai) = baru.berlaku_sampai {
        if sampai < hari_ini {
            return Err(GalatApi::DataTidakValid(
                "Tanggal akhir masa berlaku sudah lewat. Pilih hari ini atau sesudahnya, atau kosongkan.".into(),
            ));
        }
        if baru.berlaku_mulai.is_some_and(|m| m > sampai) {
            return Err(GalatApi::DataTidakValid(
                "Tanggal mulai tidak boleh sesudah tanggal akhir masa berlaku.".into(),
            ));
        }
    }

    let akun = sqlx::query!(
        r#"SELECT tipe::text AS "tipe!", aktif FROM pengguna WHERE id = $1 FOR UPDATE"#,
        pengguna_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Pengguna tidak ditemukan.".into()))?;
    if akun.tipe != "kampus" || !akun.aktif {
        return Err(GalatApi::DataTidakValid(
            "Peran kampus hanya untuk akun kampus yang aktif.".into(),
        ));
    }

    if let Some(prodi) = baru.prodi_id {
        let ada = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM prodi WHERE id = $1) AS "ada!""#,
            prodi
        )
        .fetch_one(&mut *tx)
        .await?;
        if !ada {
            return Err(GalatApi::DataTidakValid(
                "Prodi tidak dikenal. Pilih dari daftar.".into(),
            ));
        }
    }
    if let Some(f) = fakultas {
        let ada = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM prodi WHERE fakultas = $1) AS "ada!""#,
            f
        )
        .fetch_one(&mut *tx)
        .await?;
        if !ada {
            return Err(GalatApi::DataTidakValid(format!(
                "Fakultas \"{f}\" tidak dikenal. Tulis persis seperti pada data prodi."
            )));
        }
    }
    if baru.peran == Peran::DosenPembimbing {
        let ada = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM dosen WHERE pengguna_id = $1 AND aktif) AS "ada!""#,
            pengguna_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if !ada {
            return Err(GalatApi::DataTidakValid(
                "Pengguna ini belum punya data dosen (NIDN), sehingga tidak akan muncul saat Biro Immersion memilih pembimbing. Daftarkan lewat Impor CSV dengan kolom nidn.".into(),
            ));
        }
    }

    let peran = baru.peran.sebagai_str();
    let lama = sqlx::query!(
        r#"SELECT id,
                  (berlaku_sampai IS NOT NULL AND berlaku_sampai <= now()) AS "berakhir!",
                  (berlaku_sampai IS NOT DISTINCT FROM (($5::date + 1)::timestamp AT TIME ZONE 'Asia/Jakarta')
                   AND ($6::date IS NULL OR (berlaku_mulai AT TIME ZONE 'Asia/Jakarta')::date = $6)) AS "sama!",
                  to_char((berlaku_sampai - interval '1 microsecond') AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD') AS sampai
           FROM peran_pengguna
           WHERE pengguna_id = $1 AND peran = $2::text::peran
             AND prodi_id IS NOT DISTINCT FROM $3 AND fakultas IS NOT DISTINCT FROM $4 AND mitra_id IS NULL
           FOR UPDATE"#,
        pengguna_id,
        peran,
        baru.prodi_id,
        fakultas,
        baru.berlaku_sampai,
        baru.berlaku_mulai
    )
    .fetch_optional(&mut *tx)
    .await?;

    let (id, hasil, dari) = match lama {
        Some(l) if !l.berakhir => {
            if l.sama {
                return Ok(HasilBeri::Tetap(l.id));
            }
            return Err(GalatApi::UrutanTidakSah(format!(
                "Pengguna sudah memegang peran {} ({}). Cabut dulu bila masa berlakunya perlu diubah.",
                baru.peran.label(),
                l.sampai
                    .map(|s| format!("berlaku sampai {s}"))
                    .unwrap_or_else(|| "tanpa batas akhir".into())
            )));
        }
        Some(l) => {
            sqlx::query!(
                "UPDATE peran_pengguna SET
                    berlaku_mulai = COALESCE($2::date::timestamp AT TIME ZONE 'Asia/Jakarta', now()),
                    berlaku_sampai = ($3::date + 1)::timestamp AT TIME ZONE 'Asia/Jakarta'
                 WHERE id = $1",
                l.id,
                baru.berlaku_mulai,
                baru.berlaku_sampai
            )
            .execute(&mut *tx)
            .await?;
            (l.id, HasilBeri::DiaktifkanKembali(l.id), "berakhir")
        }
        None => {
            let id = sqlx::query_scalar!(
                "INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, fakultas, berlaku_mulai, berlaku_sampai)
                 VALUES ($1, $2::text::peran, $3, $4,
                         COALESCE($5::date::timestamp AT TIME ZONE 'Asia/Jakarta', now()),
                         ($6::date + 1)::timestamp AT TIME ZONE 'Asia/Jakarta')
                 RETURNING id",
                pengguna_id,
                peran,
                baru.prodi_id,
                fakultas,
                baru.berlaku_mulai,
                baru.berlaku_sampai
            )
            .fetch_one(&mut *tx)
            .await?;
            (id, HasilBeri::Ditambahkan(id), "tidak_ada")
        }
    };

    let ke = if baru.berlaku_mulai.is_some_and(|m| m > hari_ini) {
        "akan_berlaku"
    } else {
        "berlaku"
    };
    catat(
        tx,
        konteks,
        Catatan {
            id,
            dari,
            ke,
            aksi: "beri_peran",
            pelaku: pelaku.id,
            alasan: None,
            nilai: json!({
                "pengguna_id": pengguna_id,
                "peran": peran,
                "prodi_id": baru.prodi_id,
                "fakultas": fakultas,
                "berlaku_mulai": baru.berlaku_mulai.map(|d| d.to_string()),
                "berlaku_sampai": baru.berlaku_sampai.map(|d| d.to_string()),
            }),
        },
    )
    .await?;
    Ok(hasil)
}

/// `cabut_peran`. Peran yang sedang berlaku diakhiri sekarang (barisnya disimpan); yang belum mulai berlaku dihapus.
/// Akses langsung hilang karena peran dibaca ulang di setiap permintaan.
///
/// Urutan pemeriksaan: Biro IT (403) → peran ada (404) → bukan milik sendiri (403) → peran dikelola di sini (409) →
/// belum berakhir (409) → alasan (422).
pub async fn cabut(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pelaku: &Pengguna,
    peran_pengguna_id: Uuid,
    alasan: &str,
) -> Result<(), GalatApi> {
    wajib_peran(pelaku, &[Peran::BiroIt])?;
    let mut tx = db.begin().await?;
    let p = sqlx::query!(
        r#"SELECT pengguna_id, peran AS "peran: Peran", prodi_id, fakultas,
                  berlaku_mulai > now() AS "belum_mulai!",
                  (berlaku_sampai IS NOT NULL AND berlaku_sampai <= now()) AS "berakhir!"
           FROM peran_pengguna WHERE id = $1 FOR UPDATE"#,
        peran_pengguna_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| GalatApi::TidakDitemukan("Peran tidak ditemukan. Muat ulang halaman.".into()))?;
    wajib_bukan_diri(pelaku, p.pengguna_id)?;
    if let Some(tempat) = dikelola_di(p.peran) {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Peran ini tidak dicabut di sini. {tempat}"
        )));
    }
    if p.berakhir {
        return Err(GalatApi::UrutanTidakSah(
            "Peran ini sudah berakhir. Muat ulang halaman.".into(),
        ));
    }
    let alasan = alasan.trim();
    if alasan.is_empty() || alasan.chars().count() > MAKS_ALASAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan wajib diisi (maksimal {MAKS_ALASAN} karakter)."
        )));
    }

    let (dari, ke) = if p.belum_mulai {
        sqlx::query!(
            "DELETE FROM peran_pengguna WHERE id = $1",
            peran_pengguna_id
        )
        .execute(&mut *tx)
        .await?;
        ("akan_berlaku", "dibatalkan")
    } else {
        // GREATEST menjaga constraint `berlaku_sampai > berlaku_mulai` bila peran baru saja diberikan.
        sqlx::query!(
            "UPDATE peran_pengguna SET berlaku_sampai = GREATEST(now(), berlaku_mulai + interval '1 microsecond')
             WHERE id = $1",
            peran_pengguna_id
        )
        .execute(&mut *tx)
        .await?;
        ("berlaku", "berakhir")
    };
    catat(
        &mut tx,
        konteks,
        Catatan {
            id: peran_pengguna_id,
            dari,
            ke,
            aksi: "cabut_peran",
            pelaku: pelaku.id,
            alasan: Some(alasan),
            nilai: json!({
                "pengguna_id": p.pengguna_id,
                "peran": p.peran.sebagai_str(),
                "prodi_id": p.prodi_id,
                "fakultas": p.fakultas,
            }),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

struct Catatan<'a> {
    id: Uuid,
    dari: &'a str,
    ke: &'a str,
    aksi: &'a str,
    pelaku: Uuid,
    alasan: Option<&'a str>,
    nilai: serde_json::Value,
}

async fn catat(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    c: Catatan<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('peran_pengguna', $1, $2, $3, $4, $5, 'biro_it', $6)",
        c.id,
        c.dari,
        c.ke,
        c.aksi,
        c.pelaku,
        c.alasan
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: c.aksi,
            entitas: "peran_pengguna",
            entitas_id: Some(c.id),
            peran: Some(Peran::BiroIt),
            nilai_lama: None,
            nilai_baru: Some(c.nilai),
            alasan: c.alasan,
        },
    )
    .await
}
