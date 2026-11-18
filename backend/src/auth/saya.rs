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
        Mahasiswa => &["berkas", "pelaksanaan", "presensi", "outcome"],
        DosenPembimbing => &["berkas", "pelaksanaan", "monitoring", "asesmen"],
        Kaprodi => &[
            "berkas",
            "program",
            "matching",
            "pelaksanaan",
            "monitoring",
            "asesmen",
            "laporan",
        ],
        Dekan => &["gate", "laporan"],
        PicMitra => &["mitra", "matching", "pelaksanaan"],
        MentorMitra => &["pelaksanaan", "presensi", "monitoring", "asesmen"],
        StafBiroImmersion => &[
            "berkas",
            "mitra",
            "program",
            "matching",
            "pelaksanaan",
            "presensi",
            "monitoring",
            "gate",
            "laporan",
        ],
        KepalaBiroImmersion => &[
            "berkas",
            "mitra",
            "program",
            "matching",
            "pelaksanaan",
            "monitoring",
            "gate",
            "laporan",
        ],
        BiroKerjaSama => &["mitra"],
        WrAkademik => &["program", "gate", "laporan"],
        Rektor => &["gate", "laporan"],
        Baa => &["berkas", "asesmen", "laporan"],
        BiroKeuangan => &["keuangan", "laporan"],
        BiroKemahasiswaan => &["berkas", "monitoring"],
        Lpm => &["outcome", "laporan"],
        BiroIt => &["laporan"],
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
