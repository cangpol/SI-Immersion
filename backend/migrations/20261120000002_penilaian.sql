-- M8 Asesmen, irisan B: penilaian per semester per komponen rubrik. Rubrik dan bobot dibaca dari aturan_skema (satu
-- sumber); di sini hanya skor, status, dan nilai yang ditetapkan Kaprodi. Skor bersifat append-only: koreksi = versi baru.
CREATE TYPE status_penilaian AS ENUM ('dibuka', 'komponen_terisi', 'ditetapkan', 'terposting');

-- Skala nilai huruf: satu-satunya tempat skala ditulis. Hanya dibaca aplikasi; perubahan lewat migrasi.
CREATE TABLE skala_nilai (
    huruf      text PRIMARY KEY,
    batas_min  numeric(5,2) NOT NULL UNIQUE CHECK (batas_min BETWEEN 0 AND 100),
    bobot_mutu numeric(3,2) NOT NULL CHECK (bobot_mutu BETWEEN 0 AND 4)
);
INSERT INTO skala_nilai (huruf, batas_min, bobot_mutu) VALUES
    ('A', 85, 4.00), ('A-', 80, 3.70), ('B+', 75, 3.30), ('B', 70, 3.00), ('B-', 65, 2.70),
    ('C+', 60, 2.30), ('C', 55, 2.00), ('D', 40, 1.00), ('E', 0, 0.00);

CREATE TABLE penilaian (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid NOT NULL REFERENCES berkas_immersion(id),
    semester         smallint NOT NULL CHECK (semester IN (1, 2)),
    status           status_penilaian NOT NULL DEFAULT 'dibuka',
    nilai_semester   numeric(5,2) CHECK (nilai_semester BETWEEN 0 AND 100),
    nilai_huruf      text REFERENCES skala_nilai(huruf),
    ditetapkan_oleh  uuid REFERENCES pengguna(id),
    ditetapkan_pada  timestamptz,
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    status_sejak     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (berkas_id, semester),
    -- nilai semester hanya ada sesudah Kaprodi menetapkan
    CHECK ((status IN ('ditetapkan', 'terposting')) =
           (nilai_semester IS NOT NULL AND nilai_huruf IS NOT NULL AND ditetapkan_pada IS NOT NULL AND ditetapkan_oleh IS NOT NULL))
);

CREATE TABLE nilai_komponen (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    penilaian_id  uuid NOT NULL REFERENCES penilaian(id),
    komponen      text NOT NULL CHECK (char_length(komponen) BETWEEN 1 AND 100),
    skor          numeric(5,2) NOT NULL CHECK (skor BETWEEN 0 AND 100),
    versi         integer NOT NULL CHECK (versi > 0),
    penilai_id    uuid NOT NULL REFERENCES pengguna(id),
    catatan       text CHECK (char_length(catatan) <= 2000),
    diisi_pada    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (penilaian_id, komponen, versi)
);
CREATE TRIGGER nilai_komponen_append_only BEFORE UPDATE OR DELETE ON nilai_komponen
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Skor hanya boleh ditulis selama penilaian belum ditetapkan.
CREATE FUNCTION jaga_nilai_komponen() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s status_penilaian;
BEGIN
    SELECT status INTO s FROM penilaian WHERE id = NEW.penilaian_id;
    IF s NOT IN ('dibuka', 'komponen_terisi') THEN
        RAISE EXCEPTION 'Nilai sudah % dan tidak dapat diubah; perubahan hanya lewat Koreksi Nilai.', s
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER nilai_komponen_dijaga BEFORE INSERT ON nilai_komponen
    FOR EACH ROW EXECUTE FUNCTION jaga_nilai_komponen();

CREATE FUNCTION jaga_penilaian() RETURNS trigger LANGUAGE plpgsql AS $$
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
    -- Setelah ditetapkan, nilai terkunci. Satu-satunya perubahan sah: menjadi terposting.
    IF OLD.status IN ('ditetapkan', 'terposting') AND (
           NEW.nilai_semester IS DISTINCT FROM OLD.nilai_semester OR NEW.nilai_huruf IS DISTINCT FROM OLD.nilai_huruf
        OR NEW.ditetapkan_oleh IS DISTINCT FROM OLD.ditetapkan_oleh OR NEW.ditetapkan_pada IS DISTINCT FROM OLD.ditetapkan_pada) THEN
        RAISE EXCEPTION 'Nilai yang sudah ditetapkan tidak dapat diubah; perubahan hanya lewat Koreksi Nilai.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER penilaian_dijaga BEFORE UPDATE OR DELETE ON penilaian
    FOR EACH ROW EXECUTE FUNCTION jaga_penilaian();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT ON skala_nilai TO immersion_app;
        GRANT SELECT, INSERT, UPDATE ON penilaian TO immersion_app;
        GRANT SELECT, INSERT ON nilai_komponen TO immersion_app;
    END IF;
END $$;
