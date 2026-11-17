CREATE TABLE prodi (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    kode        text NOT NULL UNIQUE,
    nama        text NOT NULL,
    fakultas    text NOT NULL,
    aktif       boolean NOT NULL DEFAULT true,
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE mitra (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    nama           text NOT NULL,
    jenis          jenis_mitra NOT NULL,
    status         status_mitra NOT NULL DEFAULT 'diundang',
    alamat         text,
    latitude       numeric(9,6) CHECK (latitude BETWEEN -90 AND 90),
    longitude      numeric(9,6) CHECK (longitude BETWEEN -180 AND 180),
    kontak_nama    text,
    kontak_email   text,
    kontak_telepon text,
    skor_evaluasi  numeric(3,2) CHECK (skor_evaluasi BETWEEN 0 AND 5),
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    CHECK ((latitude IS NULL) = (longitude IS NULL))
);

CREATE TABLE pengguna (
    id                       uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tipe                     tipe_akun NOT NULL,
    nama                     text NOT NULL,
    email                    text NOT NULL,
    sso_subjek               text UNIQUE,      -- akun kampus (SSO)
    kata_sandi_hash          text,             -- akun mitra: Argon2id; tidak pernah diisi akun kampus
    email_terverifikasi_pada timestamptz,
    aktif                    boolean NOT NULL DEFAULT true,
    dibuat_pada              timestamptz NOT NULL DEFAULT now(),
    CHECK (tipe = 'mitra' OR kata_sandi_hash IS NULL)
);
CREATE UNIQUE INDEX pengguna_email_unik ON pengguna (lower(email));

-- Peran + cakupan + masa berlaku. Cakupan: prodi, fakultas, atau mitra (maksimal satu).
CREATE TABLE peran_pengguna (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    pengguna_id    uuid NOT NULL REFERENCES pengguna(id),
    peran          peran NOT NULL,
    prodi_id       uuid REFERENCES prodi(id),
    fakultas       text,
    mitra_id       uuid REFERENCES mitra(id),
    berlaku_mulai  timestamptz NOT NULL DEFAULT now(),
    berlaku_sampai timestamptz,
    CHECK (berlaku_sampai IS NULL OR berlaku_sampai > berlaku_mulai),
    CHECK (num_nonnulls(prodi_id, fakultas, mitra_id) <= 1),
    CHECK (CASE peran
        WHEN 'pic_mitra'        THEN mitra_id IS NOT NULL
        WHEN 'mentor_mitra'     THEN mitra_id IS NOT NULL
        WHEN 'kaprodi'          THEN prodi_id IS NOT NULL
        WHEN 'dosen_pembimbing' THEN prodi_id IS NOT NULL
        WHEN 'dekan'            THEN fakultas IS NOT NULL
        ELSE true END)
);
CREATE INDEX peran_pengguna_pengguna_idx ON peran_pengguna (pengguna_id);
-- Satu peran dengan cakupan yang sama tidak boleh tercatat dua kali.
CREATE UNIQUE INDEX peran_pengguna_unik ON peran_pengguna (
    pengguna_id, peran,
    COALESCE(prodi_id, '00000000-0000-0000-0000-000000000000'),
    COALESCE(fakultas, ''),
    COALESCE(mitra_id, '00000000-0000-0000-0000-000000000000')
);

-- Sesi server-side (cookie HttpOnly). Yang disimpan hanya hash token, bukan token.
CREATE TABLE sesi (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    pengguna_id      uuid NOT NULL REFERENCES pengguna(id),
    token_hash       bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    csrf_hash        bytea NOT NULL CHECK (octet_length(csrf_hash) = 32),
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    kedaluwarsa_pada timestamptz NOT NULL DEFAULT now() + interval '8 hours',
    dicabut_pada     timestamptz,
    ip               inet,
    agen_pengguna    text,
    CHECK (kedaluwarsa_pada > dibuat_pada)
);
CREATE INDEX sesi_pengguna_idx ON sesi (pengguna_id);

CREATE TABLE dosen (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    nidn        text NOT NULL UNIQUE,
    nama        text NOT NULL,
    prodi_id    uuid NOT NULL REFERENCES prodi(id),
    pengguna_id uuid UNIQUE REFERENCES pengguna(id),
    aktif       boolean NOT NULL DEFAULT true
);
