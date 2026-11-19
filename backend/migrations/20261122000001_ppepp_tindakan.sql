-- M9 irisan C: evaluasi PPEPP oleh LPM dan tindakan perbaikan.
-- Evaluasi: satu per periode, lima standar, terkunci setelah ditetapkan LPM. Tindakan perbaikan: satu pintu masuk,
-- berasal dari evaluasi PPEPP yang sudah ditetapkan atau dari instrumen survei yang sudah dibuka; menyasar M1 (Prodi)
-- atau M2 (Biro Immersion) periode berikutnya. Riwayat status memakai `riwayat_status` (hanya INSERT).
CREATE TYPE standar_ppepp AS ENUM ('penetapan', 'pelaksanaan', 'evaluasi', 'pengendalian', 'peningkatan');
CREATE TYPE status_evaluasi_ppepp AS ENUM ('draf', 'ditetapkan');
CREATE TYPE sumber_tindakan AS ENUM ('survei', 'ppepp');
CREATE TYPE sasaran_tindakan AS ENUM ('m1', 'm2');
CREATE TYPE status_tindakan AS ENUM ('terbuka', 'dikerjakan', 'selesai', 'ditolak');

CREATE TABLE evaluasi_ppepp (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    periode_id     uuid NOT NULL UNIQUE REFERENCES periode(id),
    status         status_evaluasi_ppepp NOT NULL DEFAULT 'draf',
    dibuat_oleh    uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    ditetapkan_oleh uuid REFERENCES pengguna(id),
    ditetapkan_pada timestamptz,
    CHECK ((status = 'ditetapkan') = (ditetapkan_pada IS NOT NULL)),
    CHECK ((ditetapkan_pada IS NULL) = (ditetapkan_oleh IS NULL))
);

CREATE TABLE butir_ppepp (
    evaluasi_id uuid NOT NULL REFERENCES evaluasi_ppepp(id),
    standar     standar_ppepp NOT NULL,
    -- 1 kurang, 2 cukup, 3 baik, 4 sangat baik
    penilaian   smallint NOT NULL CHECK (penilaian BETWEEN 1 AND 4),
    catatan     text NOT NULL CHECK (char_length(btrim(catatan)) BETWEEN 1 AND 2000),
    PRIMARY KEY (evaluasi_id, standar)
);

CREATE FUNCTION jaga_evaluasi_ppepp() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE jumlah integer;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Evaluasi PPEPP tidak dapat dihapus.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.periode_id <> OLD.periode_id OR NEW.dibuat_oleh <> OLD.dibuat_oleh OR NEW.dibuat_pada <> OLD.dibuat_pada THEN
        RAISE EXCEPTION 'Periode dan pembuat evaluasi tidak dapat diubah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF OLD.status = 'ditetapkan' THEN
        RAISE EXCEPTION 'Evaluasi sudah ditetapkan dan terkunci.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.status = 'ditetapkan' THEN
        SELECT count(*) INTO jumlah FROM butir_ppepp WHERE evaluasi_id = OLD.id;
        IF jumlah < 5 THEN
            RAISE EXCEPTION 'Evaluasi baru dapat ditetapkan bila kelima standar sudah diisi.'
                USING ERRCODE = 'integrity_constraint_violation';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER evaluasi_ppepp_dijaga BEFORE UPDATE OR DELETE ON evaluasi_ppepp
    FOR EACH ROW EXECUTE FUNCTION jaga_evaluasi_ppepp();

CREATE FUNCTION jaga_butir_ppepp() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE id_evaluasi uuid; terkunci boolean;
BEGIN
    id_evaluasi := CASE WHEN TG_OP = 'INSERT' THEN NEW.evaluasi_id ELSE OLD.evaluasi_id END;
    SELECT status = 'ditetapkan' INTO terkunci FROM evaluasi_ppepp WHERE id = id_evaluasi;
    IF terkunci THEN
        RAISE EXCEPTION 'Evaluasi sudah ditetapkan; isinya terkunci.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Butir evaluasi tidak dapat dihapus; ubah isinya.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'UPDATE' AND (NEW.evaluasi_id <> OLD.evaluasi_id OR NEW.standar <> OLD.standar) THEN
        RAISE EXCEPTION 'Standar butir tidak dapat dipindah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER butir_ppepp_dijaga BEFORE INSERT OR UPDATE OR DELETE ON butir_ppepp
    FOR EACH ROW EXECUTE FUNCTION jaga_butir_ppepp();

