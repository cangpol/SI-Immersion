//! Learning Agreement (LA) digital tiga pihak. LA dibangkitkan dari templat Aturan Skema saat penempatan
//! ditetapkan, lalu ditandatangani berurutan: mahasiswa, PIC Mitra penempatan, Kaprodi prodinya. Giliran ditentukan
//! server dari status LA (klien tidak mengirim status). Tanda tangan Kaprodi menjadikan LA Berlaku dan, untuk LA
//! pertama, memindahkan berkas ke `la_lengkap` lewat `workflow::jalankan_aksi_dalam` dalam transaksi yang sama.
//! Tanda tangan di sini adalah persetujuan elektronik internal (siapa, kapan, hash isi), bukan e-sign resmi.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{types::Uuid, PgConnection};
use utoipa::ToSchema;

use super::kandidat::mitra_pic;
use crate::{
    app::Status,
    audit::{self, Entri},
    auth::{muat_objek_berkas, wajib_dalam_cakupan, wajib_peran, Cakupan, Pengguna, Peran},
    error::{GalatApi, JsonAman},
    konteks::KonteksPermintaan,
    modules::mitra::transisi::{self, cari, Perpindahan, LA},
    workflow::{self, aksi::Aksi, Pemicu},
};

const MAKS_ALASAN: usize = 1000;
const BULAN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Isian yang dikenal templat LA. Templat dengan isian lain ditolak saat penetapan, bukan dibiarkan tampil mentah.
pub const ISIAN_DIKENAL: [&str; 13] = [
    "nama_mahasiswa",
    "nim",
    "prodi",
    "skema",
    "periode",
    "mitra",
    "lowongan",
    "lokasi",
    "mentor",
    "tanggal_mulai",
    "tanggal_selesai",
    "cpl",
    "mata_kuliah",
];

/// Mengganti `{{isian}}` pada templat. Mengembalikan daftar isian tak dikenal bila ada.
pub fn render(templat: &str, nilai: &[(&str, String)]) -> Result<String, Vec<String>> {
    let mut keluar = String::with_capacity(templat.len());
    let mut asing: Vec<String> = Vec::new();
    let mut sisa = templat;
    while let Some(awal) = sisa.find("{{") {
        keluar.push_str(&sisa[..awal]);
        let dalam = &sisa[awal + 2..];
        let Some(akhir) = dalam.find("}}") else {
            asing.push("{{ tanpa }}".into());
            keluar.push_str(&sisa[awal..]);
            sisa = "";
            break;
        };
        let nama = dalam[..akhir].trim();
        match nilai.iter().find(|(k, _)| *k == nama) {
            Some((_, v)) => keluar.push_str(v),
            None => {
                if !asing.iter().any(|a| a == nama) {
                    asing.push(nama.to_string());
                }
            }
        }
        sisa = &dalam[akhir + 2..];
    }
    keluar.push_str(sisa);
    if asing.is_empty() {
        Ok(keluar)
    } else {
        Err(asing)
    }
}

fn tanggal_id(hari: i32, bulan: i32, tahun: i32) -> String {
    let nama = BULAN
        .get(usize::try_from(bulan - 1).unwrap_or(0))
        .copied()
        .unwrap_or("-");
    format!("{hari} {nama} {tahun}")
}

fn hash(isi: &str) -> Vec<u8> {
    Sha256::digest(isi.as_bytes()).to_vec()
}

