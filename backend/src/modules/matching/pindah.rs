//! Pindah tempat magang (fungsi domain, TANPA endpoint HTTP). Pindah tempat tidak punya jalur khusus: hanya
//! penanggung jawab kasus yang menutup penempatan lama, lalu berkas kembali ke Matching dan menempuh lagi
//! shortlist, penetapan, dan LA. Modul Kasus (Prompt 13) memanggil fungsi ini SETELAH memastikan pelaku adalah
//! penanggung jawab kasus itu; di sini hanya peran menurut jenis kasus yang diperiksa (lihat `Pemicu::Kasus`).
//! Endpoint publik sengaja tidak ada: tanpa kasus, siapa pun yang berperan akan bisa memindahkan mahasiswa
//! "atas nama" pihak lain.

use sqlx::{types::Uuid, PgConnection, PgPool};

use crate::{
    auth::{Pengguna, Peran},
    error::GalatApi,
    konteks::KonteksPermintaan,
    modules::mitra::transisi::{self, cari, Perpindahan, KANDIDAT, LA, LOWONGAN, PENEMPATAN},
    workflow::{self, aksi::Aksi, Pemicu},
};

#[derive(Debug)]
pub struct HasilPindah {
    pub penempatan_id: Uuid,
    pub lowongan_id: Uuid,
    /// Lowongan yang tadinya Penuh kembali Dipublikasikan karena slotnya terlepas.
    pub lowongan_dibuka_kembali: bool,
    /// Selalu `matching` bila berhasil.
    pub status_berkas: String,
}

/// Pemilik aksi menurut jenis kasus; sama dengan baris `pindah_tempat` di `transisi_berkas`.
fn peran_kasus(kondisi: &str) -> Option<Peran> {
    match kondisi {
        "kasus_akademik" => Some(Peran::Kaprodi),
        "kasus_nonakademik" => Some(Peran::BiroKemahasiswaan),
        "kasus_mitra" => Some(Peran::BiroKerjaSama),
        _ => None,
    }
}

/// Menutup penempatan aktif sebuah berkas dan mengembalikan berkas ke Matching, dalam satu transaksi: penempatan
/// `ditutup` (dengan alasan), LA berlaku diarsipkan, kandidat yang diterima dibatalkan, slot lowongan dilepas
/// (Penuh kembali Dipublikasikan bila kuota tersisa dan PKS mitra masih berlaku), lalu aksi `pindah_tempat` lewat
/// mesin status. Galat apa pun membatalkan semuanya.
pub async fn pindah_tempat(
    db: &PgPool,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    kondisi: &str,
    berkas_id: Uuid,
    alasan: &str,
) -> Result<HasilPindah, GalatApi> {
    let mut tx = db.begin().await?;
    let hasil = pindah_tempat_dalam(&mut tx, konteks, pengguna, kondisi, berkas_id, alasan).await?;
    tx.commit().await?;
    Ok(hasil)
}

