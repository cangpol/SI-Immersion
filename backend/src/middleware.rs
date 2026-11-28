use std::{
    hash::Hash,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    num::NonZeroU32,
    sync::Arc,
    time::Duration,
};

use axum::{
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderName, HeaderValue},
    middleware::Next,
    response::{IntoResponse, Response},
};
use governor::{
    clock::{Clock, DefaultClock},
    DefaultKeyedRateLimiter, Quota, RateLimiter,
};
use tower_governor::{errors::GovernorError, key_extractor::KeyExtractor};
use uuid::Uuid;

use crate::{
    error::GalatApi,
    jaringan::{kelompok_ip, Cidr},
    konteks::KonteksPermintaan,
};

pub const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// IP klien. Header X-Forwarded-For hanya dipercaya bila `percaya_proxy` (backend di belakang Caddy);
/// entri TERAKHIR dipakai karena itulah yang ditulis proxy kita, entri sebelumnya bisa dipalsukan klien.
pub fn ip_klien<T>(req: &axum::http::Request<T>, percaya_proxy: bool) -> Option<IpAddr> {
    if percaya_proxy {
        let dari_header = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse::<IpAddr>().ok());
        if dari_header.is_some() {
            return dari_header;
        }
    }
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
}

/// Kunci pembatas laju: satu ember per IP klien.
#[derive(Clone)]
pub struct KunciIp {
    pub percaya_proxy: bool,
}

impl KeyExtractor for KunciIp {
    type Key = IpAddr;

    fn extract<T>(&self, req: &axum::http::Request<T>) -> Result<Self::Key, GovernorError> {
        // Tanpa info koneksi (hanya terjadi di tes, tanpa server sungguhan) semua permintaan berbagi satu ember.
        Ok(kelompok_ip(
            ip_klien(req, self.percaya_proxy).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        ))
    }
}

fn id_valid(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Request id: pakai X-Request-Id dari klien bila valid, kalau tidak buat UUID baru.
/// Id disimpan di `KonteksPermintaan` dan dikembalikan di header respons.
pub async fn konteks_permintaan(
    State(percaya_proxy): State<bool>,
    mut req: Request,
    next: Next,
) -> Response {
    let id = req
        .headers()
        .get(&X_REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .filter(|v| id_valid(v))
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let konteks = KonteksPermintaan {
        id_permintaan: id.clone(),
        ip: ip_klien(&req, percaya_proxy),
        pelaku: None,
    };
    req.extensions_mut().insert(konteks);

    let mut res = next.run(req).await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut().insert(X_REQUEST_ID, v);
    }
    res
}

/// Header keamanan untuk semua respons, termasuk galat. CSP di sini untuk respons JSON API;
/// CSP halaman SPA dipasang Caddy saat deploy.
pub async fn header_keamanan(State(hsts_aktif): State<bool>, req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    if hsts_aktif {
        h.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    res
}

/// Semua respons galat (4xx/5xx) wajib berformat `{kode, pesan}`. Komponen pihak ketiga (pembatas laju,
/// batas body, penangkap panic, penolakan ekstraktor, 405 bawaan) menjawab teks polos; di sini diganti
/// dengan format kita, header pentingnya (Retry-After, Allow) dipertahankan.
pub async fn normalisasi_galat(req: Request, next: Next) -> Response {
    let res = next.run(req).await;
    let status = res.status();
    if !(status.is_client_error() || status.is_server_error()) {
        return res;
    }
    let sudah_json = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    if sudah_json {
        return res;
    }

    let (asli, _) = res.into_parts();
    let mut baru = GalatApi::dari_status(asli.status).into_response();
    for (nama, nilai) in asli.headers.iter() {
        if nama != header::CONTENT_TYPE && nama != header::CONTENT_LENGTH {
            baru.headers_mut().append(nama.clone(), nilai.clone());
        }
    }
    baru
}

/// Dipakai `GovernorLayer::error_handler`.
pub fn galat_pembatas_laju(e: GovernorError) -> Response<Body> {
    match e {
        GovernorError::TooManyRequests { wait_time, headers } => {
            let mut res = GalatApi::TerlaluBanyakPermintaan.into_response();
            if let Some(h) = headers {
                res.headers_mut().extend(h);
            }
            if let Ok(v) = HeaderValue::from_str(&wait_time.max(1).to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, v);
            }
            res
        }
        GovernorError::UnableToExtractKey => {
            tracing::error!("pembatas laju tidak dapat menentukan IP klien");
            GalatApi::Internal.into_response()
        }
        GovernorError::Other { code, .. } => GalatApi::dari_status(code).into_response(),
    }
}

/// Pembatas laju berkunci: ember berisi `per_menit` permintaan, terisi ulang merata sepanjang satu menit.
pub struct Ember<K: Hash + Eq + Clone> {
    ember: DefaultKeyedRateLimiter<K>,
}

impl<K: Hash + Eq + Clone> Ember<K> {
    pub fn baru(per_menit: u32) -> Self {
        let per_menit = NonZeroU32::new(per_menit).expect("batas laju sudah divalidasi minimal 1");
        Self {
            ember: RateLimiter::keyed(Quota::per_minute(per_menit)),
        }
    }

    /// Galat = detik yang harus ditunggu.
    pub fn periksa(&self, kunci: &K) -> Result<(), u64> {
        // Ember yang sudah penuh kembali dibuang sambil lalu agar memori tidak tumbuh tanpa batas.
        if self.ember.len() > 10_000 {
            self.ember.retain_recent();
        }
        self.ember.check_key(kunci).map_err(|tolak| {
            tolak
                .wait_time_from(DefaultClock::default().now())
                .as_secs()
                .max(1)
        })
    }
}

/// Batas per IP dengan angka lebih longgar untuk jaringan kampus (banyak pengguna di balik satu IP).
struct BatasJaringan {
    biasa: Ember<IpAddr>,
    kampus: Ember<IpAddr>,
    jaringan_kampus: Vec<Cidr>,
    percaya_proxy: bool,
}

async fn batasi_jaringan(
    State(b): State<Arc<BatasJaringan>>,
    req: Request,
    next: Next,
) -> Response {
    let ip = ip_klien(&req, b.percaya_proxy).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let ember = if b.jaringan_kampus.iter().any(|c| c.memuat(ip)) {
        &b.kampus
    } else {
        &b.biasa
    };
    match ember.periksa(&kelompok_ip(ip)) {
        Ok(()) => next.run(req).await,
        Err(tunggu) => {
            let mut res = GalatApi::TerlaluBanyakPermintaan.into_response();
            res.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(tunggu));
            res
        }
    }
}

