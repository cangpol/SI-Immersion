use axum::{
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::{types::Uuid, PgPool};

use super::{
    pengguna::{Pengguna, TipeAkun},
    peran::{Cakupan, Peran, PeranBerlaku},
    sesi::{baca_cookie, hash_token, sama_waktu_tetap, COOKIE_SESI},
};
use crate::{
    app::Status,
    error::GalatApi,
    konteks::{KonteksPermintaan, Pelaku},
};

pub const HEADER_CSRF: &str = "x-csrf-token";
pub const PATH_GANTI_SANDI: &str = "/api/auth/mitra/sandi";
pub const PATH_KELUAR: &str = "/api/auth/keluar";

struct SesiTerbaca {
    pengguna: Pengguna,
    csrf_hash: Vec<u8>,
    wajib_ganti_sandi: bool,
}

/// Memuat sesi dari cookie. Sesi tidak valid/kedaluwarsa diperlakukan sebagai tidak masuk (handler yang
/// memerlukan `Pengguna` lalu menjawab 401). Request yang mengubah data dengan sesi wajib membawa token CSRF.
///
/// Akun yang masih memakai kata sandi sementara hanya boleh mengganti kata sandi atau keluar. Diperiksa di sini, satu
/// tempat yang dilewati semua rute, sehingga rute baru ikut terkunci tanpa perlu diingat.
pub async fn autentikasi(State(status): State<Status>, mut req: Request, next: Next) -> Response {
    if let Some(token) = baca_cookie(req.headers(), COOKIE_SESI) {
        match muat_sesi(&status.db, &token).await {
            Ok(Some(SesiTerbaca {
                pengguna,
                csrf_hash,
                wajib_ganti_sandi,
            })) => {
                let aman = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
                if !aman {
                    let kirim = req
                        .headers()
                        .get(HEADER_CSRF)
                        .and_then(|v| v.to_str().ok())
                        .map(hash_token);
                    let cocok = kirim.is_some_and(|k| sama_waktu_tetap(&k, &csrf_hash));
                    if !cocok {
                        return GalatApi::CsrfTidakValid.into_response();
                    }
                }
                let diizinkan = req.method() == Method::POST
                    && matches!(req.uri().path(), PATH_GANTI_SANDI | PATH_KELUAR);
                if wajib_ganti_sandi && !diizinkan {
                    return GalatApi::WajibGantiSandi.into_response();
                }
                if let Some(k) = req.extensions_mut().get_mut::<KonteksPermintaan>() {
                    k.pelaku = Some(Pelaku {
                        pengguna_id: pengguna.id,
                    });
                }
                req.extensions_mut().insert(pengguna);
            }
            Ok(None) => {}
            Err(e) => return GalatApi::from(e).into_response(),
        }
    }
    next.run(req).await
}

async fn muat_sesi(db: &PgPool, token: &str) -> Result<Option<SesiTerbaca>, sqlx::Error> {
    let hash = hash_token(token);
    let Some(s) = sqlx::query!(
        r#"SELECT s.id AS sesi_id, s.csrf_hash,
                  p.id AS pengguna_id, p.nama, p.email, p.tipe AS "tipe: TipeAkun", p.wajib_ganti_sandi
           FROM sesi s
           JOIN pengguna p ON p.id = s.pengguna_id
           WHERE s.token_hash = $1
             AND s.dicabut_pada IS NULL
             AND s.kedaluwarsa_pada > now()
             AND p.aktif"#,
        &hash[..]
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(None);
    };

    let peran = muat_peran(db, s.pengguna_id).await?;
    Ok(Some(SesiTerbaca {
        pengguna: Pengguna {
            id: s.pengguna_id,
            nama: s.nama,
            email: s.email,
            tipe: s.tipe,
            sesi_id: s.sesi_id,
            peran,
        },
        csrf_hash: s.csrf_hash,
        wajib_ganti_sandi: s.wajib_ganti_sandi,
    }))
}

/// Hanya peran yang berlaku SEKARANG (waktu server): peran kedaluwarsa otomatis hilang tanpa menunggu job.
pub async fn muat_peran(db: &PgPool, pengguna_id: Uuid) -> Result<Vec<PeranBerlaku>, sqlx::Error> {
    let baris = sqlx::query!(
        r#"SELECT peran AS "peran: Peran", prodi_id, fakultas, mitra_id
           FROM peran_pengguna
           WHERE pengguna_id = $1
             AND berlaku_mulai <= now()
             AND (berlaku_sampai IS NULL OR berlaku_sampai > now())
           ORDER BY peran"#,
        pengguna_id
    )
    .fetch_all(db)
    .await?;

    Ok(baris
        .into_iter()
        .map(|b| PeranBerlaku {
            peran: b.peran,
            cakupan: match (b.prodi_id, b.fakultas, b.mitra_id) {
                (Some(p), _, _) => Cakupan::Prodi(p),
                (_, Some(f), _) => Cakupan::Fakultas(f),
                (_, _, Some(m)) => Cakupan::Mitra(m),
                _ => Cakupan::Global,
            },
        })
        .collect())
}
