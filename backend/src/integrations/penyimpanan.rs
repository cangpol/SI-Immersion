//! Penyimpanan berkas S3-kompatibel (MinIO). Basis data hanya menyimpan metadata dan hash; isi berkas ada di sini.
//! Backend memakai `Memori` di tes supaya logika unggah bisa dites tanpa MinIO; satu tes terpisah menguji S3 sungguhan.

use std::{sync::Arc, time::Duration};

use axum::body::Bytes;
use object_store::{
    aws::{AmazonS3, AmazonS3Builder},
    memory::InMemory,
    path::Path,
    signer::Signer,
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutOptions, PutPayload,
};

use crate::config::ConfigS3;

#[derive(Debug)]
pub struct GalatPenyimpanan(pub String);

impl std::fmt::Display for GalatPenyimpanan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<object_store::Error> for GalatPenyimpanan {
    fn from(e: object_store::Error) -> Self {
        Self(e.to_string())
    }
}

enum Dalam {
    S3 {
        tulis: AmazonS3,
        /// Dibangun dengan alamat yang dijangkau browser, karena tanda tangan mencakup host.
        penandatangan: AmazonS3,
    },
    Memori(InMemory),
}

#[derive(Clone)]
pub struct Penyimpanan {
    dalam: Arc<Dalam>,
}

fn bangun(c: &ConfigS3, endpoint: &str) -> Result<AmazonS3, GalatPenyimpanan> {
    Ok(AmazonS3Builder::new()
        .with_endpoint(endpoint)
        .with_bucket_name(&c.bucket)
        .with_region(&c.region)
        .with_access_key_id(&c.access_key)
        .with_secret_access_key(&c.secret_key)
        .with_allow_http(endpoint.starts_with("http://"))
        .with_virtual_hosted_style_request(false)
        .build()?)
}

impl Penyimpanan {
    pub fn dari_config(c: &ConfigS3) -> Result<Self, GalatPenyimpanan> {
        let publik = c.endpoint_publik.as_deref().unwrap_or(&c.endpoint);
        Ok(Self {
            dalam: Arc::new(Dalam::S3 {
                tulis: bangun(c, &c.endpoint)?,
                penandatangan: bangun(c, publik)?,
            }),
        })
    }

    /// Penyimpanan dalam memori untuk tes. Tautan unduhnya berbentuk `memori://unduh/<kunci>?berlaku=<detik>`.
    pub fn memori() -> Self {
        Self {
            dalam: Arc::new(Dalam::Memori(InMemory::new())),
        }
    }

    pub async fn simpan(
        &self,
        kunci: &str,
        isi: Bytes,
        jenis_isi: &str,
        nama_unduh: &str,
    ) -> Result<(), GalatPenyimpanan> {
        let mut atribut = Attributes::new();
        atribut.insert(Attribute::ContentType, jenis_isi.to_string().into());
        atribut.insert(
            Attribute::ContentDisposition,
            format!("attachment; filename=\"{nama_unduh}\"").into(),
        );
        let opsi = PutOptions {
            attributes: atribut,
            ..Default::default()
        };
        let path = Path::from(kunci);
        let payload = PutPayload::from_bytes(isi);
        match &*self.dalam {
            Dalam::S3 { tulis, .. } => tulis.put_opts(&path, payload, opsi).await?,
            Dalam::Memori(m) => m.put_opts(&path, payload, opsi).await?,
        };
        Ok(())
    }

    pub async fn ambil(&self, kunci: &str) -> Result<Bytes, GalatPenyimpanan> {
        let path = Path::from(kunci);
        let hasil = match &*self.dalam {
            Dalam::S3 { tulis, .. } => tulis.get(&path).await?,
            Dalam::Memori(m) => m.get(&path).await?,
        };
        Ok(hasil.bytes().await?)
    }

    pub async fn hapus(&self, kunci: &str) -> Result<(), GalatPenyimpanan> {
        let path = Path::from(kunci);
        match &*self.dalam {
            Dalam::S3 { tulis, .. } => tulis.delete(&path).await?,
            Dalam::Memori(m) => m.delete(&path).await?,
        };
        Ok(())
    }

    /// Tautan unduh bertanda tangan yang berlaku `detik` detik. Pemanggil wajib sudah memeriksa hak akses.
    pub async fn url_unduh(&self, kunci: &str, detik: u64) -> Result<String, GalatPenyimpanan> {
        match &*self.dalam {
            Dalam::S3 { penandatangan, .. } => Ok(penandatangan
                .signed_url(
                    axum::http::Method::GET,
                    &Path::from(kunci),
                    Duration::from_secs(detik),
                )
                .await?
                .to_string()),
            Dalam::Memori(_) => Ok(format!("memori://unduh/{kunci}?berlaku={detik}")),
        }
    }
}