/// Batas per IP untuk API umum dan rute login: `biasa` per menit, atau `kampus` per menit untuk IP di
/// `jaringan_kampus`.
pub fn dengan_batas_jaringan<S: Clone + Send + Sync + 'static>(
    router: axum::Router<S>,
    biasa: u32,
    kampus: u32,
    jaringan_kampus: &[Cidr],
    percaya_proxy: bool,
) -> axum::Router<S> {
    let batas = Arc::new(BatasJaringan {
        biasa: Ember::baru(biasa),
        kampus: Ember::baru(kampus),
        jaringan_kampus: jaringan_kampus.to_vec(),
        percaya_proxy,
    });
    router.layer(axum::middleware::from_fn_with_state(batas, batasi_jaringan))
}

/// Memasang pembatas laju per IP klien pada sekumpulan rute unggah: ember berisi `per_menit` permintaan,
/// terisi ulang merata sepanjang satu menit.
pub fn dengan_pembatas<S: Clone + Send + Sync + 'static>(
    router: axum::Router<S>,
    per_menit: u32,
    percaya_proxy: bool,
) -> axum::Router<S> {
    use tower_governor::{governor::GovernorConfigBuilder, GovernorLayer};

    let konfig = GovernorConfigBuilder::default()
        .period(Duration::from_secs_f64(60.0 / f64::from(per_menit)))
        .burst_size(per_menit)
        .key_extractor(KunciIp { percaya_proxy })
        .finish()
        .expect("batas laju sudah divalidasi minimal 1");
    let konfig = Arc::new(konfig);

    // Bersihkan ember IP yang sudah lama tidak aktif agar memori tidak tumbuh tanpa batas.
    let limiter = konfig.limiter().clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            limiter.retain_recent();
        }
    });

    router.layer(GovernorLayer::new(konfig).error_handler(galat_pembatas_laju))
}
