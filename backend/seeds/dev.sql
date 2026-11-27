-- Data contoh UNTUK PENGEMBANGAN LOKAL SAJA. Jangan dijalankan di produksi.
-- Jalankan sebagai immersion_migrator setelah `sqlx migrate run`:
--   psql "$MIGRATOR_DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/seeds/dev.sql
-- Akun contoh tanpa kata sandi: akun kampus masuk lewat SSO, akun mitra lewat undangan + OTP.
-- (Empat skema sudah ada dari migrasi karena merupakan master data tetap.)

BEGIN;

INSERT INTO prodi (kode, nama, fakultas) VALUES
    ('TI', 'Teknik Informatika', 'Fakultas Sains dan Teknologi'),
    ('MJ', 'Manajemen',          'Fakultas Ekonomi dan Bisnis');

INSERT INTO periode (nama, tanggal_buka, tanggal_tutup, status)
VALUES ('Immersion Contoh 1', DATE '2027-01-11', DATE '2028-01-07', 'direncanakan');

INSERT INTO mitra (nama, jenis, status, alamat, latitude, longitude, kontak_nama, kontak_email) VALUES
    ('PT Contoh Teknologi Nusantara', 'industri',      'aktif', 'Jl. Contoh No. 1, Surakarta', -7.566600, 110.816700, 'Admin Contoh A', 'admin@mitra-a.contoh.test'),
    ('Lembaga Riset Contoh Solo',     'lembaga_riset', 'aktif', 'Jl. Contoh No. 2, Surakarta', -7.557400, 110.831500, 'Admin Contoh B', 'admin@mitra-b.contoh.test');

INSERT INTO pks (mitra_id, nomor, ruang_lingkup, tanggal_mulai, tanggal_berakhir, status)
SELECT id, 'PKS/CONTOH/' || row_number() OVER (ORDER BY nama), 'Program Immersion',
       DATE '2026-01-01', DATE '2030-12-31', 'berlaku'
FROM mitra;

-- Satu akun per peran (16) + 6 akun mahasiswa tambahan = 22 akun. mhs22 dan mhs23 menguji syarat 80 SKS lulus
-- (nomor 6 sampai 21 dipakai seed e2e_m5.sql dan dev_dummy.sql).
INSERT INTO pengguna (tipe, nama, email, sso_subjek, email_terverifikasi_pada) VALUES
    ('kampus', 'Dosen Pembimbing Contoh',     'dosen@contoh.upitra.test',        'sso-dosen',        now()),
    ('kampus', 'Kaprodi TI Contoh',           'kaprodi@contoh.upitra.test',      'sso-kaprodi',      now()),
    ('kampus', 'Dekan Contoh',                'dekan@contoh.upitra.test',        'sso-dekan',        now()),
    ('mitra',  'PIC Mitra Contoh',            'pic@mitra-a.contoh.test',         NULL,               now()),
    ('mitra',  'Mentor Mitra Contoh',         'mentor@mitra-a.contoh.test',      NULL,               now()),
    ('kampus', 'Staf Biro Immersion Contoh',  'staf.biro@contoh.upitra.test',    'sso-staf-biro',    now()),
    ('kampus', 'Kepala Biro Immersion Contoh','kepala.biro@contoh.upitra.test',  'sso-kepala-biro',  now()),
    ('kampus', 'Biro Kerja Sama Contoh',      'bks@contoh.upitra.test',          'sso-bks',          now()),
    ('kampus', 'WR Akademik Contoh',          'wr@contoh.upitra.test',           'sso-wr',           now()),
    ('kampus', 'Rektor Contoh',               'rektor@contoh.upitra.test',       'sso-rektor',       now()),
    ('kampus', 'BAA Contoh',                  'baa@contoh.upitra.test',          'sso-baa',          now()),
    ('kampus', 'Biro Keuangan Contoh',        'keuangan@contoh.upitra.test',     'sso-keuangan',     now()),
    ('kampus', 'Biro Kemahasiswaan Contoh',   'kemahasiswaan@contoh.upitra.test','sso-kemahasiswaan',now()),
    ('kampus', 'LPM Contoh',                  'lpm@contoh.upitra.test',          'sso-lpm',          now()),
    ('kampus', 'Biro IT Contoh',              'it@contoh.upitra.test',           'sso-it',           now()),
    ('kampus', 'Mahasiswa Contoh 1',          'mhs1@contoh.upitra.test',         'sso-mhs1',         now()),
    ('kampus', 'Mahasiswa Contoh 2',          'mhs2@contoh.upitra.test',         'sso-mhs2',         now()),
    ('kampus', 'Mahasiswa Contoh 3',          'mhs3@contoh.upitra.test',         'sso-mhs3',         now()),
    ('kampus', 'Mahasiswa Contoh 4',          'mhs4@contoh.upitra.test',         'sso-mhs4',         now()),
    ('kampus', 'Mahasiswa Contoh 5',          'mhs5@contoh.upitra.test',         'sso-mhs5',         now()),
    ('kampus', 'Mahasiswa Contoh 22',         'mhs22@contoh.upitra.test',        'sso-mhs22',        now()),
    ('kampus', 'Mahasiswa Contoh 23',         'mhs23@contoh.upitra.test',        'sso-mhs23',        now());