/// Membuat LA Draf (versi berikutnya) untuk sebuah penempatan, dari templat Aturan Skema dan data yang ada saat
/// ini. CPL dan mata kuliah konversi dari pemetaan SKS prodi yang sudah disahkan. Tidak memuat IPK atau SKS lulus.
pub async fn buat_draf(
    tx: &mut PgConnection,
    konteks: &KonteksPermintaan,
    penempatan_id: Uuid,
    pelaku: Option<(&Pengguna, Peran)>,
    alasan_amandemen: Option<&str>,
) -> Result<Uuid, GalatApi> {
    let d = sqlx::query!(
        r#"SELECT b.id AS berkas_id, ms.nama AS mahasiswa, ms.nim, ms.prodi_id, ms.pengguna_id AS "mahasiswa_pengguna_id?",
                  pr.nama AS prodi, pg.skema_id, sk.nama AS skema, per.nama AS periode,
                  m.nama AS mitra, l.judul, l.lokasi, l.jadwal_kerja AS "jadwal_kerja?", men.nama AS "mentor?", a.templat_la AS "templat?",
                  EXTRACT(DAY FROM p.tanggal_mulai)::int AS "hari_mulai!",
                  EXTRACT(MONTH FROM p.tanggal_mulai)::int AS "bulan_mulai!",
                  EXTRACT(YEAR FROM p.tanggal_mulai)::int AS "tahun_mulai!",
                  EXTRACT(DAY FROM p.tanggal_selesai)::int AS "hari_selesai?",
                  EXTRACT(MONTH FROM p.tanggal_selesai)::int AS "bulan_selesai?",
                  EXTRACT(YEAR FROM p.tanggal_selesai)::int AS "tahun_selesai?"
           FROM penempatan p
           JOIN berkas_immersion b ON b.id = p.berkas_id
           JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
           JOIN prodi pr ON pr.id = ms.prodi_id
           JOIN program pg ON pg.id = b.program_id
           JOIN skema sk ON sk.id = pg.skema_id
           JOIN aturan_skema a ON a.id = pg.aturan_skema_id
           JOIN periode per ON per.id = b.periode_id
           JOIN lowongan l ON l.id = p.lowongan_id
           JOIN mitra m ON m.id = l.mitra_id
           LEFT JOIN pengguna men ON men.id = p.mentor_id
           WHERE p.id = $1"#,
        penempatan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let templat = d.templat.as_deref().map(str::trim).unwrap_or_default();
    if templat.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Aturan Skema program ini belum memiliki templat Learning Agreement. Minta Biro Immersion melengkapinya di modul Program.".into(),
        ));
    }

    let mk = sqlx::query!(
        "SELECT id, kode_mk, nama_mk, sks FROM pemetaan_sks
         WHERE prodi_id = $1 AND skema_id = $2 AND disahkan_pada IS NOT NULL
           AND versi = (SELECT max(versi) FROM pemetaan_sks
                        WHERE prodi_id = $1 AND skema_id = $2 AND disahkan_pada IS NOT NULL)
         ORDER BY kode_mk",
        d.prodi_id,
        d.skema_id
    )
    .fetch_all(&mut *tx)
    .await?;
    if mk.is_empty() {
        return Err(GalatApi::DataTidakValid(format!(
            "Pemetaan SKS prodi {} untuk skema {} belum disahkan WR Akademik, sehingga mata kuliah konversi pada LA belum ada. Minta Kaprodi dan WR Akademik menyelesaikannya di modul Program.",
            d.prodi, d.skema
        )));
    }
    let mk_ids: Vec<Uuid> = mk.iter().map(|m| m.id).collect();
    let cpl = sqlx::query!(
        "SELECT DISTINCT c.kode, c.deskripsi FROM pemetaan_sks_cpl x JOIN cpl c ON c.id = x.cpl_id
         WHERE x.pemetaan_sks_id = ANY($1) ORDER BY c.kode",
        &mk_ids
    )
    .fetch_all(&mut *tx)
    .await?;

    let teks_cpl = cpl
        .iter()
        .map(|c| format!("- {}: {}", c.kode, c.deskripsi))
        .collect::<Vec<_>>()
        .join("\n");
    let teks_mk = mk
        .iter()
        .map(|m| format!("- {} {} ({} SKS)", m.kode_mk, m.nama_mk, m.sks))
        .collect::<Vec<_>>()
        .join("\n");
    let selesai = match (d.hari_selesai, d.bulan_selesai, d.tahun_selesai) {
        (Some(h), Some(b), Some(t)) => tanggal_id(h, b, t),
        _ => "-".into(),
    };
    let nilai: Vec<(&str, String)> = vec![
        ("nama_mahasiswa", d.mahasiswa.clone()),
        ("nim", d.nim.clone()),
        ("prodi", d.prodi.clone()),
        ("skema", d.skema.clone()),
        ("periode", d.periode.clone()),
        ("mitra", d.mitra.clone()),
        ("lowongan", d.judul.clone()),
        ("lokasi", d.lokasi.clone().unwrap_or_else(|| "-".into())),
        (
            "mentor",
            d.mentor
                .clone()
                .unwrap_or_else(|| "akan ditetapkan mitra".into()),
        ),
        (
            "tanggal_mulai",
            tanggal_id(d.hari_mulai, d.bulan_mulai, d.tahun_mulai),
        ),
        ("tanggal_selesai", selesai),
        ("cpl", teks_cpl),
        ("mata_kuliah", teks_mk),
    ];
    let isi = render(templat, &nilai).map_err(|asing| {
        GalatApi::DataTidakValid(format!(
            "Templat Learning Agreement memuat isian yang tidak dikenal: {}. Isian yang tersedia: {}. Perbaiki templat di modul Program.",
            asing.iter().map(|a| format!("{{{{{a}}}}}")).collect::<Vec<_>>().join(", "),
            ISIAN_DIKENAL.iter().map(|a| format!("{{{{{a}}}}}")).collect::<Vec<_>>().join(", ")
        ))
    })?;

    let versi = sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(versi), 0) + 1 AS "versi!" FROM learning_agreement WHERE penempatan_id = $1"#,
        penempatan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let json_cpl: Vec<_> = cpl
        .iter()
        .map(|c| json!({ "kode": c.kode, "deskripsi": c.deskripsi }))
        .collect();
    let json_mk: Vec<_> = mk
        .iter()
        .map(|m| json!({ "kode": m.kode_mk, "nama": m.nama_mk, "sks": m.sks }))
        .collect();
    let la_id = sqlx::query_scalar!(
        "INSERT INTO learning_agreement (penempatan_id, versi, isi, hash_isi, cpl, mata_kuliah, alasan_amandemen, dibuat_oleh, jadwal_kerja)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        penempatan_id,
        versi,
        isi,
        hash(&isi),
        json!(json_cpl),
        json!(json_mk),
        alasan_amandemen,
        pelaku.map(|(p, _)| p.id),
        d.jadwal_kerja
    )
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query!(
        "INSERT INTO riwayat_status (entitas, entitas_id, dari_status, ke_status, aksi, pelaku_id, peran, alasan)
         VALUES ('learning_agreement', $1, NULL, 'draf', $2, $3, $4::text::peran, $5)",
        la_id,
        if versi == 1 { "buat" } else { "amandemen" },
        pelaku.map(|(p, _)| p.id),
        pelaku.map(|(_, r)| r.sebagai_str()),
        alasan_amandemen
    )
    .execute(&mut *tx)
    .await?;
    audit::catat(
        tx,
        konteks,
        Entri {
            aksi: if versi == 1 {
                "buat_la"
            } else {
                "amandemen_la"
            },
            entitas: "learning_agreement",
            entitas_id: Some(la_id),
            peran: pelaku.map(|(_, r)| r),
            nilai_lama: None,
            nilai_baru: Some(json!({ "penempatan_id": penempatan_id, "versi": versi })),
            alasan: alasan_amandemen,
        },
    )
    .await?;
    if let Some(mhs) = d.mahasiswa_pengguna_id {
        beri_tahu(
            tx,
            d.berkas_id,
            mhs,
            "la_siap",
            "Learning Agreement Anda siap ditandatangani. Buka Daftar Immersion, baca isinya, lalu tanda tangani.",
        )
        .await?;
    }
    Ok(la_id)
}

