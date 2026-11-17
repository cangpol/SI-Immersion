-- M5 irisan C: catatan kesesuaian CPL oleh Kaprodi atas kandidat yang diterima mitra.
-- Satu catatan per (berkas, lowongan); hanya untuk kandidat berstatus diterima. Perubahan catatan tercatat di
-- jejak_audit (nilai lama dan baru), jadi tabel ini boleh di-UPDATE tetapi tidak di-DELETE.
CREATE TABLE catatan_cpl (
    berkas_id     uuid NOT NULL REFERENCES berkas_immersion(id),
    lowongan_id   uuid NOT NULL REFERENCES lowongan(id),
    kandidat_id   uuid NOT NULL REFERENCES kandidat(id),
    sesuai        boolean NOT NULL,
    catatan       text,
    dibuat_oleh   uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    diperbarui_pada timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (berkas_id, lowongan_id),
    -- Ketidaksesuaian harus dijelaskan agar Biro tahu apa yang diperbaiki.
    CHECK (sesuai OR length(btrim(coalesce(catatan, ''))) > 0)
);

-- Pagar basis data: catatan hanya boleh menempel pada kandidat yang diterima untuk berkas dan lowongan yang sama.
CREATE FUNCTION jaga_catatan_cpl() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM kandidat
        WHERE id = NEW.kandidat_id AND berkas_id = NEW.berkas_id AND lowongan_id = NEW.lowongan_id
          AND status = 'diterima'
    ) THEN
        RAISE EXCEPTION 'Catatan CPL hanya boleh untuk kandidat yang sudah diterima mitra pada berkas dan lowongan yang sama.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER catatan_cpl_jaga BEFORE INSERT OR UPDATE ON catatan_cpl
    FOR EACH ROW EXECUTE FUNCTION jaga_catatan_cpl();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON catatan_cpl TO immersion_app;
    END IF;
END $$;
