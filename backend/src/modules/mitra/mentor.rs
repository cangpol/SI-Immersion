//! Tim Mentor (PIC Mitra): daftar, undangan, dan endpoint aksinya. Aturan aksi ada di `workflow::mentor`; di sini
//! hanya HTTP, kueri baca, dan pembuatan akun undangan (alur yang sama dengan undangan PIC: kata sandi sementara tampil
//! sekali, Argon2id, lalu masuk dengan OTP email). PIC tidak melihat NIM atau data akademik mahasiswa.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{types::Uuid, PgPool};
use utoipa::ToSchema;

use super::{email_sah, kata_sandi_acak};
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{mitra::hash_kata_sandi, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    workflow::{
        mentor::{
            self, mitra_pic, status_bermentor_teks, wajib_pic_mitra, AksiMentorPenempatan, Perintah,
        },
        StatusBerkas,
    },
};

#[derive(Serialize, ToSchema)]
pub struct AnggotaMentor {
    pub id: Uuid,
    pub nama: String,
    pub email: String,
    pub jabatan: Option<String>,
    /// Boleh dipilih dan sedang berwenang.
    pub aktif: bool,
    /// Akun Anda sendiri (PIC yang merangkap Mentor).
    pub akun_sendiri: bool,
    /// Mahasiswa dengan penempatan berjalan yang dipegangnya.
    pub jumlah_mahasiswa: i64,
    pub jumlah_lowongan: i64,
    /// Logbook, laporan, absen di luar titik, dan izin yang menunggu tindakannya.
    pub tugas_menunggu: i64,
}

#[derive(Serialize, ToSchema)]
pub struct PenempatanMentor {
    pub id: Uuid,
    pub mahasiswa: String,
    pub lowongan: String,
    pub status: StatusBerkas,
    pub status_label: &'static str,
    pub mentor_id: Option<Uuid>,
    pub mentor: Option<String>,
    /// Belum punya Mentor, atau Mentornya sudah nonaktif.
    pub perlu_mentor: bool,
}

#[derive(Serialize, ToSchema)]
pub struct TimMentor {
    /// Aktif lebih dulu.
    pub mentor: Vec<AnggotaMentor>,
    /// Penempatan yang masih memerlukan Mentor; yang perlu Mentor baru lebih dulu.
    pub penempatan: Vec<PenempatanMentor>,
}

