//! Aturan cakupan: siapa boleh melihat Berkas Immersion mana.
//! Satu-satunya tempat aturan ini ditulis; modul lain memanggil `wajib_dalam_cakupan`.

use sqlx::types::Uuid;

use super::{
    pengguna::Pengguna,
    peran::{Cakupan, Peran, PeranBerlaku},
};
use crate::error::GalatApi;

/// Fakta tentang sebuah berkas yang dibutuhkan untuk memutuskan akses. Dimuat dari database,
/// tidak pernah dari masukan klien.
#[derive(Debug, Clone)]
pub struct ObjekBerkas {
    pub berkas_id: Uuid,
    pub mahasiswa_pengguna_id: Option<Uuid>,
    pub prodi_id: Uuid,
    pub fakultas: String,
    pub dosen_pembimbing_pengguna_id: Option<Uuid>,
    /// Mitra tempat penempatan aktif berkas ini (bila ada).
    pub mitra_id: Option<Uuid>,
    /// Mentor pada penempatan aktif (bila ada).
    pub mentor_pengguna_id: Option<Uuid>,
}

pub async fn muat_objek_berkas<'e, E: sqlx::PgExecutor<'e>>(
    db: E,
    berkas_id: Uuid,
) -> Result<ObjekBerkas, GalatApi> {
    let baris = sqlx::query!(
        r#"SELECT b.id AS berkas_id,
                  m.pengguna_id AS mahasiswa_pengguna_id,
                  m.prodi_id,
                  p.fakultas,
                  d.pengguna_id AS "dosen_pengguna_id?",
                  l.mitra_id AS "mitra_id?",
                  pe.mentor_id AS "mentor_id?"
           FROM berkas_immersion b
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           JOIN prodi p ON p.id = m.prodi_id
           -- Pembimbing yang perannya tidak lagi berlaku di prodi mahasiswa ini tidak punya akses.
           LEFT JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
           LEFT JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
           LEFT JOIN lowongan l ON l.id = pe.lowongan_id
           WHERE b.id = $1"#,
        berkas_id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into())
    })?;

    Ok(ObjekBerkas {
        berkas_id: baris.berkas_id,
        mahasiswa_pengguna_id: baris.mahasiswa_pengguna_id,
        prodi_id: baris.prodi_id,
        fakultas: baris.fakultas,
        dosen_pembimbing_pengguna_id: baris.dosen_pengguna_id,
        mitra_id: baris.mitra_id,
        mentor_pengguna_id: baris.mentor_id,
    })
}

/// Apakah SATU peran (dengan cakupannya) boleh melihat berkas ini.
pub fn peran_boleh_lihat_berkas(pengguna_id: Uuid, p: &PeranBerlaku, o: &ObjekBerkas) -> bool {
    match p.peran {
        // Hanya berkas miliknya sendiri
        Peran::Mahasiswa => o.mahasiswa_pengguna_id == Some(pengguna_id),
        // Hanya mahasiswa yang ia bimbing
        Peran::DosenPembimbing => o.dosen_pembimbing_pengguna_id == Some(pengguna_id),
        Peran::Kaprodi => matches!(&p.cakupan, Cakupan::Prodi(id) if *id == o.prodi_id),
        Peran::Dekan => matches!(&p.cakupan, Cakupan::Fakultas(f) if *f == o.fakultas),
        Peran::PicMitra => {
            matches!((&p.cakupan, o.mitra_id), (Cakupan::Mitra(a), Some(b)) if *a == b)
        }
        // Hanya peserta bimbingannya, bukan seluruh peserta mitra
        Peran::MentorMitra => o.mentor_pengguna_id == Some(pengguna_id),
        // Peran tingkat universitas/biro yang mengelola atau meninjau seluruh periode
        Peran::StafBiroImmersion
        | Peran::KepalaBiroImmersion
        | Peran::WrAkademik
        | Peran::Rektor
        | Peran::Baa
        | Peran::Lpm
        | Peran::BiroKeuangan
        | Peran::BiroKemahasiswaan => true,
        // Tidak punya urusan dengan isi berkas mahasiswa
        Peran::BiroKerjaSama | Peran::BiroIt => false,
    }
}

/// Menolak (403) bila tidak ada satu pun peran pengguna yang mencakup berkas ini.
pub fn wajib_dalam_cakupan(pengguna: &Pengguna, objek: &ObjekBerkas) -> Result<(), GalatApi> {
    if pengguna
        .peran
        .iter()
        .any(|p| peran_boleh_lihat_berkas(pengguna.id, p, objek))
    {
        Ok(())
    } else {
        Err(GalatApi::Dilarang(
            "Berkas ini di luar cakupan akses Anda. Anda hanya dapat membuka berkas yang menjadi tanggung jawab peran Anda.".into(),
        ))
    }
}
