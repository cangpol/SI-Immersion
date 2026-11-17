-- Role khusus job sinkron SIAKAD. Cermin SIAKAD tetap tidak bisa ditulis oleh aplikasi (immersion_app);
-- hanya job impor yang menulis, lewat role ini. Role dibuat di luar migrasi (deploy/initdb/01-roles.sh);
-- bila belum ada, bagian ini dilewati tanpa galat.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_sinkron') THEN
        GRANT USAGE ON SCHEMA public TO immersion_sinkron;
        GRANT SELECT ON prodi TO immersion_sinkron;
        -- Tanpa DELETE: mahasiswa yang hilang dari berkas tidak dihapus, karena Berkas merujuknya.
        GRANT SELECT, INSERT, UPDATE ON mahasiswa_siakad TO immersion_sinkron;
        GRANT INSERT ON jejak_audit TO immersion_sinkron;
    END IF;
END $$;
