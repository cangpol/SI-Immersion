-- Data dummy tambahan UNTUK PENGEMBANGAN LOKAL SAJA. Jangan dijalankan di produksi atau database e2e.
-- Jalankan SETELAH dev.sql, sebagai immersion_migrator:
--   psql "$MIGRATOR_DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/seeds/dev_dummy.sql
-- Isi: aturan dan program untuk 4 skema, 4 mitra tambahan (dengan PKS), lowongan terbit, dan 15 mahasiswa tambahan.
-- Berkas, penempatan, logbook, dan nilai TIDAK dibuat di sini: statusnya hanya boleh berubah lewat aplikasi
-- (workflow::jalankan_aksi), jadi buat lewat login pengembangan (mhs1..mhs20) agar riwayat_status ikut tercatat.
BEGIN;

-- Aturan skema + program untuk periode contoh (Internship/Co-op diberi syarat yang sama dengan e2e).
INSERT INTO aturan_skema (skema_id, periode_id, syarat_eligibilitas, dokumen_wajib)
SELECT s.id, p.id,
       CASE s.jenis
           WHEN 'internship_coop'     THEN '{"ipk_minimum": 3.0, "sks_lulus_minimum": 80, "semester_minimum": 5}'::jsonb
           WHEN 'research_outreach'   THEN '{"ipk_minimum": 3.2, "sks_lulus_minimum": 80, "semester_minimum": 5}'::jsonb
           WHEN 'entrepreneurship'    THEN '{"ipk_minimum": 2.75, "sks_lulus_minimum": 80, "semester_minimum": 5}'::jsonb
           ELSE                            '{"ipk_minimum": 2.75, "sks_lulus_minimum": 80, "semester_minimum": 5}'::jsonb
       END,
       CASE s.jenis
           WHEN 'internship_coop'   THEN '["cv", "portofolio"]'::jsonb
           WHEN 'research_outreach' THEN '["cv", "proposal"]'::jsonb
           WHEN 'entrepreneurship'  THEN '["cv", "rencana_bisnis"]'::jsonb
           ELSE                          '["cv"]'::jsonb
       END
FROM skema s, periode p
WHERE p.nama = 'Immersion Contoh 1';

INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status)
SELECT a.periode_id, a.skema_id, a.id,
       CASE s.jenis WHEN 'internship_coop' THEN 30 WHEN 'research_outreach' THEN 15 WHEN 'entrepreneurship' THEN 10 ELSE 20 END,
       'dibuka'
FROM aturan_skema a JOIN skema s ON s.id = a.skema_id;

-- Mitra tambahan + PKS berlaku
INSERT INTO mitra (nama, jenis, status, alamat, latitude, longitude, kontak_nama, kontak_email) VALUES
    ('PT Contoh Kreatif Digital',    'industri',      'aktif', 'Jl. Contoh No. 3, Yogyakarta', -7.795600, 110.369500, 'Admin Contoh C', 'admin@mitra-c.contoh.test'),
    ('Yayasan Contoh Peduli Desa',   'desa','aktif', 'Jl. Contoh No. 4, Klaten',     -7.705900, 110.606000, 'Admin Contoh D', 'admin@mitra-d.contoh.test'),
    ('CV Contoh Rintisan Mandiri',   'inkubator',     'aktif', 'Jl. Contoh No. 5, Semarang',   -6.966700, 110.416700, 'Admin Contoh E', 'admin@mitra-e.contoh.test'),
    ('Balai Contoh Inovasi Daerah',  'lembaga_riset', 'aktif', 'Jl. Contoh No. 6, Boyolali',   -7.531800, 110.596900, 'Admin Contoh F', 'admin@mitra-f.contoh.test');

INSERT INTO pks (mitra_id, nomor, ruang_lingkup, tanggal_mulai, tanggal_berakhir, status)
SELECT id, 'PKS/CONTOH/' || (2 + row_number() OVER (ORDER BY nama)), 'Program Immersion',
       DATE '2026-01-01', DATE '2030-12-31', 'berlaku'
FROM mitra
WHERE kontak_email IN ('admin@mitra-c.contoh.test', 'admin@mitra-d.contoh.test',
                       'admin@mitra-e.contoh.test', 'admin@mitra-f.contoh.test');

