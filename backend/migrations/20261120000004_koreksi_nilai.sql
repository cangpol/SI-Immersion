-- M8 irisan D: Koreksi Nilai. Satu-satunya jalan mengubah nilai yang sudah terposting ke SIAKAD: diajukan Kaprodi,
-- diputus BAA (orang yang berbeda). Pagar lama (irisan B dan C) tetap berlaku; yang dilonggarkan hanya penulisan yang
-- menunjuk koreksi berstatus `disetujui` untuk berkas yang sama.
CREATE TYPE status_koreksi AS ENUM ('diajukan', 'disetujui', 'ditolak');

CREATE TABLE koreksi_nilai (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid NOT NULL REFERENCES berkas_immersion(id),
    alasan           text NOT NULL CHECK (char_length(btrim(alasan)) BETWEEN 1 AND 2000),
    status           status_koreksi NOT NULL DEFAULT 'diajukan',
    diajukan_oleh    uuid NOT NULL REFERENCES pengguna(id),
    diajukan_pada    timestamptz NOT NULL DEFAULT now(),
    diputus_oleh     uuid REFERENCES pengguna(id),
    diputus_pada     timestamptz,
    catatan_putusan  text CHECK (char_length(catatan_putusan) <= 2000),
    -- Nilai semester dan nilai akhir sebelum dan sesudah, dibekukan saat diputus (jsonb).
    dampak           jsonb,
    CHECK ((status = 'diajukan') = (diputus_oleh IS NULL AND diputus_pada IS NULL)),
    CHECK (diputus_oleh IS NULL OR diputus_oleh <> diajukan_oleh),
    CHECK (status <> 'ditolak' OR char_length(btrim(coalesce(catatan_putusan, ''))) > 0)
);
-- Satu koreksi terbuka per berkas.
CREATE UNIQUE INDEX koreksi_satu_terbuka ON koreksi_nilai (berkas_id) WHERE status = 'diajukan';

CREATE FUNCTION jaga_koreksi() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Koreksi Nilai tidak dapat dihapus.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.alasan <> OLD.alasan OR NEW.diajukan_oleh <> OLD.diajukan_oleh
       OR NEW.diajukan_pada <> OLD.diajukan_pada THEN
        RAISE EXCEPTION 'Isi pengajuan Koreksi Nilai tidak dapat diubah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF OLD.status <> 'diajukan' THEN
        RAISE EXCEPTION 'Koreksi Nilai yang sudah diputus tidak dapat diubah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER koreksi_nilai_dijaga BEFORE UPDATE OR DELETE ON koreksi_nilai
    FOR EACH ROW EXECUTE FUNCTION jaga_koreksi();

CREATE TABLE koreksi_nilai_perubahan (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    koreksi_id uuid NOT NULL REFERENCES koreksi_nilai(id),
    semester   smallint NOT NULL CHECK (semester IN (1, 2)),
    komponen   text NOT NULL CHECK (char_length(komponen) BETWEEN 1 AND 100),
    skor_lama  numeric(5,2) NOT NULL CHECK (skor_lama BETWEEN 0 AND 100),
    skor_baru  numeric(5,2) NOT NULL CHECK (skor_baru BETWEEN 0 AND 100),
    CHECK (skor_lama <> skor_baru),
    UNIQUE (koreksi_id, semester, komponen)
);
CREATE TRIGGER koreksi_perubahan_append_only BEFORE UPDATE OR DELETE ON koreksi_nilai_perubahan
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE FUNCTION jaga_koreksi_perubahan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF (SELECT status FROM koreksi_nilai WHERE id = NEW.koreksi_id) <> 'diajukan' THEN
        RAISE EXCEPTION 'Perubahan hanya dapat ditambahkan saat Koreksi Nilai masih diajukan.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER koreksi_perubahan_dijaga BEFORE INSERT ON koreksi_nilai_perubahan
    FOR EACH ROW EXECUTE FUNCTION jaga_koreksi_perubahan();

ALTER TABLE nilai_komponen ADD COLUMN koreksi_id uuid REFERENCES koreksi_nilai(id);
ALTER TABLE rekognisi ADD COLUMN koreksi_id uuid REFERENCES koreksi_nilai(id),
    ADD CONSTRAINT rekognisi_versi_koreksi CHECK ((versi = 1) = (koreksi_id IS NULL));
ALTER TABLE penilaian ADD COLUMN koreksi_terakhir_id uuid REFERENCES koreksi_nilai(id),
    ADD COLUMN versi_nilai integer NOT NULL DEFAULT 1 CHECK (versi_nilai > 0);

-- Koreksi disetujui untuk berkas ini?
CREATE FUNCTION koreksi_disetujui(p_koreksi uuid, p_berkas uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT 1 FROM koreksi_nilai WHERE id = p_koreksi AND berkas_id = p_berkas AND status = 'disetujui')
$$;

