use axum::{extract::State, response::Response, Json};
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;

use super::{
    login::respons_login_kosong,
    pengguna::{Pengguna, TipeAkun},
    peran::{Peran, PeranBerlaku},
};
use crate::{
    app::Status,
    audit::{self, Entri},
    error::GalatApi,
    konteks::KonteksPermintaan,
};

#[derive(Serialize, ToSchema)]
pub struct Saya {
    pub id: sqlx::types::Uuid,
    pub nama: String,
    pub email: String,
    pub tipe: &'static str,
    pub peran: Vec<PeranBerlaku>,
    /// Modul yang menunya ditampilkan. Hanya petunjuk tampilan: server tetap memeriksa peran dan cakupan di setiap request.
    pub menu: Vec<&'static str>,
}

/// Modul yang relevan bagi tiap peran (berdasarkan "Peta modul per tahap" di spesifikasi).
fn menu_peran(peran: Peran) -> &'static [&'static str] {
    use Peran::*;
    match peran {
        Mahasiswa => &[
            "asesmen",
            "berkas",
            "lowongan",
            "pelaksanaan",
            "presensi",
            "monitoring",
            "outcome",
        ],
        DosenPembimbing => &["berkas", "pelaksanaan", "monitoring", "asesmen"],
        Kaprodi => &[
            "berkas",
            "program",
            "matching",
            "pelaksanaan",
            "monitoring",
            "asesmen",
            "outcome",
            "laporan",
        ],
        Dekan => &["gate", "outcome", "laporan"],
        PicMitra => &["mitra", "matching", "pelaksanaan", "outcome"],
        MentorMitra => &["pelaksanaan", "presensi", "monitoring", "asesmen"],
        StafBiroImmersion => &[
            "asesmen",
            "berkas",
            "keuangan",
            "mitra",
            "program",
            "matching",
            "pelaksanaan",
            "presensi",
            "monitoring",
            "outcome",
            "gate",
            "laporan",
        ],
        KepalaBiroImmersion => &[
            "asesmen",
            "berkas",
            "keuangan",
            "mitra",
            "program",
            "matching",
            "pelaksanaan",
            "presensi",
            "monitoring",
            "outcome",
            "gate",
            "laporan",
        ],
        BiroKerjaSama => &["mitra"],
        WrAkademik => &["program", "gate", "outcome", "laporan"],
        Rektor => &["gate", "outcome", "laporan"],
        Baa => &["berkas", "asesmen", "keuangan", "siakad"],
        BiroKeuangan => &["keuangan"],
        BiroKemahasiswaan => &["berkas", "monitoring"],
        Lpm => &["outcome", "laporan"],
        BiroIt => &["pengguna", "siakad"],
    }
}

pub fn menu_untuk(peran: &[PeranBerlaku]) -> Vec<&'static str> {
    let mut menu: Vec<&'static str> = peran
        .iter()
        .flat_map(|p| menu_peran(p.peran).iter().copied())
        .collect();
    menu.sort_unstable();
    menu.dedup();
    menu
}

/// Profil pengguna yang sedang masuk, peran dan cakupannya, serta menu yang boleh dilihat.
#[utoipa::path(get, path = "/api/saya", responses(
    (status = 200, body = Saya),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
))]
pub async fn saya(pengguna: Pengguna) -> Json<Saya> {
    Json(Saya {
        id: pengguna.id,
        tipe: match pengguna.tipe {
            TipeAkun::Kampus => "kampus",
            TipeAkun::Mitra => "mitra",
        },
        menu: menu_untuk(&pengguna.peran),
        nama: pengguna.nama,
        email: pengguna.email,
        peran: pengguna.peran,
    })
}

/// Keluar: sesi dihapus dari database dan cookie dibersihkan.
#[utoipa::path(post, path = "/api/auth/keluar", responses(
    (status = 200, description = "Sesi dihapus"),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
))]
pub async fn keluar(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
) -> Result<Response, GalatApi> {
    let mut tx = status.db.begin().await?;
    sqlx::query!("DELETE FROM sesi WHERE id = $1", pengguna.sesi_id)
        .execute(&mut *tx)
        .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: "keluar",
            entitas: "sesi",
            entitas_id: Some(pengguna.sesi_id),
            peran: None,
            nilai_lama: None,
            nilai_baru: None,
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(respons_login_kosong(
        status.konfig.cookie_secure,
        json!({ "ok": true }),
    ))
}

