-- Dukungan autentikasi: penguncian akun mitra, state login OIDC, dan OTP email.
-- (Tabel sesi sudah ada dari migrasi identitas.)

-- Akun mitra dikunci 15 menit setelah 5 kegagalan berturut-turut (kata sandi atau OTP).
ALTER TABLE pengguna
    ADD COLUMN gagal_login     smallint    NOT NULL DEFAULT 0 CHECK (gagal_login >= 0),
    ADD COLUMN terkunci_sampai timestamptz;

-- State login SSO (OpenID Connect): sekali pakai, berlaku singkat. Yang disimpan hanya hash state.
CREATE TABLE login_oidc (
    state_hash       bytea PRIMARY KEY CHECK (octet_length(state_hash) = 32),
    nonce            text NOT NULL,
    pkce_verifier    text NOT NULL,
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    kedaluwarsa_pada timestamptz NOT NULL DEFAULT now() + interval '10 minutes'
);
CREATE INDEX login_oidc_kedaluwarsa_idx ON login_oidc (kedaluwarsa_pada);

-- OTP email untuk login mitra. Yang disimpan hanya hash kode.
CREATE TABLE otp_login (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    pengguna_id      uuid NOT NULL REFERENCES pengguna(id),
    kode_hash        bytea NOT NULL CHECK (octet_length(kode_hash) = 32),
    percobaan        smallint NOT NULL DEFAULT 0 CHECK (percobaan >= 0),
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    kedaluwarsa_pada timestamptz NOT NULL DEFAULT now() + interval '10 minutes',
    terpakai_pada    timestamptz
);
CREATE INDEX otp_login_pengguna_idx ON otp_login (pengguna_id);

-- Hak akses: migrasi baru wajib memberi GRANT sendiri (tidak ada hak otomatis).
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON login_oidc, otp_login TO immersion_app;
    END IF;
END $$;
