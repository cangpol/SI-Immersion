-- M5 irisan B: kandidat (shortlist Staf Biro, keputusan PIC Mitra).
-- Kandidat = satu mahasiswa (berkas) yang diajukan ke satu lowongan. Status bergerak hanya lewat transisi
-- yang terdaftar di kode (modules/mitra/transisi.rs, KANDIDAT); trigger di sini adalah pagar terakhir.

CREATE TYPE status_kandidat AS ENUM ('diajukan', 'diterima', 'ditolak', 'ditarik');

CREATE TABLE kandidat (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid NOT NULL,
    lowongan_id      uuid NOT NULL,
    program_id       uuid NOT NULL,
    status           status_kandidat NOT NULL DEFAULT 'diajukan',
    alasan           text,
    diajukan_oleh    uuid NOT NULL REFERENCES pengguna(id),
    diputuskan_oleh  uuid REFERENCES pengguna(id),
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    diputuskan_pada  timestamptz,
    -- Berkas dan lowongan harus dari program (skema) yang sama; dijaga basis data, bukan hanya aplikasi.
    FOREIGN KEY (berkas_id, program_id) REFERENCES berkas_immersion (id, program_id),
    FOREIGN KEY (lowongan_id, program_id) REFERENCES lowongan (id, program_id),
    CHECK ((status = 'diajukan') = (diputuskan_pada IS NULL))
);

-- Satu kandidat yang masih berlaku per pasangan (berkas, lowongan); yang ditolak atau ditarik boleh diajukan lagi.
CREATE UNIQUE INDEX kandidat_aktif_unik ON kandidat (berkas_id, lowongan_id) WHERE status IN ('diajukan', 'diterima');
-- Satu berkas hanya boleh diterima di satu lowongan.
CREATE UNIQUE INDEX kandidat_diterima_unik ON kandidat (berkas_id) WHERE status = 'diterima';
CREATE INDEX kandidat_lowongan_idx ON kandidat (lowongan_id);

CREATE FUNCTION jaga_status_kandidat() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'diajukan' THEN
            RAISE EXCEPTION 'Kandidat baru harus berstatus diajukan, bukan %.', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.lowongan_id <> OLD.lowongan_id OR NEW.program_id <> OLD.program_id THEN
        RAISE EXCEPTION 'Berkas dan lowongan sebuah kandidat tidak dapat diganti.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status
       AND NOT (OLD.status = 'diajukan' AND NEW.status IN ('diterima', 'ditolak', 'ditarik')) THEN
        RAISE EXCEPTION 'Perpindahan status kandidat % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status <> 'diajukan' AND NEW IS DISTINCT FROM OLD THEN
        RAISE EXCEPTION 'Kandidat yang sudah diputuskan tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER kandidat_jaga_status BEFORE INSERT OR UPDATE ON kandidat
    FOR EACH ROW EXECUTE FUNCTION jaga_status_kandidat();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON kandidat TO immersion_app;
    END IF;
END $$;
