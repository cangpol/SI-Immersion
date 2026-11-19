-- Penyesuaian data PENGEMBANGAN agar mahasiswa yang sudah Berjalan punya minggu logbook dan slot laporan.
-- Jalankan sekali setelah lanjut_matching_dummy.mjs, sebagai immersion_migrator. Jangan di produksi atau database e2e.
--   1. Penempatan dimulai pada GREATEST(tanggal buka periode, hari ini), sedangkan periode contoh baru dibuka tahun
--      depan. Tanggal mulai penempatan aktif digeser 182 hari (26 minggu, sekitar 6 bulan) ke belakang dari hari ini (waktu server tidak dipalsukan).
--   2. Belum ada fitur yang menunjuk Dosen Pembimbing pada Berkas (spesifikasi: Kaprodi menunjuk), padahal Dosen
--      memvalidasi logbook. Berkas Berjalan tanpa pembimbing dihubungkan ke Dosen Pembimbing Contoh.
--   3. Aturan Skema Internship/Co-op diberi satu jenis laporan dua mingguan.
BEGIN;

UPDATE penempatan SET tanggal_mulai = (now() AT TIME ZONE 'Asia/Jakarta')::date - 182
WHERE status = 'aktif' AND tanggal_mulai > (now() AT TIME ZONE 'Asia/Jakarta')::date - 182;

UPDATE berkas_immersion SET dosen_pembimbing_id = (
    SELECT d.id FROM dosen d JOIN pengguna p ON p.id = d.pengguna_id WHERE p.email = 'dosen@contoh.upitra.test')
WHERE status = 'berjalan' AND dosen_pembimbing_id IS NULL;

UPDATE aturan_skema SET jenis_laporan = '[{"nama": "Laporan Progres", "frekuensi": "dua_mingguan"}]'::jsonb
WHERE jenis_laporan = '[]'::jsonb;

COMMIT;
