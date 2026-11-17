-- Tambahan seed KHUSUS tes ujung ke ujung M5 (frontend/e2e/04-*). Dijalankan SETELAH dev.sql dan e2e.sql pada database
-- sekali pakai `immersion_e2e`; jangan dipakai di database lain.
--
-- Jalur produksi eligible -> matching baru ada setelah modul Gate (Prompt 10). Sampai saat itu satu-satunya cara
-- menyiapkan berkas berstatus `matching` adalah menulisnya langsung di sini, sebagai pengganti Gate. Semua langkah
-- sesudahnya (preferensi, shortlist, keputusan mitra, CPL, penetapan, tanda tangan LA) dijalankan tes lewat antarmuka.
-- Akun tambahan: Mahasiswa Contoh 6 (TI) dan Kaprodi MJ (untuk uji di luar cakupan). Akun mhs1 sampai mhs5 tidak dipakai
-- di sini supaya spek 01 sampai 03 tidak terganggu.
BEGIN;

INSERT INTO pengguna (tipe, nama, email, sso_subjek, email_terverifikasi_pada) VALUES
    ('kampus', 'Mahasiswa Contoh 6', 'mhs6@contoh.upitra.test',        'sso-mhs6',       now()),
    ('kampus', 'Kaprodi MJ Contoh',  'kaprodi.mj@contoh.upitra.test',   'sso-kaprodi-mj', now());

INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id)
SELECT p.id, v.peran::peran, (SELECT id FROM prodi WHERE kode = v.kode_prodi)
FROM (VALUES
    ('kaprodi.mj@contoh.upitra.test', 'kaprodi',   'MJ'),
    ('mhs6@contoh.upitra.test',       'mahasiswa', NULL)
) AS v(email, peran, kode_prodi)
JOIN pengguna p ON p.email = v.email;

INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
SELECT 'MHS-C-0006', p.nama, pr.id, 5, 3.55, 90, true, p.id
FROM pengguna p, prodi pr WHERE p.email = 'mhs6@contoh.upitra.test' AND pr.kode = 'TI';

UPDATE aturan_skema SET templat_la =
'LEARNING AGREEMENT
Yang bertanda tangan di bawah ini menyepakati penempatan Immersion:

Mahasiswa : {{nama_mahasiswa}} ({{nim}}), Program Studi {{prodi}}
Skema     : {{skema}} · {{periode}}
Mitra     : {{mitra}}
Posisi    : {{lowongan}} di {{lokasi}}
Mentor    : {{mentor}}
Masa      : {{tanggal_mulai}} s.d. {{tanggal_selesai}}

Capaian Pembelajaran Lulusan (CPL):
{{cpl}}

Mata kuliah yang dikonversi:
{{mata_kuliah}}';

INSERT INTO cpl (prodi_id, kode, deskripsi)
SELECT id, 'CPL-1', 'Mampu menerapkan analisis data dan pemrograman pada masalah nyata' FROM prodi WHERE kode = 'TI';

INSERT INTO pemetaan_sks (prodi_id, skema_id, kode_mk, nama_mk, sks, versi, disahkan_pada)
SELECT p.id, s.id, v.kode, v.nama, v.sks, 1, now()
FROM prodi p, skema s,
     (VALUES ('TI-401', 'Praktik Industri', 12), ('TI-402', 'Proyek Kolaboratif', 8)) AS v(kode, nama, sks)
WHERE p.kode = 'TI' AND s.jenis = 'internship_coop';
INSERT INTO pemetaan_sks_cpl (pemetaan_sks_id, cpl_id)
SELECT ps.id, c.id FROM pemetaan_sks ps JOIN cpl c ON c.prodi_id = ps.prodi_id;

-- Mitra A dan PKS-nya sudah aktif dari dev.sql. Dua lowongan dipublikasikan di program e2e.
INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, mentor_id, status)
SELECT pp.mitra_id, pg.id, v.judul, v.deskripsi, v.kompetensi, v.kuota, v.lokasi,
       (SELECT id FROM pengguna WHERE email = 'mentor@mitra-a.contoh.test'), 'dipublikasikan'
FROM (SELECT mitra_id FROM peran_pengguna WHERE peran = 'pic_mitra' LIMIT 1) pp, program pg,
     (VALUES ('Analis Data Junior', 'Menganalisis data penjualan dan membuat dasbor.', 'Python, SQL, visualisasi data', 2, 'Jakarta Selatan'),
             ('Pengembang Web', 'Membangun fitur aplikasi web internal.', 'TypeScript, React, basis data', 1, 'Bandung')) AS v(judul, deskripsi, kompetensi, kuota, lokasi);

-- Pengganti Gate: berkas Mahasiswa Contoh 6 langsung berstatus matching.
INSERT INTO berkas_immersion (mahasiswa_id, periode_id, program_id)
SELECT m.id, pg.periode_id, pg.id FROM mahasiswa_siakad m, program pg WHERE m.nim = 'MHS-C-0006';
INSERT INTO isian_berkas (berkas_id, isi)
SELECT b.id, '{"minat":"analisis data","motivasi":"Ingin menerapkan ilmu pada proyek nyata di industri."}'::jsonb
FROM berkas_immersion b JOIN mahasiswa_siakad m ON m.id = b.mahasiswa_id WHERE m.nim = 'MHS-C-0006';
UPDATE berkas_immersion b SET status = 'diajukan' FROM mahasiswa_siakad m WHERE b.mahasiswa_id = m.id AND m.nim = 'MHS-C-0006';
UPDATE berkas_immersion b SET status = 'terverifikasi' FROM mahasiswa_siakad m WHERE b.mahasiswa_id = m.id AND m.nim = 'MHS-C-0006';
UPDATE berkas_immersion b SET status = 'eligible' FROM mahasiswa_siakad m WHERE b.mahasiswa_id = m.id AND m.nim = 'MHS-C-0006';
UPDATE berkas_immersion b SET status = 'matching' FROM mahasiswa_siakad m WHERE b.mahasiswa_id = m.id AND m.nim = 'MHS-C-0006';

COMMIT;
