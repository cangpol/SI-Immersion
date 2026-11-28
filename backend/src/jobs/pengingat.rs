//! Pembangkit pengingat dan eskalasi (M7). Hanya MENGANTRE ke `antrean_notifikasi` (pengirimannya dikerjakan pekerja
//! notifikasi) dan membuka/menaikkan kasus. Semuanya idempoten: kunci dedup atau constraint unik membuat kejadian yang
//! sama tidak pernah diantre atau dibuat dua kali, jadi aman dijalankan beberapa instance dan boleh diulang kapan saja.
//!
//! 1. Pengingat logbook: Senin 12.00 sampai 23.59 WIB, mahasiswa yang logbook minggu lalunya belum diajukan.
//! 2. Eskalasi tugas pemeriksa (logbook dan laporan): hari ke-10 ke PIC Mitra (giliran Mentor) atau Kaprodi (giliran
//!    Dosen); hari ke-14 membuka kasus otomatis (jenis `mitra` atau `akademik`).
//! 3. Peringatan dini: dicatat sejak pertama terdeteksi, diberitahukan sekali ke Dosen dan Staf Biro, ditutup saat
//!    membaik, dan dieskalasi sekali ke Kepala Biro bila masih berlaku setelah 2 hari kerja.
//! 4. Kasus tanpa respons: `dibuka` atau `ditriase` lebih dari 2 hari kerja naik ke tingkat 2.
//!
//! Tidak ada tindakan yang dilakukan atas nama siapa pun: eskalasi hanya memberi tahu dan menaikkan tingkat; kasus
//! otomatis tidak punya penanggung jawab sampai Staf Biro melakukan triase.

use std::time::Duration;

use chrono::{DateTime, Duration as Selang, NaiveDate, Utc};
use serde_json::json;
use sqlx::{types::Uuid, PgPool};

use super::konteks_job;
use crate::{
    audit::{self, Entri},
    modules::{
        monitoring::{
            kasus::{catat_riwayat, CatatRiwayat},
            kunjungan::tanggal_indonesia,
            peringatan,
        },
        pelaksanaan::antrean::{ESKALASI_PIC_HARI, KASUS_BIRO_HARI},
        presensi::jadwal::{hari_kerja_sesudah, waktu_wib},
    },
};

/// Tenggat respons peringatan dini dan kasus, dalam hari kerja (Senin sampai Jumat).
pub const TENGGAT_RESPONS_HARI_KERJA: i32 = 2;
const JAM_PENGINGAT_MENIT: u32 = 12 * 60;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HasilPembangkit {
    pub pengingat_logbook: u64,
    pub eskalasi_pic: u64,
    pub eskalasi_kaprodi: u64,
    pub kasus_otomatis: u64,
    pub peringatan_baru: u64,
    pub peringatan_ditutup: u64,
    pub peringatan_dieskalasi: u64,
    pub kasus_dieskalasi: u64,
    pub pengingat_survei: u64,
}

/// Senin minggu lalu bila `sekarang` jatuh pada hari Senin WIB pukul 12.00 atau sesudahnya; selain itu kosong. Tidak ada
/// "mengejar" pada hari lain: pengingat "batas akhir hari ini" menjadi keliru sesudah Senin.
pub fn senin_minggu_lalu(sekarang: DateTime<Utc>) -> Option<NaiveDate> {
    let (tanggal, hari_iso, menit) = waktu_wib(sekarang);
    (hari_iso == 1 && menit >= JAM_PENGINGAT_MENIT).then(|| tanggal - Selang::days(7))
}

