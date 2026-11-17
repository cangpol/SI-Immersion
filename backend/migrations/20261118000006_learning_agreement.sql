-- M5 irisan D: Learning Agreement (LA) digital tiga pihak.
-- LA dibangkitkan dari templat Aturan Skema saat penempatan ditetapkan, lalu ditandatangani berurutan:
-- mahasiswa (1), PIC Mitra (2), Kaprodi (3). Amandemen = versi baru lewat urutan yang sama; versi lama baru
-- diarsipkan ketika versi baru Berlaku. Tanda tangan di sini adalah persetujuan elektronik internal
-- (siapa, kapan, hash isi); integrasi tanda tangan elektronik resmi belum ada.

CREATE TYPE status_la AS ENUM ('draf', 'ttd_mahasiswa', 'ttd_mitra', 'berlaku', 'diarsipkan');

CREATE TABLE learning_agreement (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    penempatan_id    uuid NOT NULL REFERENCES penempatan(id),
    versi            integer NOT NULL CHECK (versi > 0),
    status           status_la NOT NULL DEFAULT 'draf',
    isi              text NOT NULL CHECK (length(btrim(isi)) > 0),
    hash_isi         bytea NOT NULL CHECK (octet_length(hash_isi) = 32),
    cpl              jsonb NOT NULL,
    mata_kuliah      jsonb NOT NULL,
    alasan_amandemen text,
    dibuat_oleh      uuid REFERENCES pengguna(id),   -- NULL = sistem (LA pertama dari penetapan penempatan)
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    berlaku_pada     timestamptz,
    UNIQUE (penempatan_id, versi),
    CHECK ((status IN ('berlaku', 'diarsipkan')) = (berlaku_pada IS NOT NULL)),
    CHECK (versi = 1 OR length(btrim(coalesce(alasan_amandemen, ''))) > 0)
);
-- Satu LA berlaku dan satu LA yang sedang berjalan per penempatan.
CREATE UNIQUE INDEX la_satu_berlaku ON learning_agreement (penempatan_id) WHERE status = 'berlaku';
CREATE UNIQUE INDEX la_satu_berjalan ON learning_agreement (penempatan_id)
    WHERE status IN ('draf', 'ttd_mahasiswa', 'ttd_mitra');

CREATE TABLE tanda_tangan_la (
    la_id                    uuid NOT NULL REFERENCES learning_agreement(id),
    urutan                   smallint NOT NULL CHECK (urutan BETWEEN 1 AND 3),
    penandatangan_id         uuid NOT NULL REFERENCES pengguna(id),
    peran                    peran NOT NULL,
    waktu                    timestamptz NOT NULL DEFAULT now(),
    hash_isi                 bytea NOT NULL CHECK (octet_length(hash_isi) = 32),
    persetujuan_data_pribadi boolean NOT NULL DEFAULT false,
    PRIMARY KEY (la_id, urutan),
    -- Mahasiswa menyetujui pemrosesan data pribadinya (UU 27/2022) saat menandatangani.
    CHECK (urutan <> 1 OR persetujuan_data_pribadi),
    CHECK ((urutan = 1 AND peran = 'mahasiswa') OR (urutan = 2 AND peran = 'pic_mitra') OR (urutan = 3 AND peran = 'kaprodi'))
);

-- Pagar terakhir urutan tanda tangan, bila ada kode yang menyimpang: urutan n hanya sesudah n-1, pada status LA
-- yang sesuai, dan atas isi yang sama persis dengan yang tersimpan (hash).
CREATE FUNCTION jaga_tanda_tangan_la() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    la learning_agreement%ROWTYPE;
    status_wajib status_la;
BEGIN
    SELECT * INTO la FROM learning_agreement WHERE id = NEW.la_id;
    status_wajib := CASE NEW.urutan WHEN 1 THEN 'draf' WHEN 2 THEN 'ttd_mahasiswa' ELSE 'ttd_mitra' END;
    IF la.status IS DISTINCT FROM status_wajib THEN
        RAISE EXCEPTION 'Tanda tangan urutan % tidak dapat dibubuhkan saat LA berstatus %.', NEW.urutan, la.status
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.urutan > 1 AND NOT EXISTS (
        SELECT 1 FROM tanda_tangan_la WHERE la_id = NEW.la_id AND urutan = NEW.urutan - 1
    ) THEN
        RAISE EXCEPTION 'Tanda tangan urutan % menunggu urutan %.', NEW.urutan, NEW.urutan - 1
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.hash_isi <> la.hash_isi THEN
        RAISE EXCEPTION 'Isi yang ditandatangani tidak sama dengan isi LA.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER tanda_tangan_la_jaga BEFORE INSERT ON tanda_tangan_la
    FOR EACH ROW EXECUTE FUNCTION jaga_tanda_tangan_la();

-- Tanda tangan tidak pernah diubah atau dihapus, oleh siapa pun.
CREATE FUNCTION tolak_ubah_tanda_tangan_la() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'Tanda tangan LA tidak dapat diubah atau dihapus.' USING ERRCODE = 'check_violation';
END $$;
CREATE TRIGGER tanda_tangan_la_tetap BEFORE UPDATE OR DELETE ON tanda_tangan_la
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tanda_tangan_la();

-- Isi LA dibekukan saat dibuat; status hanya maju sesuai urutan dan hanya bila tanda tangannya sudah ada.
CREATE FUNCTION jaga_status_la() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    urutan_wajib smallint;
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'draf' THEN
            RAISE EXCEPTION 'LA baru harus berstatus draf, bukan %.', NEW.status USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.penempatan_id <> OLD.penempatan_id OR NEW.versi <> OLD.versi OR NEW.isi <> OLD.isi
       OR NEW.hash_isi <> OLD.hash_isi OR NEW.cpl <> OLD.cpl OR NEW.mata_kuliah <> OLD.mata_kuliah
       OR NEW.alasan_amandemen IS DISTINCT FROM OLD.alasan_amandemen
       OR NEW.dibuat_oleh IS DISTINCT FROM OLD.dibuat_oleh THEN
        RAISE EXCEPTION 'Isi Learning Agreement tidak dapat diubah. Buat amandemen sebagai versi baru.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS NOT DISTINCT FROM OLD.status THEN
        RAISE EXCEPTION 'Tidak ada perubahan status LA yang sah.' USING ERRCODE = 'check_violation';
    END IF;
    urutan_wajib := CASE
        WHEN OLD.status = 'draf' AND NEW.status = 'ttd_mahasiswa' THEN 1
        WHEN OLD.status = 'ttd_mahasiswa' AND NEW.status = 'ttd_mitra' THEN 2
        WHEN OLD.status = 'ttd_mitra' AND NEW.status = 'berlaku' THEN 3
        WHEN OLD.status = 'berlaku' AND NEW.status = 'diarsipkan' THEN 0
        ELSE NULL END;
    IF urutan_wajib IS NULL THEN
        RAISE EXCEPTION 'Perpindahan status LA % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    IF urutan_wajib > 0 AND NOT EXISTS (
        SELECT 1 FROM tanda_tangan_la WHERE la_id = NEW.id AND urutan = urutan_wajib
    ) THEN
        RAISE EXCEPTION 'LA belum memiliki tanda tangan urutan % untuk berpindah ke %.', urutan_wajib, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER la_jaga_status BEFORE INSERT OR UPDATE ON learning_agreement
    FOR EACH ROW EXECUTE FUNCTION jaga_status_la();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON learning_agreement TO immersion_app;
        GRANT SELECT, INSERT ON tanda_tangan_la TO immersion_app;
    END IF;
END $$;
