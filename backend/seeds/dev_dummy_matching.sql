-- Data acuan untuk Matching/Learning Agreement di database PENGEMBANGAN (templat LA, CPL, pemetaan SKS).
-- Jalankan sekali setelah dev.sql dan dev_dummy.sql, sebagai immersion_migrator. Jangan di produksi atau database e2e
-- (e2e_m5.sql sudah menyiapkan hal yang sama di sana). Status Berkas TIDAK diubah di sini; itu lewat API.
BEGIN;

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
SELECT id, v.kode, v.deskripsi FROM prodi,
  (VALUES ('CPL-1', 'Mampu menerapkan analisis data dan pemrograman pada masalah nyata'),
          ('CPL-2', 'Mampu bekerja sama dalam tim dan berkomunikasi secara profesional')) AS v(kode, deskripsi)
WHERE prodi.kode = 'TI';

INSERT INTO pemetaan_sks (prodi_id, skema_id, kode_mk, nama_mk, sks, versi, disahkan_pada)
SELECT p.id, s.id, v.kode, v.nama, v.sks, 1, now()
FROM prodi p, skema s,
     (VALUES ('TI-401', 'Praktik Industri', 24), ('TI-402', 'Proyek Kolaboratif', 16)) AS v(kode, nama, sks)
WHERE p.kode = 'TI' AND s.jenis = 'internship_coop';

INSERT INTO pemetaan_sks_cpl (pemetaan_sks_id, cpl_id)
SELECT ps.id, c.id FROM pemetaan_sks ps JOIN cpl c ON c.prodi_id = ps.prodi_id;

COMMIT;
