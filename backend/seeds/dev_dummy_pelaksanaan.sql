-- Penyesuaian data PENGEMBANGAN agar mahasiswa yang sudah Berjalan punya minggu logbook dan slot laporan.
-- Jalankan sekali setelah lanjut_matching_dummy.mjs, sebagai immersion_migrator. Jangan di produksi atau database e2e.
--   1. Penempatan dimulai pada GREATEST(tanggal buka periode, hari ini), sedangkan periode contoh baru dibuka tahun
--      depan. Tanggal mulai penempatan aktif digeser 182 hari (26 minggu, sekitar 6 bulan) ke belakang dari hari ini (waktu server tidak dipalsukan).
--   2. Aturan Skema Internship/Co-op diberi satu jenis laporan dua mingguan.
BEGIN;

UPDATE penempatan SET tanggal_mulai = (now() AT TIME ZONE 'Asia/Jakarta')::date - 182
WHERE status = 'aktif' AND tanggal_mulai > (now() AT TIME ZONE 'Asia/Jakarta')::date - 182;

UPDATE aturan_skema SET jenis_laporan = '[{"nama": "Laporan Progres", "frekuensi": "dua_mingguan"}]'::jsonb
WHERE jenis_laporan = '[]'::jsonb;

COMMIT;