async fn beri_tahu(
    tx: &mut PgConnection,
    berkas_id: Uuid,
    pengguna_id: Uuid,
    jenis: &str,
    pesan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan) VALUES ($1, $2, $3, $4)",
        jenis,
        berkas_id,
        pengguna_id,
        pesan
    )
    .execute(tx)
    .await?;
    Ok(())
}

async fn beri_tahu_pic(
    tx: &mut PgConnection,
    berkas_id: Uuid,
    mitra_id: Uuid,
    pesan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan)
         SELECT 'la_menunggu_tanda_tangan', $1, pp.pengguna_id, $3
         FROM peran_pengguna pp
         WHERE pp.peran = 'pic_mitra' AND pp.mitra_id = $2
           AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())",
        berkas_id,
        mitra_id,
        pesan
    )
    .execute(tx)
    .await?;
    Ok(())
}

async fn beri_tahu_kaprodi(
    tx: &mut PgConnection,
    berkas_id: Uuid,
    prodi_id: Uuid,
    pesan: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan)
         SELECT 'la_menunggu_tanda_tangan', $1, pp.pengguna_id, $3
         FROM peran_pengguna pp
         WHERE pp.peran = 'kaprodi' AND pp.prodi_id = $2
           AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())",
        berkas_id,
        prodi_id,
        pesan
    )
    .execute(tx)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- pihak dan giliran