/// Isi `pindah_tempat` di dalam transaksi milik pemanggil (modul Kasus menutup kasusnya di transaksi yang sama).
/// Pemanggil yang melakukan commit; galat apa pun harus membatalkan transaksinya.
pub async fn pindah_tempat_dalam(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    pengguna: &Pengguna,
    kondisi: &str,
    berkas_id: Uuid,
    alasan: &str,
) -> Result<HasilPindah, GalatApi> {
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Alasan pindah tempat wajib diisi. Tulis alasan singkat agar mahasiswa dan Biro Immersion tahu mengapa penempatan ditutup.".into(),
        ));
    }
    let peran = peran_kasus(kondisi);

    // Mesin status lebih dulu: status, peran, dan alasan diperiksa di sana (404, 409, 403, 422) sebelum data
    // modul ini disentuh. Berkas terkunci sejak langkah ini sampai commit.
    workflow::jalankan_aksi_dalam(
        &mut *tx,
        konteks,
        Pemicu::Kasus { pengguna, kondisi },
        berkas_id,
        Aksi::PindahTempat,
        Some(alasan),
    )
    .await?;

    let penempatan = sqlx::query!(
        "SELECT id, lowongan_id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif' FOR UPDATE",
        berkas_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::UrutanTidakSah(
            "Berkas ini tidak memiliki penempatan aktif yang dapat ditutup. Muat ulang berkasnya.".into(),
        )
    })?;

    let t = cari(PENEMPATAN, "aktif", "tutup").ok_or(GalatApi::Internal)?;
    sqlx::query!(
        "UPDATE penempatan SET status = 'ditutup', ditutup_pada = now(), alasan_tutup = $2 WHERE id = $1",
        penempatan.id,
        alasan
    )
    .execute(&mut *tx)
    .await?;
    transisi::catat(
        &mut *tx,
        konteks,
        Perpindahan {
            entitas: "penempatan",
            id: penempatan.id,
            dari: "aktif",
            ke: t.ke,
            aksi: t.aksi,
            pelaku_id: Some(pengguna.id),
            peran,
            alasan: Some(alasan),
        },
    )
    .await?;

    // LA yang berlaku milik penempatan lama tidak lagi berlaku.
    let la_lama = sqlx::query_scalar!(
        "UPDATE learning_agreement SET status = 'diarsipkan' WHERE penempatan_id = $1 AND status = 'berlaku' RETURNING id",
        penempatan.id
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in la_lama {
        let a = cari(LA, "berlaku", "arsipkan").ok_or(GalatApi::Internal)?;
        transisi::catat(
            &mut *tx,
            konteks,
            Perpindahan {
                entitas: "learning_agreement",
                id,
                dari: "berlaku",
                ke: a.ke,
                aksi: a.aksi,
                pelaku_id: None,
                peran: None,
                alasan: Some("Penempatan ditutup (pindah tempat)."),
            },
        )
        .await?;
    }

    // Kandidat yang diterima dibatalkan agar berkas bisa diterima di tempat lain.
    let diterima = sqlx::query_scalar!(
        "SELECT id FROM kandidat WHERE berkas_id = $1 AND status = 'diterima' FOR UPDATE",
        berkas_id
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in diterima {
        let k = cari(KANDIDAT, "diterima", "batalkan").ok_or(GalatApi::Internal)?;
        sqlx::query!(
            "UPDATE kandidat SET status = $2::text::status_kandidat, alasan = $3 WHERE id = $1",
            id,
            k.ke,
            alasan
        )
        .execute(&mut *tx)
        .await?;
        transisi::catat(
            &mut *tx,
            konteks,
            Perpindahan {
                entitas: "kandidat",
                id,
                dari: "diterima",
                ke: k.ke,
                aksi: k.aksi,
                pelaku_id: Some(pengguna.id),
                peran,
                alasan: Some(alasan),
            },
        )
        .await?;
    }

    // Slot lowongan terlepas: Penuh kembali Dipublikasikan bila kuota tersisa dan PKS mitra masih berlaku.
    let lowongan = sqlx::query!(
        r#"SELECT mitra_id, judul, kuota, status::text AS "status!" FROM lowongan WHERE id = $1 FOR UPDATE"#,
        penempatan.lowongan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let mut dibuka = false;
    if lowongan.status == "penuh" {
        let terisi = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM penempatan WHERE lowongan_id = $1 AND status = 'aktif'"#,
            penempatan.lowongan_id
        )
        .fetch_one(&mut *tx)
        .await?;
        let pks_berlaku = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM pks WHERE mitra_id = $1 AND status = 'berlaku'
                     AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN tanggal_mulai AND tanggal_berakhir
               ) AS "ada!""#,
            lowongan.mitra_id
        )
        .fetch_one(&mut *tx)
        .await?;
        if terisi < i64::from(lowongan.kuota) && pks_berlaku {
            let b = cari(LOWONGAN, "penuh", "buka_kembali").ok_or(GalatApi::Internal)?;
            sqlx::query!(
                "UPDATE lowongan SET status = $2::text::status_lowongan WHERE id = $1 AND status = 'penuh'",
                penempatan.lowongan_id,
                b.ke
            )
            .execute(&mut *tx)
            .await?;
            transisi::catat(
                &mut *tx,
                konteks,
                Perpindahan {
                    entitas: "lowongan",
                    id: penempatan.lowongan_id,
                    dari: "penuh",
                    ke: b.ke,
                    aksi: b.aksi,
                    pelaku_id: None,
                    peran: None,
                    alasan: Some("Slot terlepas karena penempatan ditutup."),
                },
            )
            .await?;
            dibuka = true;
        }
    }

    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan)
         SELECT 'penempatan_ditutup', $1, pp.pengguna_id,
                'Penempatan seorang mahasiswa pada lowongan \"' || $2::text || '\" ditutup. Slot lowongan dilepas.'
         FROM peran_pengguna pp
         WHERE pp.peran = 'pic_mitra' AND pp.mitra_id = $3
           AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())",
        berkas_id,
        lowongan.judul,
        lowongan.mitra_id
    )
    .execute(&mut *tx)
    .await?;

    Ok(HasilPindah {
        penempatan_id: penempatan.id,
        lowongan_id: penempatan.lowongan_id,
        lowongan_dibuka_kembali: dibuka,
        status_berkas: "matching".into(),
    })
}
