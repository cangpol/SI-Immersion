-- Ganti dan reset kata sandi akun mitra.

-- Akun dengan penanda ini memakai kata sandi sementara: sesudah masuk hanya boleh mengganti kata sandi atau keluar.
ALTER TABLE pengguna
    ADD COLUMN wajib_ganti_sandi boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT pengguna_wajib_ganti_sandi_mitra CHECK (NOT wajib_ganti_sandi OR tipe = 'mitra');

-- Sebelum migrasi ini tidak ada cara mengganti kata sandi, jadi SEMUA kata sandi mitra yang tersimpan adalah kata sandi
-- sementara yang diketahui pengundangnya.
UPDATE pengguna SET wajib_ganti_sandi = true WHERE kata_sandi_hash IS NOT NULL;

-- OTP login dan OTP reset tidak boleh saling menggantikan. Nilai bawaan 'masuk' dipertahankan supaya versi lama tetap
-- berjalan bila kodenya di-rollback (versi itu hanya menerbitkan OTP login); kode sekarang selalu menyebut tujuannya.
ALTER TABLE otp_login ADD COLUMN tujuan text NOT NULL DEFAULT 'masuk' CHECK (tujuan IN ('masuk', 'reset'));