struct PihakLa {
    mahasiswa_pengguna_id: Option<Uuid>,
    mitra_id: Uuid,
    prodi_id: Uuid,
}

/// Peran penandatangan yang sah dipegang `p` untuk LA ini (mahasiswa pemilik, PIC mitra penempatan, Kaprodi prodi).
fn peran_sah(p: &Pengguna, k: &PihakLa) -> Vec<Peran> {
    let mut hasil = Vec::new();
    if k.mahasiswa_pengguna_id == Some(p.id) && p.peran.iter().any(|x| x.peran == Peran::Mahasiswa)
    {
        hasil.push(Peran::Mahasiswa);
    }
    if mitra_pic(p).contains(&k.mitra_id) {
        hasil.push(Peran::PicMitra);
    }
    if p.peran.iter().any(|x| {
        x.peran == Peran::Kaprodi && matches!(&x.cakupan, Cakupan::Prodi(id) if *id == k.prodi_id)
    }) {
        hasil.push(Peran::Kaprodi);
    }
    hasil
}

fn giliran(status: &str) -> Option<Peran> {
    cari(LA, status, "tandatangani").and_then(|t| t.peran)
}

fn urutan(peran: Peran) -> i16 {
    match peran {
        Peran::Mahasiswa => 1,
        Peran::PicMitra => 2,
        _ => 3,
    }
}

// ---------------------------------------------------------------- lihat

#[derive(Serialize, ToSchema)]
pub struct TandaTanganLa {
    pub urutan: i16,
    pub peran: String,
    pub nama: String,
    pub waktu: String,
}