#[derive(Serialize, ToSchema)]
pub struct StatusWhatsapp {
    /// Nomor yang tersimpan, disamarkan (mis. `+62*******7890`); kosong bila belum diisi.
    pub nomor_tersamar: Option<String>,
}

#[derive(serde::Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyWhatsapp {
    /// Nomor format internasional, mis. `+6281234567890`. Kosong (null) menghapus nomor dan persetujuannya.
    pub nomor: Option<String>,
    /// Wajib `true` bila nomor diisi: persetujuan menerima pesan WhatsApp dari portal.
    #[serde(default)]
    pub setuju: bool,
}

async fn status_whatsapp(
    db: &sqlx::PgPool,
    pengguna_id: sqlx::types::Uuid,
) -> Result<StatusWhatsapp, GalatApi> {
    let nomor = sqlx::query_scalar!(
        "SELECT nomor_whatsapp FROM pengguna WHERE id = $1",
        pengguna_id
    )
    .fetch_one(db)
    .await?;
    Ok(StatusWhatsapp {
        nomor_tersamar: nomor
            .as_deref()
            .map(crate::integrations::whatsapp::samarkan),
    })
}

/// Status nomor WhatsApp milik Anda sendiri (disamarkan).
#[utoipa::path(get, path = "/api/saya/whatsapp", operation_id = "saya_whatsapp", responses(
    (status = 200, body = StatusWhatsapp),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
))]
pub async fn lihat_whatsapp(
    State(status): State<Status>,
    pengguna: Pengguna,
) -> Result<Json<StatusWhatsapp>, GalatApi> {
    Ok(Json(status_whatsapp(&status.db, pengguna.id).await?))
}

/// Mengisi atau menghapus nomor WhatsApp milik Anda sendiri. Nomor hanya dipakai untuk pemberitahuan (tidak pernah untuk
/// tindakan) dan hanya bila Anda menyetujuinya. Tidak ada jalur untuk mengisi nomor orang lain.
#[utoipa::path(put, path = "/api/saya/whatsapp", operation_id = "saya_atur_whatsapp",
    request_body = BodyWhatsapp, responses(
    (status = 200, body = StatusWhatsapp),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 422, body = crate::error::BodyGalat, description = "Nomor tidak sah atau persetujuan belum diberikan"),
))]
pub async fn atur_whatsapp(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    crate::error::JsonAman(b): crate::error::JsonAman<BodyWhatsapp>,
) -> Result<Json<StatusWhatsapp>, GalatApi> {
    let nomor = b.nomor.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if let Some(n) = nomor {
        if !crate::integrations::whatsapp::nomor_sah(n) {
            return Err(GalatApi::DataTidakValid(
                "Nomor WhatsApp harus berformat internasional tanpa spasi, misalnya +6281234567890.".into(),
            ));
        }
        if !b.setuju {
            return Err(GalatApi::DataTidakValid(
                "Centang persetujuan menerima pesan WhatsApp dari portal agar nomor dapat disimpan. Nomor hanya dipakai untuk pemberitahuan.".into(),
            ));
        }
    }
    let mut tx = status.db.begin().await?;
    sqlx::query!(
        "UPDATE pengguna SET nomor_whatsapp = $2,
                persetujuan_whatsapp_pada = CASE WHEN $2::text IS NULL THEN NULL ELSE now() END
         WHERE id = $1",
        pengguna.id,
        nomor
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        &mut tx,
        &konteks,
        Entri {
            aksi: if nomor.is_some() {
                "isi_whatsapp"
            } else {
                "hapus_whatsapp"
            },
            entitas: "pengguna",
            entitas_id: Some(pengguna.id),
            peran: None,
            nilai_lama: None,
            // Nomor tidak ditulis ke audit; cukup tercatat bahwa persetujuan diberikan atau dicabut.
            nilai_baru: Some(json!({ "ada_nomor": nomor.is_some(), "setuju": nomor.is_some() })),
            alasan: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(status_whatsapp(&status.db, pengguna.id).await?))
}