-- Peran + cakupan
INSERT INTO peran_pengguna (pengguna_id, peran, prodi_id, fakultas, mitra_id)
SELECT p.id, v.peran::peran,
       CASE WHEN v.cakupan = 'prodi_ti'  THEN (SELECT id FROM prodi WHERE kode = 'TI') END,
       CASE WHEN v.cakupan = 'fak_sains' THEN 'Fakultas Sains dan Teknologi' END,
       CASE WHEN v.cakupan = 'mitra_a'   THEN (SELECT id FROM mitra WHERE nama LIKE 'PT Contoh%') END
FROM (VALUES
    ('dosen@contoh.upitra.test',         'dosen_pembimbing',      'prodi_ti'),
    ('kaprodi@contoh.upitra.test',       'kaprodi',               'prodi_ti'),
    ('dekan@contoh.upitra.test',         'dekan',                 'fak_sains'),
    ('pic@mitra-a.contoh.test',          'pic_mitra',             'mitra_a'),
    ('mentor@mitra-a.contoh.test',       'mentor_mitra',          'mitra_a'),
    ('staf.biro@contoh.upitra.test',     'staf_biro_immersion',   NULL),
    ('kepala.biro@contoh.upitra.test',   'kepala_biro_immersion', NULL),
    ('bks@contoh.upitra.test',           'biro_kerja_sama',       NULL),
    ('wr@contoh.upitra.test',            'wr_akademik',           NULL),
    ('rektor@contoh.upitra.test',        'rektor',                NULL),
    ('baa@contoh.upitra.test',           'baa',                   NULL),
    ('keuangan@contoh.upitra.test',      'biro_keuangan',         NULL),
    ('kemahasiswaan@contoh.upitra.test', 'biro_kemahasiswaan',    NULL),
    ('lpm@contoh.upitra.test',           'lpm',                   NULL),
    ('it@contoh.upitra.test',            'biro_it',               NULL),
    ('mhs1@contoh.upitra.test',          'mahasiswa',             NULL),
    ('mhs2@contoh.upitra.test',          'mahasiswa',             NULL),
    ('mhs3@contoh.upitra.test',          'mahasiswa',             NULL),
    ('mhs4@contoh.upitra.test',          'mahasiswa',             NULL),
    ('mhs5@contoh.upitra.test',          'mahasiswa',             NULL),
    ('mhs22@contoh.upitra.test',         'mahasiswa',             NULL),
    ('mhs23@contoh.upitra.test',         'mahasiswa',             NULL)
) AS v(email, peran, cakupan)
JOIN pengguna p ON p.email = v.email;

INSERT INTO dosen (nidn, nama, prodi_id, pengguna_id)
SELECT '0000000001', 'Dosen Pembimbing Contoh', (SELECT id FROM prodi WHERE kode = 'TI'), id
FROM pengguna WHERE email = 'dosen@contoh.upitra.test';

-- Cermin SIAKAD: 7 mahasiswa (5 TI, 2 MJ), terhubung ke akun mahasiswa. mhs22: 79 SKS (kurang satu dari syarat);
-- mhs23: tepat 80 SKS.
INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
SELECT v.nim, p.nama, pr.id, v.semester, v.ipk, v.sks_lulus, true, p.id
FROM (VALUES
    ('MHS-C-0001', 'mhs1@contoh.upitra.test', 'TI', 5, 3.75, 90),
    ('MHS-C-0002', 'mhs2@contoh.upitra.test', 'TI', 5, 3.40, 88),
    ('MHS-C-0003', 'mhs3@contoh.upitra.test', 'TI', 5, 2.95, 84),
    ('MHS-C-0004', 'mhs4@contoh.upitra.test', 'MJ', 5, 3.60, 92),
    ('MHS-C-0005', 'mhs5@contoh.upitra.test', 'MJ', 5, 3.10, 86),
    ('MHS-C-0022', 'mhs22@contoh.upitra.test', 'TI', 5, 3.50, 79),
    ('MHS-C-0023', 'mhs23@contoh.upitra.test', 'TI', 5, 3.50, 80)
) AS v(nim, email, kode_prodi, semester, ipk, sks_lulus)
JOIN pengguna p ON p.email = v.email
JOIN prodi pr ON pr.kode = v.kode_prodi;

COMMIT;