-- Lowongan terbit (mentor hanya ada untuk mitra A; mitra lain tanpa akun mentor)
INSERT INTO lowongan (mitra_id, program_id, judul, deskripsi, kompetensi, kuota, lokasi, mentor_id, status)
SELECT m.id, pg.id, v.judul, v.deskripsi, v.kompetensi, v.kuota, v.lokasi,
       CASE WHEN m.kontak_email = 'admin@mitra-a.contoh.test'
            THEN (SELECT id FROM pengguna WHERE email = 'mentor@mitra-a.contoh.test') END,
       'dipublikasikan'
FROM (VALUES
    ('admin@mitra-a.contoh.test', 'internship_coop',   'Analis Data Junior',        'Menganalisis data penjualan dan membuat dasbor.',          'Python, SQL, visualisasi data',       2, 'Jakarta Selatan'),
    ('admin@mitra-a.contoh.test', 'internship_coop',   'Pengembang Web',            'Membangun fitur aplikasi web internal.',                   'TypeScript, React, basis data',       1, 'Bandung'),
    ('admin@mitra-c.contoh.test', 'internship_coop',   'Desainer UI/UX',            'Merancang antarmuka aplikasi seluler dan web klien.',      'Figma, riset pengguna, prototipe',    2, 'Yogyakarta'),
    ('admin@mitra-c.contoh.test', 'internship_coop',   'Pemasar Digital',           'Mengelola kampanye media sosial dan analitik.',            'Media sosial, penulisan, analitik',   2, 'Yogyakarta'),
    ('admin@mitra-b.contoh.test', 'research_outreach', 'Asisten Peneliti',          'Membantu pengumpulan dan analisis data penelitian lapangan.','Metodologi penelitian, statistik',    2, 'Surakarta'),
    ('admin@mitra-d.contoh.test', 'research_outreach', 'Fasilitator Pengabdian Desa','Mendampingi program literasi digital dan UMKM desa.',      'Komunikasi, pelatihan, pendampingan', 3, 'Klaten'),
    ('admin@mitra-e.contoh.test', 'entrepreneurship',  'Pendamping Rintisan Usaha', 'Mengembangkan model bisnis dan validasi pasar bersama tim rintisan.','Model bisnis, keuangan dasar',  2, 'Semarang'),
    ('admin@mitra-f.contoh.test', 'learning_experience','Staf Magang Inovasi Daerah','Mendukung dokumentasi dan analisis program inovasi daerah.', 'Penulisan, analisis kebijakan',      2, 'Boyolali')
) AS v(email_mitra, jenis_skema, judul, deskripsi, kompetensi, kuota, lokasi)
JOIN mitra m ON m.kontak_email = v.email_mitra
JOIN skema s ON s.jenis::text = v.jenis_skema
JOIN program pg ON pg.skema_id = s.id;

-- 15 akun mahasiswa tambahan (mhs6 dipakai e2e; mulai dari mhs7 supaya tidak bentrok bila e2e dijalankan di DB yang sama)
INSERT INTO pengguna (tipe, nama, email, sso_subjek, email_terverifikasi_pada)
SELECT 'kampus', 'Mahasiswa Contoh ' || n, 'mhs' || n || '@contoh.upitra.test', 'sso-mhs' || n, now()
FROM generate_series(7, 21) AS n;

INSERT INTO peran_pengguna (pengguna_id, peran)
SELECT id, 'mahasiswa'::peran FROM pengguna
WHERE email ~ '^mhs(7|8|9|1[0-9]|2[01])@contoh\.upitra\.test$';

-- Cermin SIAKAD: variasi IPK/SKS/semester, campuran TI dan MJ. Beberapa sengaja di bawah syarat untuk uji penolakan.
INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, pengguna_id)
SELECT 'MHS-C-' || lpad(n::text, 4, '0'), p.nama, pr.id,
       CASE WHEN n % 5 = 0 THEN 7 ELSE 5 + (n % 2) END,
       (ARRAY[3.85, 3.62, 3.48, 3.30, 3.15, 3.05, 2.90, 2.70, 3.72, 3.55, 3.20, 3.40, 2.85, 3.68, 3.25])[n - 6],
       (ARRAY[110, 96, 90, 88, 84, 82, 85, 78, 100, 92, 86, 94, 80, 104, 87])[n - 6],
       true, p.id
FROM generate_series(7, 21) AS n
JOIN pengguna p ON p.email = 'mhs' || n || '@contoh.upitra.test'
JOIN prodi pr ON pr.kode = CASE WHEN n % 2 = 0 THEN 'TI' ELSE 'MJ' END;

COMMIT;
