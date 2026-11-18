-- Tambahan seed KHUSUS tes ujung ke ujung M6 (frontend/e2e/07-*). Dijalankan SETELAH dev.sql, e2e.sql, dan e2e_m5.sql pada
-- database sekali pakai `immersion_e2e`; JANGAN dipakai di database lain.
--
-- Tambahan presensi di bagian bawah: jadwal kerja dan titik absen lowongan e2e.
-- Dua trigger di bawah hanya menutup celah yang memang belum punya modul, supaya alur logbook dan laporan bisa diuji
-- dari antarmuka tanpa menyentuh kode aplikasi:
--   1. Belum ada fitur (di aplikasi) yang menunjuk Dosen Pembimbing pada berkas, padahal Dosen memvalidasi logbook dan
--      menerima laporan. Di database e2e, berkas baru otomatis dibimbing Dosen Pembimbing Contoh.
--   2. Penempatan dimulai pada GREATEST(tanggal buka periode, hari ini) dan periode seed baru dibuka tahun depan,
--      sehingga belum ada minggu logbook. Di database e2e, penempatan baru diperlakukan sudah berjalan 14 hari
--      (waktu server tidak dipalsukan; hanya tanggal mulai penempatan yang digeser).
-- Aturan Skema program e2e juga diberi satu jenis laporan dua mingguan.
BEGIN;

CREATE FUNCTION e2e_tunjuk_pembimbing() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.dosen_pembimbing_id IS NULL THEN
        NEW.dosen_pembimbing_id := (
            SELECT d.id FROM dosen d JOIN pengguna p ON p.id = d.pengguna_id
            WHERE p.email = 'dosen@contoh.upitra.test'
        );
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER e2e_tunjuk_pembimbing BEFORE INSERT ON berkas_immersion
    FOR EACH ROW EXECUTE FUNCTION e2e_tunjuk_pembimbing();

CREATE FUNCTION e2e_penempatan_sudah_berjalan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.tanggal_mulai := (now() AT TIME ZONE 'Asia/Jakarta')::date - 14;
    RETURN NEW;
END $$;
CREATE TRIGGER e2e_penempatan_sudah_berjalan BEFORE INSERT ON penempatan
    FOR EACH ROW EXECUTE FUNCTION e2e_penempatan_sudah_berjalan();

-- Presensi (spek 08): jadwal kerja sepanjang pekan (00.00 sampai 23.59 WIB) supaya tombol absen aktif kapan pun tes dijalankan
-- (jam server tidak dipalsukan), dan satu titik absen terverifikasi Staf Biro di Monas, Jakarta (-6,175392; 106,827153).
-- LA dibuat dari lowongan saat penempatan ditetapkan (spek 05), jadi jadwal ini ikut tersalin ke LA mahasiswa.
UPDATE lowongan SET jadwal_kerja = '[{"hari":1,"mulai":"00:00","selesai":"23:59"},{"hari":2,"mulai":"00:00","selesai":"23:59"},{"hari":3,"mulai":"00:00","selesai":"23:59"},{"hari":4,"mulai":"00:00","selesai":"23:59"},{"hari":5,"mulai":"00:00","selesai":"23:59"},{"hari":6,"mulai":"00:00","selesai":"23:59"},{"hari":7,"mulai":"00:00","selesai":"23:59"}]'::jsonb;
INSERT INTO titik_absen (lowongan_id, nama, latitude, longitude, radius_m, diverifikasi_oleh, diverifikasi_pada)
SELECT l.id, 'Kantor Pusat', -6.175392, 106.827153, 100,
       (SELECT id FROM pengguna WHERE email = 'staf.biro@contoh.upitra.test'), now()
FROM lowongan l;

UPDATE aturan_skema SET jenis_laporan = '[{"nama": "Laporan Progres", "frekuensi": "dua_mingguan"}]'::jsonb;

COMMIT;
