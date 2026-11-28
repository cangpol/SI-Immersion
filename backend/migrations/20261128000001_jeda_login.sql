-- Prompt R4: kunci akun (semua IP) diganti jeda bertahap per akun + IP.

-- Satu baris per (email, IP) yang sedang punya percobaan gagal. Email disimpan sebagai hash SHA-256 dan juga dicatat
-- untuk email yang tidak terdaftar, supaya jawabannya tidak membocorkan keberadaan akun. IPv6 disimpan per /64.
-- Baris yang 24 jam tidak dipakai dihapus aplikasi (data minimum).
CREATE TABLE percobaan_masuk (
    email_hash     bytea       NOT NULL CHECK (octet_length(email_hash) = 32),
    ip             inet        NOT NULL,
    gagal          integer     NOT NULL CHECK (gagal >= 0),
    ditahan_sampai timestamptz,
    terakhir_pada  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (email_hash, ip)
);
CREATE INDEX percobaan_masuk_terakhir_idx ON percobaan_masuk (terakhir_pada);

-- Penghitung dan kunci per akun tidak dipakai lagi.
ALTER TABLE pengguna
    DROP COLUMN gagal_login,
    DROP COLUMN terkunci_sampai;

-- Batas OTP per akun per jam dihitung dari baris otp_login.
CREATE INDEX otp_login_pengguna_waktu_idx ON otp_login (pengguna_id, dibuat_pada DESC);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON percobaan_masuk TO immersion_app;
    END IF;
END $$;