-- Skor: bebas selama penilaian belum ditetapkan; setelah terposting hanya sebagai versi baru milik koreksi disetujui.
CREATE OR REPLACE FUNCTION jaga_nilai_komponen() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s status_penilaian; b uuid;
BEGIN
    SELECT status, berkas_id INTO s, b FROM penilaian WHERE id = NEW.penilaian_id;
    IF s IN ('dibuka', 'komponen_terisi') AND NEW.koreksi_id IS NULL THEN
        RETURN NEW;
    END IF;
    IF s = 'terposting' AND NEW.koreksi_id IS NOT NULL AND NEW.versi > 1 AND koreksi_disetujui(NEW.koreksi_id, b) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'Nilai sudah % dan tidak dapat diubah; perubahan hanya lewat Koreksi Nilai.', s
        USING ERRCODE = 'integrity_constraint_violation';
END $$;

CREATE OR REPLACE FUNCTION jaga_penilaian() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE urut text[] := ARRAY['dibuka', 'komponen_terisi', 'ditetapkan', 'terposting'];
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Penilaian tidak dapat dihapus.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.semester <> OLD.semester THEN
        RAISE EXCEPTION 'Berkas dan semester penilaian tidak dapat diubah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.status <> OLD.status AND
       array_position(urut, NEW.status::text) <> array_position(urut, OLD.status::text) + 1 THEN
        RAISE EXCEPTION 'Status penilaian hanya maju satu langkah: dari % tidak bisa ke %.', OLD.status, NEW.status
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    -- Setelah ditetapkan, nilai terkunci. Perubahan sah: menjadi terposting, atau (dari terposting) nilai baru milik
    -- Koreksi Nilai yang disetujui dengan versi_nilai naik satu.
    IF OLD.status IN ('ditetapkan', 'terposting') AND (
           NEW.nilai_semester IS DISTINCT FROM OLD.nilai_semester OR NEW.nilai_huruf IS DISTINCT FROM OLD.nilai_huruf
        OR NEW.ditetapkan_oleh IS DISTINCT FROM OLD.ditetapkan_oleh OR NEW.ditetapkan_pada IS DISTINCT FROM OLD.ditetapkan_pada
        OR NEW.versi_nilai <> OLD.versi_nilai OR NEW.koreksi_terakhir_id IS DISTINCT FROM OLD.koreksi_terakhir_id) THEN
        IF NOT (OLD.status = 'terposting' AND NEW.status = 'terposting'
                AND NEW.versi_nilai = OLD.versi_nilai + 1
                AND NEW.koreksi_terakhir_id IS NOT NULL
                AND NEW.koreksi_terakhir_id IS DISTINCT FROM OLD.koreksi_terakhir_id
                AND koreksi_disetujui(NEW.koreksi_terakhir_id, NEW.berkas_id)
                AND NEW.nilai_semester IS NOT NULL AND NEW.nilai_huruf IS NOT NULL
                AND NEW.ditetapkan_oleh IS NOT DISTINCT FROM OLD.ditetapkan_oleh
                AND NEW.ditetapkan_pada IS NOT DISTINCT FROM OLD.ditetapkan_pada) THEN
            RAISE EXCEPTION 'Nilai yang sudah ditetapkan tidak dapat diubah; perubahan hanya lewat Koreksi Nilai.'
                USING ERRCODE = 'integrity_constraint_violation';
        END IF;
    END IF;
    RETURN NEW;
END $$;

-- Rekognisi versi 2 ke atas hanya lahir dari koreksi yang disetujui, berurutan.
CREATE FUNCTION jaga_rekognisi_versi() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.versi > 1 THEN
        IF NOT koreksi_disetujui(NEW.koreksi_id, NEW.berkas_id) THEN
            RAISE EXCEPTION 'Rekognisi versi % hanya dapat dibuat dari Koreksi Nilai yang disetujui.', NEW.versi
                USING ERRCODE = 'integrity_constraint_violation';
        END IF;
        IF NOT EXISTS (SELECT 1 FROM rekognisi WHERE berkas_id = NEW.berkas_id AND kode_mk = NEW.kode_mk
                       AND versi = NEW.versi - 1) THEN
            RAISE EXCEPTION 'Versi rekognisi harus berurutan: versi % belum ada untuk %.', NEW.versi - 1, NEW.kode_mk
                USING ERRCODE = 'integrity_constraint_violation';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER rekognisi_versi_dijaga BEFORE INSERT ON rekognisi
    FOR EACH ROW EXECUTE FUNCTION jaga_rekognisi_versi();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON koreksi_nilai TO immersion_app;
        GRANT SELECT, INSERT ON koreksi_nilai_perubahan TO immersion_app;
    END IF;
END $$;