/// Menjalankan semua pembangkit. Satu pembangkit yang galat tidak menghentikan yang lain; galat pertama dikembalikan
/// sesudah semuanya dicoba.
pub async fn jalankan_semua(
    db: &PgPool,
    sekarang: DateTime<Utc>,
) -> Result<HasilPembangkit, sqlx::Error> {
    let mut h = HasilPembangkit::default();
    let mut galat: Option<sqlx::Error> = None;
    let mut catat = |nama: &str, r: Result<(), sqlx::Error>| {
        if let Err(e) = r {
            tracing::error!(pembangkit = nama, error = %e, "pembangkit pengingat gagal");
            galat.get_or_insert(e);
        }
    };
    catat(
        "pengingat_logbook",
        pengingat_logbook(db, sekarang)
            .await
            .map(|n| h.pengingat_logbook = n),
    );
    catat(
        "eskalasi_tugas",
        eskalasi_tugas(db).await.map(|(a, b, c)| {
            h.eskalasi_pic = a;
            h.eskalasi_kaprodi = b;
            h.kasus_otomatis = c;
        }),
    );
    catat(
        "peringatan_dini",
        peringatan_dini(db).await.map(|(a, b, c)| {
            h.peringatan_baru = a;
            h.peringatan_ditutup = b;
            h.peringatan_dieskalasi = c;
        }),
    );
    catat(
        "kasus_tanpa_respons",
        kasus_tanpa_respons(db)
            .await
            .map(|n| h.kasus_dieskalasi = n),
    );
    catat(
        "pengingat_survei",
        pengingat_survei(db, sekarang)
            .await
            .map(|n| h.pengingat_survei = n),
    );
    match galat {
        Some(e) => Err(e),
        None => Ok(h),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// 0. Undangan dan pengingat survei (M9): undangan saat instrumen terbuka bagi responden, lalu dua pengingat (hari ke-7
// dan ke-12) sampai tenggat 14 hari. Hanya tahap terakhir yang sudah lewat yang diantre, jadi pembangkit yang baru
// menyala pada hari ke-13 tidak mengirim tiga pesan sekaligus; berhenti begitu responden menjawab.

async fn pengingat_survei(db: &PgPool, sekarang: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    use crate::modules::outcome::survei::{STATUS_SURVEI, STATUS_TRACER};
    let survei: Vec<String> = STATUS_SURVEI.iter().map(|s| s.to_string()).collect();
    let tracer: Vec<String> = STATUS_TRACER.iter().map(|s| s.to_string()).collect();
    let r = sqlx::query!(
        r#"WITH sasaran AS (
             SELECT i.id AS instrumen_id, b.id AS berkas_id, ms.pengguna_id AS pengguna_id,
                    greatest(i.dibuka_pada, b.status_sejak) AS mulai, i.judul
             FROM instrumen_survei i
             JOIN berkas_immersion b ON b.periode_id = i.periode_id
             JOIN mahasiswa_siakad ms ON ms.id = b.mahasiswa_id
             WHERE i.dibuka_pada IS NOT NULL AND ms.pengguna_id IS NOT NULL
               AND ((i.jenis = 'mahasiswa' AND b.status::text = ANY($1))
                    OR (i.jenis = 'tracer' AND b.status::text = ANY($2)))
             UNION ALL
             SELECT i.id, b.id, pp.pengguna_id, greatest(i.dibuka_pada, b.status_sejak), i.judul
             FROM instrumen_survei i
             JOIN berkas_immersion b ON b.periode_id = i.periode_id
             JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
             JOIN lowongan l ON l.id = pe.lowongan_id
             JOIN peran_pengguna pp ON pp.peran = 'pic_mitra' AND pp.mitra_id = l.mitra_id
                  AND pp.berlaku_mulai <= $3 AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > $3)
             WHERE i.jenis = 'mitra' AND i.dibuka_pada IS NOT NULL AND b.status::text = ANY($1)
           )
           INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan, kunci_dedup)
           SELECT 'survei', s.berkas_id, s.pengguna_id,
                  CASE n.hari
                    WHEN 0 THEN 'Anda diundang mengisi "' || s.judul || '". Pengisian hanya beberapa menit; batas waktunya 14 hari.'
                    WHEN 7 THEN 'Pengingat: "' || s.judul || '" belum Anda isi. Sisa waktu sekitar 7 hari.'
                    ELSE 'Pengingat terakhir: "' || s.judul || '" belum Anda isi. Sisa waktu sekitar 2 hari.'
                  END,
                  '/modul/outcome',
                  'survei:' || s.instrumen_id::text || ':' || s.berkas_id::text || ':' || s.pengguna_id::text || ':' || n.hari::text
           FROM sasaran s
           CROSS JOIN (VALUES (0), (7), (12)) AS n(hari)
           WHERE $3 >= s.mulai + n.hari * interval '1 day'
             AND $3 < s.mulai + interval '14 days'
             AND NOT EXISTS (SELECT 1 FROM (VALUES (0), (7), (12)) AS m(hari)
                              WHERE m.hari > n.hari AND $3 >= s.mulai + m.hari * interval '1 day')
             AND NOT EXISTS (SELECT 1 FROM jawaban_survei j
                              WHERE j.instrumen_id = s.instrumen_id AND j.berkas_id = s.berkas_id)
           ON CONFLICT (kunci_dedup) DO NOTHING"#,
        &survei,
        &tracer,
        sekarang
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

// ---------------------------------------------------------------------------------------------------------------
// 1. Pengingat logbook

async fn pengingat_logbook(db: &PgPool, sekarang: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let Some(senin) = senin_minggu_lalu(sekarang) else {
        return Ok(0);
    };
    let pesan = format!(
        "Logbook minggu {} belum diajukan. Batas akhir hari ini pukul 23.59 WIB; isi dan ajukan sekarang agar tidak tercatat terlambat.",
        tanggal_indonesia(senin)
    );
    let r = sqlx::query!(
        "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan, kunci_dedup)
         SELECT 'pengingat_logbook', b.id, m.pengguna_id, $2, '/modul/pelaksanaan',
                'pengingat_logbook:' || b.id::text || ':' || $1::date::text
         FROM berkas_immersion b
         JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
         JOIN penempatan pe ON pe.berkas_id = b.id AND pe.status = 'aktif'
         WHERE b.status IN ('berjalan', 'intervensi') AND m.pengguna_id IS NOT NULL
           AND pe.tanggal_mulai <= $1::date + 6
           AND (pe.tanggal_selesai IS NULL OR pe.tanggal_selesai >= $1::date)
           AND NOT EXISTS (SELECT 1 FROM logbook l
                            WHERE l.penempatan_id = pe.id AND l.minggu_mulai = $1::date AND l.status <> 'draf')
         ON CONFLICT (kunci_dedup) DO NOTHING",
        senin,
        pesan
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

// ---------------------------------------------------------------------------------------------------------------
// 2. Eskalasi tugas pemeriksa

/// Mengembalikan (notifikasi ke PIC Mitra, notifikasi ke Kaprodi, kasus otomatis yang dibuat).
async fn eskalasi_tugas(db: &PgPool) -> Result<(u64, u64, u64), sqlx::Error> {
    let baris = sqlx::query!(
        r#"SELECT t.jenis AS "jenis!", t.id AS "id!", t.berkas_id AS "berkas_id!", t.giliran_mentor AS "giliran_mentor!",
                  t.judul AS "judul!", m.nama AS mahasiswa,
                  FLOOR(EXTRACT(EPOCH FROM (now() - t.status_sejak)) / 86400)::int AS "umur_hari!",
                  EXTRACT(EPOCH FROM t.status_sejak)::bigint AS "epoch!"
           FROM (
               SELECT 'logbook'::text AS jenis, l.id, l.berkas_id, (l.status = 'diajukan') AS giliran_mentor,
                      ('Logbook minggu ' || to_char(l.minggu_mulai, 'YYYY-MM-DD'))::text AS judul, l.status_sejak
               FROM logbook l WHERE l.status IN ('diajukan', 'dikonfirmasi_mentor')
               UNION ALL
               SELECT 'laporan'::text, r.id, r.berkas_id, (r.status = 'diunggah'),
                      ('Laporan ' || r.jenis || ' ' || r.nomor::text)::text, r.status_sejak
               FROM laporan r WHERE r.status IN ('diunggah', 'diperiksa_mentor')
           ) t
           JOIN berkas_immersion b ON b.id = t.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE b.status IN ('berjalan', 'intervensi') AND t.status_sejak <= now() - make_interval(days => $1)
           ORDER BY t.status_sejak"#,
        ESKALASI_PIC_HARI
    )
    .fetch_all(db)
    .await?;

    let (mut pic, mut kaprodi, mut kasus) = (0, 0, 0);
    for t in baris {
        let pemeriksa = if t.giliran_mentor {
            "Mentor"
        } else {
            "Dosen Pembimbing"
        };
        let kunci = format!("{}:{}:{}", t.jenis, t.id, t.epoch);
        let pesan = format!(
            "{} milik {} sudah menunggu {pemeriksa} selama {} hari (tenggat 7 hari). Mohon bantu menindaklanjuti agar mahasiswa tidak tertahan.",
            t.judul, t.mahasiswa, t.umur_hari
        );
        let peran = if t.giliran_mentor {
            "pic_mitra"
        } else {
            "kaprodi"
        };
        let r = sqlx::query!(
            "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan, kunci_dedup)
             VALUES ('eskalasi_tenggat', $1, $2::text::peran, $3, '/modul/pelaksanaan', $4) ON CONFLICT (kunci_dedup) DO NOTHING",
            t.berkas_id,
            peran,
            pesan,
            format!("eskalasi:{kunci}")
        )
        .execute(db)
        .await?;
        if r.rows_affected() > 0 {
            if t.giliran_mentor {
                pic += 1;
            } else {
                kaprodi += 1;
            }
        }

        if t.umur_hari >= KASUS_BIRO_HARI {
            let jenis = if t.giliran_mentor {
                "mitra"
            } else {
                "akademik"
            };
            let judul: String = format!("{} tertunda {} hari", t.judul, t.umur_hari)
                .chars()
                .take(120)
                .collect();
            let uraian = format!(
                "Tugas pemeriksaan {} milik {} belum diselesaikan {pemeriksa} setelah {} hari (tenggat 7 hari). Kasus ini dibuka otomatis oleh sistem; Staf Biro menetapkan penanggung jawabnya saat triase.",
                t.judul, t.mahasiswa, t.umur_hari
            );
            let mut tx = db.begin().await?;
            let id = sqlx::query_scalar!(
                "INSERT INTO kasus (berkas_id, jenis, judul, uraian, kunci_otomatis)
                 VALUES ($1, $2::text::jenis_kasus, $3, $4, $5) ON CONFLICT DO NOTHING RETURNING id",
                t.berkas_id,
                jenis,
                judul,
                uraian,
                format!("kasus:{kunci}")
            )
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(id) = id {
                catat_riwayat(
                    &mut tx,
                    CatatRiwayat {
                        entitas: "kasus",
                        id,
                        dari: None,
                        ke: "dibuka",
                        aksi: "buka",
                        pelaku: None,
                        peran: None,
                        alasan: Some(
                            "Dibuka otomatis: tugas pemeriksa tertunggak lebih dari 14 hari.",
                        ),
                    },
                )
                .await?;
                audit::catat(
                    &mut tx,
                    &konteks_job("kasus-otomatis"),
                    Entri {
                        aksi: "buka_kasus_otomatis",
                        entitas: "kasus",
                        entitas_id: Some(id),
                        peran: None,
                        nilai_lama: None,
                        nilai_baru: Some(
                            json!({ "status": "dibuka", "jenis": jenis, "berkas_id": t.berkas_id }),
                        ),
                        alasan: Some("Tugas pemeriksa tertunggak lebih dari 14 hari."),
                    },
                )
                .await?;
                sqlx::query!(
                    "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan, kunci_dedup)
                     VALUES ('kasus_dibuka', $1, 'staf_biro_immersion', $2, $3, $4) ON CONFLICT (kunci_dedup) DO NOTHING",
                    t.berkas_id,
                    format!("Kasus otomatis menunggu triase: {judul}. Tetapkan jenis dan penanggung jawabnya dalam 2 hari kerja."),
                    format!("/modul/monitoring/kasus/{id}"),
                    format!("kasus_dibuka:{id}")
                )
                .execute(&mut *tx)
                .await?;
                kasus += 1;
            }
            tx.commit().await?;
        }
    }
    Ok((pic, kaprodi, kasus))
}

// ---------------------------------------------------------------------------------------------------------------
// 3. Peringatan dini

/// Mengembalikan (peringatan baru dicatat, ditutup, dieskalasi ke Kepala Biro).
async fn peringatan_dini(db: &PgPool) -> Result<(u64, u64, u64), sqlx::Error> {
    let aktif = peringatan::hitung(db, None, true, Uuid::nil(), &[], 100_000).await?;
    let terbuka = sqlx::query!(
        r#"SELECT t.id, t.berkas_id, t.jenis, t.dieskalasi_pada IS NOT NULL AS "sudah_eskalasi!",
                  (t.sejak AT TIME ZONE 'Asia/Jakarta')::date AS "sejak_wib!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!",
                  m.nama AS mahasiswa, m.nim
           FROM peringatan_tercatat t
           JOIN berkas_immersion b ON b.id = t.berkas_id
           JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
           WHERE t.selesai_pada IS NULL"#
    )
    .fetch_all(db)
    .await?;

    let (mut baru, mut ditutup, mut eskalasi) = (0, 0, 0);

    for p in &aktif {
        let jenis = p.jenis.sebagai_str();
        if terbuka
            .iter()
            .any(|t| t.berkas_id == p.berkas_id && t.jenis == jenis)
        {
            continue;
        }
        let mut tx = db.begin().await?;
        let id = sqlx::query_scalar!(
            "INSERT INTO peringatan_tercatat (berkas_id, jenis) VALUES ($1, $2) ON CONFLICT DO NOTHING RETURNING id",
            p.berkas_id,
            jenis
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = id {
            let pesan = format!(
                "Peringatan dini untuk {} ({}): {}",
                p.mahasiswa, p.nim, p.keterangan
            );
            sqlx::query!(
                "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan, kunci_dedup)
                 VALUES ('peringatan_dini', $1, 'staf_biro_immersion', $2, '/modul/monitoring/peringatan', $3) ON CONFLICT (kunci_dedup) DO NOTHING",
                p.berkas_id,
                pesan,
                format!("peringatan_dini:{id}:staf")
            )
            .execute(&mut *tx)
            .await?;
            // Dosen Pembimbing berkas (bila sudah ditunjuk) diberi tahu sebagai orang, bukan sebagai peran.
            sqlx::query!(
                "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_pengguna_id, pesan, tautan, kunci_dedup)
                 SELECT 'peringatan_dini', b.id, d.pengguna_id, $2, '/modul/monitoring/peringatan', $3
                 FROM berkas_immersion b
                 JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id
                 JOIN dosen d ON d.id = b.dosen_pembimbing_id AND pembimbing_aktif(d.id, m.prodi_id)
                 WHERE b.id = $1 AND d.pengguna_id IS NOT NULL ON CONFLICT (kunci_dedup) DO NOTHING",
                p.berkas_id,
                pesan,
                format!("peringatan_dini:{id}:dosen")
            )
            .execute(&mut *tx)
            .await?;
            baru += 1;
        }
        tx.commit().await?;
    }

    for t in &terbuka {
        let masih = aktif
            .iter()
            .any(|p| p.berkas_id == t.berkas_id && p.jenis.sebagai_str() == t.jenis);
        if !masih {
            let r = sqlx::query!(
                "UPDATE peringatan_tercatat SET selesai_pada = now() WHERE id = $1 AND selesai_pada IS NULL",
                t.id
            )
            .execute(db)
            .await?;
            ditutup += r.rows_affected();
            continue;
        }
        if !t.sudah_eskalasi
            && hari_kerja_sesudah(t.sejak_wib, t.hari_ini) >= TENGGAT_RESPONS_HARI_KERJA
        {
            let mut tx = db.begin().await?;
            // Penandaan atomik: hanya satu instance yang berhasil, jadi eskalasinya tepat sekali.
            let id = sqlx::query_scalar!(
                "UPDATE peringatan_tercatat SET dieskalasi_pada = now()
                 WHERE id = $1 AND dieskalasi_pada IS NULL AND selesai_pada IS NULL RETURNING id",
                t.id
            )
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(id) = id {
                let pesan = format!(
                    "Peringatan dini untuk {} ({}) belum membaik setelah {TENGGAT_RESPONS_HARI_KERJA} hari kerja: {}.",
                    t.mahasiswa,
                    t.nim,
                    aktif
                        .iter()
                        .find(|p| p.berkas_id == t.berkas_id && p.jenis.sebagai_str() == t.jenis)
                        .map_or(t.jenis.as_str(), |p| p.jenis.label())
                );
                sqlx::query!(
                    "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan, kunci_dedup)
                     VALUES ('peringatan_dini_eskalasi', $1, 'kepala_biro_immersion', $2, '/modul/monitoring/peringatan', $3)
                     ON CONFLICT (kunci_dedup) DO NOTHING",
                    t.berkas_id,
                    pesan,
                    format!("peringatan_eskalasi:{id}")
                )
                .execute(&mut *tx)
                .await?;
                eskalasi += 1;
            }
            tx.commit().await?;
        }
    }
    Ok((baru, ditutup, eskalasi))
}

// ---------------------------------------------------------------------------------------------------------------
// 4. Kasus tanpa respons

async fn kasus_tanpa_respons(db: &PgPool) -> Result<u64, sqlx::Error> {
    let kandidat = sqlx::query!(
        r#"SELECT id, (status_sejak AT TIME ZONE 'Asia/Jakarta')::date AS "sejak!",
                  (now() AT TIME ZONE 'Asia/Jakarta')::date AS "hari_ini!"
           FROM kasus WHERE status IN ('dibuka', 'ditriase') AND tingkat = 1"#
    )
    .fetch_all(db)
    .await?;
    let mut jumlah = 0;
    for k in kandidat {
        if hari_kerja_sesudah(k.sejak, k.hari_ini) < TENGGAT_RESPONS_HARI_KERJA {
            continue;
        }
        let mut tx = db.begin().await?;
        // Dikunci dan diperiksa ulang: kasus yang baru saja ditangani atau dieskalasi pihak lain dilewati.
        let Some(c) = sqlx::query!(
            r#"SELECT berkas_id, judul, status::text AS "status!" FROM kasus
               WHERE id = $1 AND tingkat = 1 AND status IN ('dibuka', 'ditriase')
               FOR UPDATE SKIP LOCKED"#,
            k.id
        )
        .fetch_optional(&mut *tx)
        .await?
        else {
            continue;
        };
        sqlx::query!("UPDATE kasus SET tingkat = 2 WHERE id = $1", k.id)
            .execute(&mut *tx)
            .await?;
        let alasan = format!(
            "Belum ada respons dalam {TENGGAT_RESPONS_HARI_KERJA} hari kerja; dinaikkan otomatis ke tingkat 2."
        );
        catat_riwayat(
            &mut tx,
            CatatRiwayat {
                entitas: "kasus",
                id: k.id,
                dari: Some(&c.status),
                ke: &c.status,
                aksi: "eskalasi",
                pelaku: None,
                peran: None,
                alasan: Some(&alasan),
            },
        )
        .await?;
        audit::catat(
            &mut tx,
            &konteks_job("eskalasi-kasus"),
            Entri {
                aksi: "eskalasi_kasus",
                entitas: "kasus",
                entitas_id: Some(k.id),
                peran: None,
                nilai_lama: Some(json!({ "tingkat": 1 })),
                nilai_baru: Some(json!({ "tingkat": 2 })),
                alasan: Some(&alasan),
            },
        )
        .await?;
        sqlx::query!(
            "INSERT INTO antrean_notifikasi (jenis, berkas_id, penerima_peran, pesan, tautan, kunci_dedup)
             VALUES ('kasus_eskalasi', $1, 'kepala_biro_immersion', $2, $3, $4) ON CONFLICT (kunci_dedup) DO NOTHING",
            c.berkas_id,
            format!("Kasus \"{}\" belum direspons dalam {TENGGAT_RESPONS_HARI_KERJA} hari kerja dan dinaikkan ke tingkat 2.", c.judul),
            format!("/modul/monitoring/kasus/{}", k.id),
            format!("kasus_eskalasi:{}", k.id)
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        jumlah += 1;
    }
    Ok(jumlah)
}

/// Menjalankan semua pembangkit tiap `jeda`. Waktu diambil dari basis data (server), tidak dari klien atau jam lokal.
pub fn jalankan_berkala(db: PgPool, jeda: Duration) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(jeda);
        loop {
            tick.tick().await;
            let sekarang = match sqlx::query_scalar!(r#"SELECT now() AS "t!""#)
                .fetch_one(&db)
                .await
            {
                Ok(t) => t,
                Err(e) => {
                    tracing::error!(error = %e, "pembangkit pengingat tidak dapat membaca waktu server");
                    continue;
                }
            };
            match jalankan_semua(&db, sekarang).await {
                Ok(h) if h != HasilPembangkit::default() => {
                    tracing::info!(?h, "putaran pembangkit pengingat");
                }
                Ok(_) => {}
                Err(_) => {}
            }
        }
    });
}

#[cfg(test)]
mod tes {
    use super::*;
    use chrono::TimeZone;

    /// Waktu WIB (UTC+7) pada tanggal Nov 2026 sebagai instan UTC.
    fn wib(hari: u32, jam: u32, menit: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, hari, jam, menit, 0).unwrap() - Selang::hours(7)
    }

    #[test]
    fn pengingat_hanya_senin_mulai_pukul_dua_belas_wib() {
        // 16 Nov 2026 adalah Senin.
        assert_eq!(senin_minggu_lalu(wib(16, 11, 59)), None);
        assert_eq!(
            senin_minggu_lalu(wib(16, 12, 0)),
            NaiveDate::from_ymd_opt(2026, 11, 9)
        );
        assert_eq!(
            senin_minggu_lalu(wib(16, 23, 59)),
            NaiveDate::from_ymd_opt(2026, 11, 9)
        );
        // Selasa sampai Minggu tidak mengejar.
        for hari in 17..=22 {
            assert_eq!(senin_minggu_lalu(wib(hari, 13, 0)), None, "hari {hari}");
        }
        // Senin berikutnya kembali, dengan minggu lalu yang baru.
        assert_eq!(
            senin_minggu_lalu(wib(23, 12, 0)),
            NaiveDate::from_ymd_opt(2026, 11, 16)
        );
    }

    #[test]
    fn hari_senin_dinilai_menurut_waktu_wib_bukan_utc() {
        // Senin 00.30 WIB masih Minggu 17.30 UTC: bukan jam pengingat. Senin 12.00 WIB = Senin 05.00 UTC.
        assert_eq!(senin_minggu_lalu(wib(16, 0, 30)), None);
        let utc = Utc.with_ymd_and_hms(2026, 11, 16, 5, 0, 0).unwrap();
        assert_eq!(senin_minggu_lalu(utc), NaiveDate::from_ymd_opt(2026, 11, 9));
        let belum = Utc.with_ymd_and_hms(2026, 11, 16, 4, 59, 0).unwrap();
        assert_eq!(senin_minggu_lalu(belum), None);
    }

    #[test]
    fn tenggat_respons_dua_hari_kerja_melewati_akhir_pekan() {
        let tgl = |d| NaiveDate::from_ymd_opt(2026, 11, d).unwrap();
        // Jumat 13 Nov: Senin 16 Nov baru 1 hari kerja, Selasa 17 Nov 2 hari kerja.
        assert_eq!(hari_kerja_sesudah(tgl(13), tgl(16)), 1);
        assert!(hari_kerja_sesudah(tgl(13), tgl(17)) >= TENGGAT_RESPONS_HARI_KERJA);
        // Senin ke Selasa: baru 1 hari kerja.
        assert!(hari_kerja_sesudah(tgl(16), tgl(17)) < TENGGAT_RESPONS_HARI_KERJA);
        assert!(hari_kerja_sesudah(tgl(16), tgl(18)) >= TENGGAT_RESPONS_HARI_KERJA);
    }
}
