CREATE TABLE skema (
    id    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    jenis jenis_skema NOT NULL UNIQUE,
    nama  text NOT NULL
);
-- Master data tetap: empat skema, satu alur.
INSERT INTO skema (jenis, nama) VALUES
    ('internship_coop',     'Internship/Co-op'),
    ('research_outreach',   'Research & Outreach'),
    ('entrepreneurship',    'Entrepreneurship'),
    ('learning_experience', 'Learning Experience');

CREATE TABLE cpl (
    id        uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    prodi_id  uuid NOT NULL REFERENCES prodi(id),
    kode      text NOT NULL,
    deskripsi text NOT NULL,
    UNIQUE (prodi_id, kode)
);

CREATE TABLE pemetaan_sks (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    prodi_id      uuid NOT NULL REFERENCES prodi(id),
    skema_id      uuid NOT NULL REFERENCES skema(id),
    kode_mk       text NOT NULL,
    nama_mk       text NOT NULL,
    sks           smallint NOT NULL CHECK (sks > 0),
    versi         integer NOT NULL DEFAULT 1 CHECK (versi > 0),
    disahkan_pada timestamptz,   -- pengesahan WR Akademik
    UNIQUE (prodi_id, skema_id, versi, kode_mk)
);
-- CPL yang dicapai tiap mata kuliah. Total 40 SKS dicek saat Gate Program Readiness.
CREATE TABLE pemetaan_sks_cpl (
    pemetaan_sks_id uuid NOT NULL REFERENCES pemetaan_sks(id) ON DELETE CASCADE,
    cpl_id          uuid NOT NULL REFERENCES cpl(id),
    PRIMARY KEY (pemetaan_sks_id, cpl_id)
);

-- Cermin SIAKAD. Aplikasi hanya membaca (hak tulis tidak diberikan di migrasi hak akses).
CREATE TABLE mahasiswa_siakad (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    nim               text NOT NULL UNIQUE,
    nama              text NOT NULL,
    prodi_id          uuid NOT NULL REFERENCES prodi(id),
    semester          smallint NOT NULL CHECK (semester > 0),
    ipk               numeric(3,2) NOT NULL CHECK (ipk BETWEEN 0 AND 4),
    sks_lulus         smallint NOT NULL CHECK (sks_lulus >= 0),
    status_aktif      boolean NOT NULL,
    pengguna_id       uuid UNIQUE REFERENCES pengguna(id),
    disinkronkan_pada timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX mahasiswa_siakad_prodi_idx ON mahasiswa_siakad (prodi_id);

CREATE TABLE periode (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    nama          text NOT NULL UNIQUE,
    tanggal_buka  date NOT NULL,
    tanggal_tutup date NOT NULL,
    jadwal_tahap  jsonb NOT NULL DEFAULT '{}'::jsonb,  -- tanggal buka/tutup tiap tahap
    status        status_periode NOT NULL DEFAULT 'direncanakan',
    CHECK (tanggal_tutup > tanggal_buka)
);

-- Aturan Skema berversi; dikunci per periode saat Gate Program Readiness lolos.
CREATE TABLE aturan_skema (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    skema_id            uuid NOT NULL REFERENCES skema(id),
    periode_id          uuid NOT NULL REFERENCES periode(id),
    versi               integer NOT NULL DEFAULT 1 CHECK (versi > 0),
    syarat_eligibilitas jsonb NOT NULL DEFAULT '{}'::jsonb,
    dokumen_wajib       jsonb NOT NULL DEFAULT '[]'::jsonb,
    templat_la          text,
    jenis_laporan       jsonb NOT NULL DEFAULT '[]'::jsonb,
    rubrik              jsonb NOT NULL DEFAULT '{}'::jsonb,
    dikunci_pada        timestamptz,
    dibuat_pada         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (skema_id, periode_id, versi),
    UNIQUE (id, skema_id, periode_id)
);

CREATE FUNCTION tolak_ubah_aturan_terkunci() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.dikunci_pada IS NOT NULL THEN
        RAISE EXCEPTION 'Aturan Skema versi % sudah dikunci pada %; buat versi baru untuk periode berikutnya.',
            OLD.versi, OLD.dikunci_pada USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER aturan_skema_terkunci BEFORE UPDATE OR DELETE ON aturan_skema
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_aturan_terkunci();

CREATE TABLE program (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    periode_id      uuid NOT NULL REFERENCES periode(id),
    skema_id        uuid NOT NULL REFERENCES skema(id),
    aturan_skema_id uuid NOT NULL,
    kuota           integer NOT NULL CHECK (kuota > 0),
    status          status_program NOT NULL DEFAULT 'draf',
    dibuat_pada     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (periode_id, skema_id),
    UNIQUE (id, periode_id),
    -- aturan yang dipakai harus untuk skema dan periode yang sama dengan program
    FOREIGN KEY (aturan_skema_id, skema_id, periode_id)
        REFERENCES aturan_skema (id, skema_id, periode_id)
);