CREATE TABLE tindakan_perbaikan (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    periode_id          uuid NOT NULL REFERENCES periode(id),          -- periode asal temuan
    periode_sasaran_id  uuid REFERENCES periode(id),                   -- periode berikutnya; kosong bila belum dijadwalkan
    sumber              sumber_tindakan NOT NULL,
    evaluasi_id         uuid REFERENCES evaluasi_ppepp(id),
    standar             standar_ppepp,
    instrumen_id        uuid REFERENCES instrumen_survei(id),
    temuan              text NOT NULL CHECK (char_length(btrim(temuan)) BETWEEN 1 AND 2000),
    sasaran             sasaran_tindakan NOT NULL,
    prodi_id            uuid REFERENCES prodi(id),                     -- pemilik M1 = Kaprodi prodi ini
    tenggat             date NOT NULL,
    status              status_tindakan NOT NULL DEFAULT 'terbuka',
    hasil               text CHECK (char_length(btrim(hasil)) BETWEEN 1 AND 2000),
    dibuat_oleh         uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada         timestamptz NOT NULL DEFAULT now(),
    status_sejak        timestamptz NOT NULL DEFAULT now(),
    CHECK (CASE sumber
        WHEN 'ppepp'  THEN evaluasi_id IS NOT NULL AND standar IS NOT NULL AND instrumen_id IS NULL
        ELSE evaluasi_id IS NULL AND standar IS NULL AND instrumen_id IS NOT NULL END),
    CHECK ((sasaran = 'm1') = (prodi_id IS NOT NULL)),
    CHECK (status NOT IN ('selesai', 'ditolak') OR hasil IS NOT NULL)
);
CREATE INDEX tindakan_perbaikan_periode_idx ON tindakan_perbaikan (periode_id, status);
CREATE INDEX tindakan_perbaikan_sasaran_idx ON tindakan_perbaikan (periode_sasaran_id);

CREATE FUNCTION jaga_tindakan_perbaikan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Tindakan perbaikan tidak dapat dihapus. Tolak bila tidak jadi dikerjakan.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF (NEW.id, NEW.periode_id, NEW.periode_sasaran_id, NEW.sumber, NEW.evaluasi_id, NEW.standar, NEW.instrumen_id,
        NEW.temuan, NEW.sasaran, NEW.prodi_id, NEW.tenggat, NEW.dibuat_oleh, NEW.dibuat_pada)
       IS DISTINCT FROM
       (OLD.id, OLD.periode_id, OLD.periode_sasaran_id, OLD.sumber, OLD.evaluasi_id, OLD.standar, OLD.instrumen_id,
        OLD.temuan, OLD.sasaran, OLD.prodi_id, OLD.tenggat, OLD.dibuat_oleh, OLD.dibuat_pada) THEN
        RAISE EXCEPTION 'Isi awal tindakan perbaikan tidak dapat diubah.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status AND NOT (
           (OLD.status = 'terbuka'    AND NEW.status IN ('dikerjakan', 'ditolak'))
        OR (OLD.status = 'dikerjakan' AND NEW.status IN ('selesai', 'ditolak'))) THEN
        RAISE EXCEPTION 'Perpindahan status tindakan % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.status = OLD.status AND NEW.hasil IS DISTINCT FROM OLD.hasil THEN
        RAISE EXCEPTION 'Hasil tindakan hanya dapat diisi saat diselesaikan atau ditolak.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER tindakan_perbaikan_dijaga BEFORE UPDATE OR DELETE ON tindakan_perbaikan
    FOR EACH ROW EXECUTE FUNCTION jaga_tindakan_perbaikan();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON evaluasi_ppepp, tindakan_perbaikan TO immersion_app;
        GRANT SELECT, INSERT, UPDATE ON butir_ppepp TO immersion_app;
    END IF;
END $$;