/// Tim Mentor organisasi Anda beserta penempatan yang berjalan.
#[utoipa::path(get, path = "/api/mitra/{id}/mentor", operation_id = "tim_mentor", params(("id" = Uuid, Path, description = "ID mitra")), responses(
    (status = 200, body = TimMentor),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra ini"),
))]
pub async fn tim(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(mitra_id): Path<Uuid>,
) -> Result<Json<TimMentor>, GalatApi> {
    wajib_pic_mitra(&pengguna, mitra_id)?;
    let statuses = status_bermentor_teks();

    let anggota = sqlx::query!(
        r#"SELECT p.id, p.nama, p.email, p.jabatan, mentor_aktif(p.id, $1) AS "aktif!",
                  (SELECT count(*) FROM penempatan pe
                     JOIN lowongan l ON l.id = pe.lowongan_id
                     JOIN berkas_immersion b ON b.id = pe.berkas_id
                    WHERE pe.mentor_id = p.id AND l.mitra_id = $1 AND pe.status = 'aktif'
                      AND b.status::text = ANY($2)) AS "mahasiswa!",
                  (SELECT count(*) FROM lowongan l WHERE l.mentor_id = p.id AND l.mitra_id = $1) AS "lowongan!",
                  (SELECT COALESCE(sum(
                            (SELECT count(*) FROM logbook x WHERE x.berkas_id = pe.berkas_id AND x.status = 'diajukan')
                          + (SELECT count(*) FROM laporan x WHERE x.berkas_id = pe.berkas_id AND x.status = 'diunggah')
                          + (SELECT count(*) FROM presensi x WHERE x.berkas_id = pe.berkas_id AND x.konfirmasi = 'menunggu')
                          + (SELECT count(*) FROM izin_presensi x WHERE x.berkas_id = pe.berkas_id AND x.status = 'diajukan')
                          ), 0)::bigint
                     FROM penempatan pe JOIN lowongan l ON l.id = pe.lowongan_id
                    WHERE pe.mentor_id = p.id AND l.mitra_id = $1 AND pe.status = 'aktif') AS "menunggu!"
           FROM peran_pengguna pp
           JOIN pengguna p ON p.id = pp.pengguna_id
           WHERE pp.peran = 'mentor_mitra' AND pp.mitra_id = $1
           ORDER BY mentor_aktif(p.id, $1) DESC, p.nama, p.id"#,
        mitra_id,
        &statuses
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| AnggotaMentor {
        akun_sendiri: r.id == pengguna.id,
        id: r.id,
        nama: r.nama,
        email: r.email,
        jabatan: r.jabatan,
        aktif: r.aktif,
        jumlah_mahasiswa: r.mahasiswa,
        jumlah_lowongan: r.lowongan,
        tugas_menunggu: r.menunggu,
    })
    .collect();

    let penempatan = sqlx::query!(
        r#"SELECT pe.id, m.nama AS mahasiswa, l.judul AS lowongan, b.status AS "status: StatusBerkas",
                  pe.mentor_id, men.nama AS "mentor?",
                  NOT mentor_aktif(pe.mentor_id, l.mitra_id) AS "perlu!"
           FROM penempatan pe
           JOIN lowongan l ON l.id = pe.lowongan_id
           JOIN berkas_immersion b ON b.id = pe.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           LEFT JOIN pengguna men ON men.id = pe.mentor_id
           WHERE l.mitra_id = $1 AND pe.status = 'aktif' AND b.status::text = ANY($2)
           ORDER BY NOT mentor_aktif(pe.mentor_id, l.mitra_id) DESC, m.nama, pe.id"#,
        mitra_id,
        &statuses
    )
    .fetch_all(&status.db)
    .await?
    .into_iter()
    .map(|r| PenempatanMentor {
        id: r.id,
        mahasiswa: r.mahasiswa,
        lowongan: r.lowongan,
        status: r.status,
        status_label: r.status.label(),
        mentor_id: r.mentor_id,
        mentor: r.mentor,
        perlu_mentor: r.perlu,
    })
    .collect();

    Ok(Json(TimMentor {
        mentor: anggota,
        penempatan,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyUndangMentor {
    /// Diabaikan bila emailnya akun Anda sendiri.
    pub nama: String,
    pub email: String,
    pub jabatan: String,
}

#[derive(Serialize, ToSchema)]
pub struct HasilUndangMentor {
    pub mentor_id: Uuid,
    /// Hanya tampil SEKALI. Kosong bila Anda menambahkan peran Mentor ke akun Anda sendiri.
    pub kata_sandi_sementara: Option<String>,
}

async fn hash_sandi(kata_sandi: &str) -> Result<String, GalatApi> {
    // Argon2 sengaja berat: jangan menahan runtime async.
    let k = kata_sandi.to_string();
    tokio::task::spawn_blocking(move || hash_kata_sandi(&k))
        .await
        .map_err(|_| GalatApi::Internal)?
        .map_err(|_| GalatApi::Internal)
}

struct PemilikEmail {
    id: Uuid,
    sudah_mentor: bool,
}

async fn pemilik_email(
    db: &PgPool,
    email: &str,
    mitra_id: Uuid,
) -> Result<Option<PemilikEmail>, sqlx::Error> {
    sqlx::query_as!(
        PemilikEmail,
        r#"SELECT p.id, EXISTS (SELECT 1 FROM peran_pengguna pp
             WHERE pp.pengguna_id = p.id AND pp.peran = 'mentor_mitra' AND pp.mitra_id = $2) AS "sudah_mentor!"
           FROM pengguna p WHERE lower(p.email) = lower($1)"#,
        email,
        mitra_id
    )
    .fetch_optional(db)
    .await
}

/// PIC mengundang Mentor. Memakai email akun sendiri berarti PIC merangkap Mentor (tanpa kata sandi baru).
#[utoipa::path(post, path = "/api/mitra/{id}/mentor", operation_id = "undang_mentor", params(("id" = Uuid, Path, description = "ID mitra")),
    request_body = BodyUndangMentor, responses(
    (status = 201, body = HasilUndangMentor),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra ini"),
    (status = 409, body = crate::error::BodyGalat, description = "Email sudah dipakai, atau sudah ada di Tim Mentor"),
    (status = 422, body = crate::error::BodyGalat),
))]
pub async fn undang(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(mitra_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyUndangMentor>,
) -> Result<(StatusCode, Json<HasilUndangMentor>), GalatApi> {
    wajib_pic_mitra(&pengguna, mitra_id)?;
    let (nama, email, jabatan) = (b.nama.trim(), b.email.trim(), b.jabatan.trim());
    if !email_sah(email) {
        return Err(GalatApi::DataTidakValid(
            "Email Mentor belum benar. Contoh: nama@perusahaan.co.id".into(),
        ));
    }
    if jabatan.is_empty() || jabatan.chars().count() > 100 {
        return Err(GalatApi::DataTidakValid(
            "Jabatan wajib diisi (maksimal 100 karakter).".into(),
        ));
    }
    let ada = pemilik_email(&status.db, email, mitra_id).await?;
    let sendiri = ada.as_ref().is_some_and(|a| a.id == pengguna.id);
    if let Some(a) = &ada {
        if a.sudah_mentor {
            return Err(GalatApi::Konflik(
                "Orang ini sudah ada di Tim Mentor Anda. Bila statusnya nonaktif, pakai Aktifkan kembali.".into(),
            ));
        }
        if !sendiri {
            return Err(GalatApi::Konflik(
                "Email ini sudah dipakai akun lain. Gunakan email Mentor yang berbeda, atau hubungi Biro IT.".into(),
            ));
        }
    }
    if !sendiri && (nama.is_empty() || nama.chars().count() > 150) {
        return Err(GalatApi::DataTidakValid(
            "Nama Mentor wajib diisi (maksimal 150 karakter).".into(),
        ));
    }
    let sandi = (!sendiri).then(kata_sandi_acak);
    let hash = match &sandi {
        Some(s) => Some(hash_sandi(s).await?),
        None => None,
    };

    let mut tx = status.db.begin().await?;
    let mentor_id = match &hash {
        // Indeks unik pada lower(email) menjaga dua undangan bersamaan: yang kedua mendapat 409.
        Some(hash) => {
            sqlx::query_scalar!(
            "INSERT INTO pengguna (tipe, nama, email, kata_sandi_hash, jabatan, wajib_ganti_sandi)
                 VALUES ('mitra', $1, $2, $3, $4, true) RETURNING id",
            nama,
            email,
            hash,
            jabatan
        )
            .fetch_one(&mut *tx)
            .await?
        }
        None => {
            sqlx::query!(
                "UPDATE pengguna SET jabatan = $2 WHERE id = $1",
                pengguna.id,
                jabatan
            )
            .execute(&mut *tx)
            .await?;
            pengguna.id
        }
    };
    sqlx::query!(
        "INSERT INTO peran_pengguna (pengguna_id, peran, mitra_id) VALUES ($1, 'mentor_mitra', $2)",
        mentor_id,
        mitra_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran)
         VALUES ('mentor_mitra', $1, NULL, 'aktif', 'undang_mentor', $2, 'pic_mitra')",
        mentor_id,
        pengguna.id
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "undang_mentor",
            entitas: "mentor_mitra",
            entitas_id: Some(mentor_id),
            peran: Some(Peran::PicMitra),
            nilai_lama: None,
            // Kata sandi sementara TIDAK dicatat di mana pun.
            nilai_baru: Some(
                json!({ "mitra_id": mitra_id, "email": email, "jabatan": jabatan, "akun_sendiri": sendiri }),
            ),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(HasilUndangMentor {
            mentor_id,
            kata_sandi_sementara: sandi,
        }),
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AksiAkunMentor {
    NonaktifkanMentor,
    AktifkanMentor,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAksiAkunMentor {
    pub aksi: AksiAkunMentor,
    /// Wajib untuk `nonaktifkan_mentor`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilAksiAkunMentor {
    /// Hanya terisi bila `aktifkan_mentor` menghidupkan akun yang dimatikan; tampil SEKALI.
    pub kata_sandi_sementara: Option<String>,
}

/// Menonaktifkan atau mengaktifkan kembali seorang Mentor.
#[utoipa::path(post, path = "/api/mitra/{id}/mentor/{mentor_id}/aksi", operation_id = "aksi_akun_mentor",
    params(("id" = Uuid, Path, description = "ID mitra"), ("mentor_id" = Uuid, Path, description = "ID akun Mentor")),
    request_body = BodyAksiAkunMentor, responses(
    (status = 200, body = HasilAksiAkunMentor),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra ini"),
    (status = 404, body = crate::error::BodyGalat, description = "Bukan anggota Tim Mentor"),
    (status = 409, body = crate::error::BodyGalat, description = "Status Mentor tidak sesuai aksi"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong"),
))]
pub async fn aksi_akun(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path((mitra_id, mentor_id)): Path<(Uuid, Uuid)>,
    JsonAman(b): JsonAman<BodyAksiAkunMentor>,
) -> Result<Json<HasilAksiAkunMentor>, GalatApi> {
    wajib_pic_mitra(&pengguna, mitra_id)?;
    let sandi = match b.aksi {
        AksiAkunMentor::NonaktifkanMentor => {
            mentor::nonaktifkan(
                &status.db,
                &konteks,
                &pengguna,
                mitra_id,
                mentor_id,
                b.alasan.as_deref(),
            )
            .await?;
            None
        }
        AksiAkunMentor::AktifkanMentor => {
            let baru = kata_sandi_acak();
            let hash = hash_sandi(&baru).await?;
            let dipakai = mentor::aktifkan(
                &status.db,
                &konteks,
                &pengguna,
                mitra_id,
                mentor_id,
                b.alasan.as_deref(),
                &hash,
            )
            .await?;
            dipakai.then_some(baru)
        }
    };
    Ok(Json(HasilAksiAkunMentor {
        kata_sandi_sementara: sandi,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyTautkanMentor {
    pub mentor_id: Uuid,
    /// Wajib bila lowongan sudah punya Mentor.
    pub alasan: Option<String>,
}

/// `tautkan_mentor`: menetapkan Mentor sebuah lowongan.
#[utoipa::path(post, path = "/api/lowongan/{id}/mentor", operation_id = "tautkan_mentor", params(("id" = Uuid, Path, description = "ID lowongan")),
    request_body = BodyTautkanMentor, responses(
    (status = 204, description = "Mentor ditautkan"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra lowongan ini"),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Mentor yang sama"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong saat mengganti, atau Mentor tidak aktif"),
))]
pub async fn tautkan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(lowongan_id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyTautkanMentor>,
) -> Result<StatusCode, GalatApi> {
    mentor::tautkan_lowongan(
        &status.db,
        &konteks,
        &pengguna,
        lowongan_id,
        b.mentor_id,
        b.alasan.as_deref(),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyMentorPenempatan {
    pub aksi: AksiMentorPenempatan,
    /// 1 sampai 50 penempatan.
    pub penempatan_ids: Vec<Uuid>,
    pub mentor_id: Uuid,
    /// Wajib untuk `ganti_mentor`.
    pub alasan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilMentorPenempatan {
    pub jumlah: usize,
    pub mentor: String,
}

/// `tunjuk_mentor` atau `ganti_mentor` pada penempatan aktif. Semua berhasil, atau tidak ada yang berubah.
#[utoipa::path(post, path = "/api/penempatan/mentor", operation_id = "aksi_mentor_penempatan", request_body = BodyMentorPenempatan, responses(
    (status = 200, body = HasilMentorPenempatan),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan PIC mitra penempatan itu"),
    (status = 404, body = crate::error::BodyGalat),
    (status = 409, body = crate::error::BodyGalat, description = "Penempatan tidak berjalan, atau aksi tidak sesuai"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong, pilihan tidak sah, atau Mentor tidak aktif"),
))]
pub async fn penempatan(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    JsonAman(b): JsonAman<BodyMentorPenempatan>,
) -> Result<Json<HasilMentorPenempatan>, GalatApi> {
    let hasil = mentor::jalankan_penempatan(
        &status.db,
        &konteks,
        &pengguna,
        Perintah {
            aksi: b.aksi,
            penempatan_ids: &b.penempatan_ids,
            mentor_id: b.mentor_id,
            alasan: b.alasan.as_deref(),
        },
    )
    .await?;
    Ok(Json(HasilMentorPenempatan {
        jumlah: hasil.jumlah,
        mentor: hasil.mentor,
    }))
}

/// Penempatan berjalan di mitra yang dikelola pengguna yang belum punya Mentor aktif; 0 bagi selain PIC Mitra. Dipakai
/// peringatan di Inbox.
pub(crate) async fn jumlah_penempatan_tanpa_mentor(
    db: &PgPool,
    pengguna: &Pengguna,
) -> Result<i64, sqlx::Error> {
    let mitra = mitra_pic(pengguna);
    if mitra.is_empty() {
        return Ok(0);
    }
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!"
           FROM penempatan pe
           JOIN lowongan l ON l.id = pe.lowongan_id
           JOIN berkas_immersion b ON b.id = pe.berkas_id
           WHERE l.mitra_id = ANY($1) AND pe.status = 'aktif' AND b.status::text = ANY($2)
             AND NOT mentor_aktif(pe.mentor_id, l.mitra_id)"#,
        &mitra,
        &status_bermentor_teks()
    )
    .fetch_one(db)
    .await
}