#[derive(Serialize, ToSchema)]
pub struct VersiLa {
    pub id: Uuid,
    pub versi: i32,
    /// draf, ttd_mahasiswa, ttd_mitra, berlaku, atau diarsipkan.
    pub status: String,
    pub isi: String,
    /// SHA-256 isi (heksadesimal); sama dengan yang tercatat pada setiap tanda tangan.
    pub hash_isi: String,
    pub alasan_amandemen: Option<String>,
    pub tanda_tangan: Vec<TandaTanganLa>,
    /// Peran yang berikutnya menandatangani; kosong bila LA sudah Berlaku atau diarsipkan.
    pub giliran: Option<String>,
    /// Anda yang sedang membuka boleh menandatangani sekarang.
    pub boleh_tandatangani: bool,
    pub dibuat_pada: String,
    pub berlaku_pada: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct RingkasanVersiLa {
    pub id: Uuid,
    pub versi: i32,
    pub status: String,
}

#[derive(Serialize, ToSchema)]
pub struct DetailLa {
    pub berkas_id: Uuid,
    pub ada: bool,
    /// Versi terbaru (yang sedang berjalan bila ada amandemen, jika tidak yang berlaku).
    pub terbaru: Option<VersiLa>,
    /// Seluruh versi, terbaru lebih dulu.
    pub versi: Vec<RingkasanVersiLa>,
}

const PERAN_LIHAT: &[Peran] = &[
    Peran::Mahasiswa,
    Peran::PicMitra,
    Peran::Kaprodi,
    Peran::StafBiroImmersion,
    Peran::KepalaBiroImmersion,
];

async fn pihak_dari_penempatan(
    db: impl sqlx::PgExecutor<'_>,
    penempatan_id: Uuid,
) -> Result<PihakLa, sqlx::Error> {
    let r = sqlx::query!(
        "SELECT l.mitra_id, ms.prodi_id, ms.pengguna_id AS mahasiswa_pengguna_id
         FROM penempatan p JOIN berkas_immersion b ON b.id = p.berkas_id
         JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
         JOIN lowongan l ON l.id = p.lowongan_id WHERE p.id = $1",
        penempatan_id
    )
    .fetch_one(db)
    .await?;
    Ok(PihakLa {
        mahasiswa_pengguna_id: r.mahasiswa_pengguna_id,
        mitra_id: r.mitra_id,
        prodi_id: r.prodi_id,
    })
}

/// Learning Agreement berkas ini: versi terbaru, tanda tangan, dan giliran. Mahasiswa pemilik, PIC mitra
/// penempatan, Kaprodi prodinya, Staf Biro, dan Kepala Biro.
#[utoipa::path(get, path = "/api/berkas/{id}/la", operation_id = "la_lihat",
    params(("id" = Uuid, Path, description = "ID berkas")), responses(
    (status = 200, body = DetailLa),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Peran tidak berhak atau di luar cakupan"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
))]
pub async fn lihat(
    State(status): State<Status>,
    pengguna: Pengguna,
    Path(id): Path<Uuid>,
) -> Result<Json<DetailLa>, GalatApi> {
    wajib_peran(&pengguna, PERAN_LIHAT)?;
    let objek = muat_objek_berkas(&status.db, id).await?;
    wajib_dalam_cakupan(&pengguna, &objek)?;
    // Mahasiswa hanya berkasnya sendiri (cakupan sudah menjamin); peran Mahasiswa lain tak punya akses ke sini.

    let penempatan = sqlx::query!(
        r#"SELECT id, status::text AS "status!" FROM penempatan WHERE berkas_id = $1
           ORDER BY (status = 'aktif') DESC, dibuat_pada DESC LIMIT 1"#,
        id
    )
    .fetch_optional(&status.db)
    .await?;
    let Some(penempatan) = penempatan else {
        return Ok(Json(DetailLa {
            berkas_id: id,
            ada: false,
            terbaru: None,
            versi: Vec::new(),
        }));
    };
    let semua = sqlx::query!(
        r#"SELECT id, versi, status::text AS "status!", isi, encode(hash_isi, 'hex') AS "hash!", alasan_amandemen,
                  to_char(dibuat_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "dibuat_pada!",
                  to_char(berlaku_pada AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "berlaku_pada?"
           FROM learning_agreement WHERE penempatan_id = $1 ORDER BY versi DESC"#,
        penempatan.id
    )
    .fetch_all(&status.db)
    .await?;
    let Some(t) = semua.first() else {
        return Ok(Json(DetailLa {
            berkas_id: id,
            ada: false,
            terbaru: None,
            versi: Vec::new(),
        }));
    };
    let tanda = sqlx::query!(
        r#"SELECT t.urutan, t.peran::text AS "peran!", u.nama,
                  to_char(t.waktu AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "waktu!"
           FROM tanda_tangan_la t JOIN pengguna u ON u.id = t.penandatangan_id
           WHERE t.la_id = $1 ORDER BY t.urutan"#,
        t.id
    )
    .fetch_all(&status.db)
    .await?;
    let pihak = pihak_dari_penempatan(&status.db, penempatan.id).await?;
    let giliran_sekarang = if penempatan.status == "aktif" {
        giliran(&t.status)
    } else {
        None
    };
    let boleh = giliran_sekarang.is_some_and(|g| peran_sah(&pengguna, &pihak).contains(&g));
    Ok(Json(DetailLa {
        berkas_id: id,
        ada: true,
        terbaru: Some(VersiLa {
            id: t.id,
            versi: t.versi,
            status: t.status.clone(),
            isi: t.isi.clone(),
            hash_isi: t.hash.clone(),
            alasan_amandemen: t.alasan_amandemen.clone(),
            tanda_tangan: tanda
                .into_iter()
                .map(|x| TandaTanganLa {
                    urutan: x.urutan,
                    peran: x.peran,
                    nama: x.nama,
                    waktu: x.waktu,
                })
                .collect(),
            giliran: giliran_sekarang.map(|g| g.sebagai_str().to_string()),
            boleh_tandatangani: boleh,
            dibuat_pada: t.dibuat_pada.clone(),
            berlaku_pada: t.berlaku_pada.clone(),
        }),
        versi: semua
            .iter()
            .map(|v| RingkasanVersiLa {
                id: v.id,
                versi: v.versi,
                status: v.status.clone(),
            })
            .collect(),
    }))
}

// ---------------------------------------------------------------- tandatangani

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyTandaTangan {
    /// Wajib benar bagi mahasiswa: persetujuan pemrosesan data pribadi (UU 27/2022). Diabaikan peran lain.
    pub setuju_data_pribadi: Option<bool>,
    /// Wajib benar bagi mahasiswa: persetujuan mengambil lokasi saat tombol absen ditekan, tidak dilacak terus-menerus
    /// (UU 27/2022). Diabaikan peran lain.
    pub setuju_lokasi: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct HasilTandaTangan {
    pub la_id: Uuid,
    pub status: String,
    /// Status berkas sesudah tanda tangan (`la_lengkap` setelah LA pertama berlaku).
    pub status_berkas: String,
    pub berlaku: bool,
}

/// Menandatangani LA sesuai giliran: mahasiswa, lalu PIC Mitra, lalu Kaprodi. Giliran ditentukan dari status LA.
/// Tanda tangan Kaprodi menjadikan LA Berlaku dan, untuk LA pertama, memindahkan berkas ke LA Lengkap.
#[utoipa::path(post, path = "/api/la/{id}/tandatangani", operation_id = "la_tandatangani",
    params(("id" = Uuid, Path, description = "ID Learning Agreement")), request_body = BodyTandaTangan, responses(
    (status = 200, body = HasilTandaTangan),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan salah satu penandatangan LA ini"),
    (status = 404, body = crate::error::BodyGalat, description = "LA tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Bukan giliran Anda, LA sudah berlaku, atau penempatan ditutup"),
    (status = 422, body = crate::error::BodyGalat, description = "Persetujuan data pribadi belum diberikan"),
))]
pub async fn tandatangani(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyTandaTangan>,
) -> Result<Json<HasilTandaTangan>, GalatApi> {
    let awal = sqlx::query!(
        "SELECT p.id AS penempatan_id, p.berkas_id FROM learning_agreement la
         JOIN penempatan p ON p.id = la.penempatan_id WHERE la.id = $1",
        id
    )
    .fetch_optional(&status.db)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan(
            "Learning Agreement tidak ditemukan. Muat ulang halaman berkas.".into(),
        )
    })?;
    let pihak = pihak_dari_penempatan(&status.db, awal.penempatan_id).await?;
    let sah = peran_sah(&pengguna, &pihak);
    if sah.is_empty() {
        return Err(GalatApi::Dilarang(
            "Anda bukan salah satu penandatangan Learning Agreement ini. Penandatangannya mahasiswa pemilik berkas, PIC mitra tempat penempatan, dan Kaprodi prodi mahasiswa.".into(),
        ));
    }

    // Kunci berkas lebih dulu, baru LA: urutan yang sama di semua jalur mencegah kebuntuan.
    let mut tx = status.db.begin().await?;
    let berkas_status = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        awal.berkas_id
    )
    .fetch_one(&mut *tx)
    .await?;
    let la = sqlx::query!(
        r#"SELECT status::text AS "status!", versi, hash_isi FROM learning_agreement WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    let penempatan_status = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM penempatan WHERE id = $1"#,
        awal.penempatan_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if penempatan_status != "aktif" {
        return Err(GalatApi::UrutanTidakSah(
            "Penempatan untuk LA ini sudah ditutup, sehingga LA tidak dapat ditandatangani lagi."
                .into(),
        ));
    }
    let Some(t) = cari(LA, &la.status, "tandatangani") else {
        return Err(GalatApi::UrutanTidakSah(
            "Learning Agreement ini sudah selesai ditandatangani atau diarsipkan. Muat ulang halaman berkas.".into(),
        ));
    };
    let giliran_peran = t.peran.ok_or(GalatApi::Internal)?;
    if !sah.contains(&giliran_peran) {
        return Err(GalatApi::UrutanTidakSah(format!(
            "Belum giliran Anda atau Anda sudah menandatangani. Saat ini LA menunggu tanda tangan {}.",
            giliran_peran.label()
        )));
    }
    if !matches!(berkas_status.as_str(), "ditempatkan" | "la_lengkap") {
        return Err(GalatApi::UrutanTidakSah(
            "Berkas tidak lagi berstatus Ditempatkan, sehingga LA tidak dapat ditandatangani. Muat ulang halaman berkas.".into(),
        ));
    }
    if giliran_peran == Peran::Mahasiswa && b.setuju_data_pribadi != Some(true) {
        return Err(GalatApi::DataTidakValid(
            "Anda perlu menyetujui pemrosesan data pribadi (lokasi saat absen dan data kegiatan) untuk menandatangani Learning Agreement. Centang persetujuan lalu tanda tangani lagi.".into(),
        ));
    }

    if giliran_peran == Peran::Mahasiswa && b.setuju_lokasi != Some(true) {
        return Err(GalatApi::DataTidakValid(
            "Anda perlu menyetujui pengambilan lokasi saat menekan tombol absen (lokasi tidak dilacak terus-menerus) untuk menandatangani Learning Agreement. Centang persetujuan lokasi lalu tanda tangani lagi.".into(),
        ));
    }

    sqlx::query!(
        "INSERT INTO tanda_tangan_la (la_id, urutan, penandatangan_id, peran, hash_isi, persetujuan_data_pribadi, persetujuan_lokasi)
         VALUES ($1, $2, $3, $4::text::peran, $5, $6, $7)",
        id,
        urutan(giliran_peran),
        pengguna.id,
        giliran_peran.sebagai_str(),
        la.hash_isi,
        b.setuju_data_pribadi == Some(true) && giliran_peran == Peran::Mahasiswa,
        b.setuju_lokasi == Some(true) && giliran_peran == Peran::Mahasiswa
    )
    .execute(&mut *tx)
    .await?;

    let berlaku = t.ke == "berlaku";
    if berlaku {
        // Versi lama diarsipkan lebih dulu: hanya satu LA berlaku per penempatan (dijaga indeks unik).
        let lama = sqlx::query!(
            "UPDATE learning_agreement SET status = 'diarsipkan' WHERE penempatan_id = $1 AND status = 'berlaku' AND id <> $2
             RETURNING id",
            awal.penempatan_id,
            id
        )
        .fetch_all(&mut *tx)
        .await?;
        for l in lama {
            let a = cari(LA, "berlaku", "arsipkan").ok_or(GalatApi::Internal)?;
            transisi::catat(
                &mut tx,
                &konteks,
                Perpindahan {
                    entitas: "learning_agreement",
                    id: l.id,
                    dari: "berlaku",
                    ke: a.ke,
                    aksi: a.aksi,
                    pelaku_id: None,
                    peran: None,
                    alasan: Some("Digantikan versi amandemen yang berlaku."),
                },
            )
            .await?;
        }
    }
    sqlx::query!(
        "UPDATE learning_agreement
         SET status = $2::text::status_la, berlaku_pada = CASE WHEN $2 = 'berlaku' THEN now() ELSE berlaku_pada END
         WHERE id = $1",
        id,
        t.ke
    )
    .execute(&mut *tx)
    .await?;
    transisi::catat(
        &mut tx,
        &konteks,
        Perpindahan {
            entitas: "learning_agreement",
            id,
            dari: &la.status,
            ke: t.ke,
            aksi: t.aksi,
            pelaku_id: Some(pengguna.id),
            peran: Some(giliran_peran),
            alasan: None,
        },
    )
    .await?;

    let mut status_berkas = berkas_status.clone();
    if berlaku && berkas_status == "ditempatkan" {
        let hasil = workflow::jalankan_aksi_dalam(
            &mut tx,
            &konteks,
            Pemicu::Modul(&pengguna),
            awal.berkas_id,
            Aksi::TandatanganiLa,
            None,
        )
        .await?;
        status_berkas = hasil.ke.sebagai_str().to_string();
    }

    match giliran_peran {
        Peran::Mahasiswa => {
            beri_tahu_pic(
                &mut tx,
                awal.berkas_id,
                pihak.mitra_id,
                "Mahasiswa sudah menandatangani Learning Agreement. Giliran Anda menandatangani.",
            )
            .await?
        }
        Peran::PicMitra => {
            beri_tahu_kaprodi(
                &mut tx,
                awal.berkas_id,
                pihak.prodi_id,
                "Mahasiswa dan mitra sudah menandatangani Learning Agreement. Giliran Anda menandatangani.",
            )
            .await?
        }
        _ => {
            if la.versi > 1 {
                if let Some(mhs) = pihak.mahasiswa_pengguna_id {
                    beri_tahu(
                        &mut tx,
                        awal.berkas_id,
                        mhs,
                        "la_berlaku",
                        "Amandemen Learning Agreement Anda sudah berlaku.",
                    )
                    .await?;
                }
            }
        }
    }
    tx.commit().await?;
    Ok(Json(HasilTandaTangan {
        la_id: id,
        status: t.ke.to_string(),
        status_berkas,
        berlaku,
    }))
}

// ---------------------------------------------------------------- amandemen

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyAmandemen {
    /// Alasan amandemen; wajib.
    pub alasan: String,
}

#[derive(Serialize, ToSchema)]
pub struct HasilAmandemen {
    pub la_id: Uuid,
    pub versi: i32,
    pub status: String,
}

/// Staf Biro Immersion membuat amandemen: versi baru dibangkitkan ulang dari templat dan data terkini, lalu
/// menempuh urutan tanda tangan yang sama. Versi lama tetap Berlaku sampai versi baru Berlaku.
#[utoipa::path(post, path = "/api/berkas/{id}/la/amandemen", operation_id = "la_amandemen",
    params(("id" = Uuid, Path, description = "ID berkas")), request_body = BodyAmandemen, responses(
    (status = 200, body = HasilAmandemen),
    (status = 401, body = crate::error::BodyGalat, description = "Belum masuk"),
    (status = 403, body = crate::error::BodyGalat, description = "Bukan Staf Biro Immersion"),
    (status = 404, body = crate::error::BodyGalat, description = "Berkas tidak ada"),
    (status = 409, body = crate::error::BodyGalat, description = "Berkas belum LA Lengkap atau masih ada versi berjalan"),
    (status = 422, body = crate::error::BodyGalat, description = "Alasan kosong atau templat tidak valid"),
))]
pub async fn amandemen(
    State(status): State<Status>,
    pengguna: Pengguna,
    konteks: KonteksPermintaan,
    Path(id): Path<Uuid>,
    JsonAman(b): JsonAman<BodyAmandemen>,
) -> Result<Json<HasilAmandemen>, GalatApi> {
    wajib_peran(&pengguna, &[Peran::StafBiroImmersion])?;
    let alasan = b.alasan.trim();
    if alasan.is_empty() {
        return Err(GalatApi::DataTidakValid(
            "Alasan amandemen wajib diisi. Tulis apa yang berubah agar ketiga pihak tahu mengapa harus menandatangani ulang.".into(),
        ));
    }
    if alasan.chars().count() > MAKS_ALASAN {
        return Err(GalatApi::DataTidakValid(format!(
            "Alasan terlalu panjang. Ringkas hingga maksimal {MAKS_ALASAN} karakter."
        )));
    }

    let mut tx = status.db.begin().await?;
    let berkas_status = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM berkas_immersion WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::TidakDitemukan("Berkas tidak ditemukan. Periksa kembali nomor berkasnya.".into())
    })?;
    if berkas_status != "la_lengkap" {
        return Err(GalatApi::UrutanTidakSah(
            "Amandemen hanya dapat dibuat untuk berkas yang Learning Agreement-nya sudah lengkap. Muat ulang berkas untuk melihat statusnya.".into(),
        ));
    }
    let penempatan = sqlx::query_scalar!(
        "SELECT id FROM penempatan WHERE berkas_id = $1 AND status = 'aktif'",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        GalatApi::UrutanTidakSah("Berkas ini tidak memiliki penempatan aktif.".into())
    })?;
    let berjalan = sqlx::query_scalar!(
        "SELECT id FROM learning_agreement WHERE penempatan_id = $1 AND status IN ('draf', 'ttd_mahasiswa', 'ttd_mitra')",
        penempatan
    )
    .fetch_optional(&mut *tx)
    .await?;
    if berjalan.is_some() {
        return Err(GalatApi::UrutanTidakSah(
            "Masih ada amandemen yang sedang ditandatangani. Selesaikan versi itu sebelum membuat amandemen baru.".into(),
        ));
    }
    let la_id = buat_draf(
        &mut tx,
        &konteks,
        penempatan,
        Some((&pengguna, Peran::StafBiroImmersion)),
        Some(alasan),
    )
    .await?;
    let versi = sqlx::query_scalar!("SELECT versi FROM learning_agreement WHERE id = $1", la_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(HasilAmandemen {
        la_id,
        versi,
        status: "draf".into(),
    }))
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn isian_diganti_dan_yang_tak_dikenal_dilaporkan() {
        let nilai = [
            ("nama_mahasiswa", "Ani".to_string()),
            ("mitra", "PT Alfa".to_string()),
        ];
        assert_eq!(
            render("LA {{nama_mahasiswa}} di {{ mitra }}.", &nilai).unwrap(),
            "LA Ani di PT Alfa."
        );
        assert_eq!(render("tanpa isian", &nilai).unwrap(), "tanpa isian");
        let asing = render("{{nim}} dan {{gaji}} dan {{gaji}}", &nilai).unwrap_err();
        assert_eq!(asing, ["nim", "gaji"]);
        assert!(render("rusak {{mitra", &nilai).is_err());
    }

    #[test]
    fn tanggal_ditulis_gaya_indonesia() {
        assert_eq!(tanggal_id(17, 11, 2026), "17 Nov 2026");
        assert_eq!(tanggal_id(1, 5, 2027), "1 Mei 2027");
    }
}
