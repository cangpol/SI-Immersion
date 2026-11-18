-- M6 Pelaksanaan, irisan logbook mingguan. Satu logbook per Berkas per minggu (Senin sampai Minggu), HANYA dibuat
-- oleh mahasiswa pemilik berkas (dijaga di handler; tabel ini tidak punya kolom "dibuat atas nama").
-- Status `belum_diisi` bukan baris: ia diturunkan dari rentang penempatan (minggu tanpa baris). Jam kegiatan tidak
-- disimpan di sini: ia dihitung dari presensi saat modul presensi ada, supaya hanya ada satu sumber.
--
-- Siklus: draf -> diajukan -> dikonfirmasi_mentor -> divalidasi_pembimbing (terkunci).
-- `kembalikan` (Mentor atau Dosen, alasan wajib) -> draf; ajukan ulang selalu mulai lagi dari Mentor. Tidak ada aksi tolak.

CREATE TYPE status_logbook AS ENUM ('draf', 'diajukan', 'dikonfirmasi_mentor', 'divalidasi_pembimbing');

CREATE TABLE logbook (
    id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id              uuid NOT NULL REFERENCES berkas_immersion(id),
    penempatan_id          uuid NOT NULL REFERENCES penempatan(id),
    minggu_mulai           date NOT NULL CHECK (EXTRACT(ISODOW FROM minggu_mulai) = 1),
    status                 status_logbook NOT NULL DEFAULT 'draf',
    kendala                text NOT NULL DEFAULT '' CHECK (length(kendala) <= 3000),
    refleksi               text NOT NULL DEFAULT '' CHECK (length(refleksi) <= 3000),
    status_sejak           timestamptz NOT NULL DEFAULT now(),
    -- Pengajuan PERTAMA tidak pernah dihapus: penanda terlambat dinilai dari sini, bukan dari ajukan ulang.
    pertama_diajukan_pada  timestamptz,
    diajukan_pada          timestamptz,
    dikonfirmasi_pada      timestamptz,
    dikonfirmasi_oleh      uuid REFERENCES pengguna(id),
    divalidasi_pada        timestamptz,
    divalidasi_oleh        uuid REFERENCES pengguna(id),
    versi                  integer NOT NULL DEFAULT 1,
    dibuat_pada            timestamptz NOT NULL DEFAULT now(),
    diperbarui_pada        timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT logbook_satu_per_minggu UNIQUE (berkas_id, minggu_mulai),
    -- Penanda waktu mengikuti status; kembali ke draf mengosongkannya sehingga ajukan ulang mulai dari awal.
    CONSTRAINT logbook_penanda_sesuai_status CHECK (
        CASE status
            WHEN 'draf' THEN diajukan_pada IS NULL AND dikonfirmasi_pada IS NULL AND divalidasi_pada IS NULL
            WHEN 'diajukan' THEN diajukan_pada IS NOT NULL AND dikonfirmasi_pada IS NULL AND divalidasi_pada IS NULL
            WHEN 'dikonfirmasi_mentor' THEN diajukan_pada IS NOT NULL AND dikonfirmasi_pada IS NOT NULL
                 AND dikonfirmasi_oleh IS NOT NULL AND divalidasi_pada IS NULL
            WHEN 'divalidasi_pembimbing' THEN diajukan_pada IS NOT NULL AND dikonfirmasi_pada IS NOT NULL
                 AND dikonfirmasi_oleh IS NOT NULL AND divalidasi_pada IS NOT NULL AND divalidasi_oleh IS NOT NULL
        END
    )
);
CREATE INDEX logbook_status_idx ON logbook (status, status_sejak);
CREATE INDEX logbook_penempatan_idx ON logbook (penempatan_id);

-- Uraian kegiatan harian (satu baris per tanggal dalam minggu itu).
CREATE TABLE logbook_kegiatan (
    logbook_id uuid NOT NULL REFERENCES logbook(id),
    tanggal    date NOT NULL,
    uraian     text NOT NULL CHECK (length(btrim(uraian)) BETWEEN 1 AND 2000),
    PRIMARY KEY (logbook_id, tanggal)
);

-- CPL yang dilatih minggu itu (CPL milik prodi mahasiswa; kecocokan prodi dicek di handler).
CREATE TABLE logbook_cpl (
    logbook_id uuid NOT NULL REFERENCES logbook(id),
    cpl_id     uuid NOT NULL REFERENCES cpl(id),
    PRIMARY KEY (logbook_id, cpl_id)
);

-- Bukti kegiatan (PDF/PNG/JPEG, maksimal 5 MB, nama objek acak, hash tersimpan).
CREATE TABLE logbook_bukti (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    logbook_id    uuid NOT NULL REFERENCES logbook(id),
    kunci_objek   text NOT NULL UNIQUE,
    nama_asli     text NOT NULL,
    jenis_isi     text NOT NULL,
    ukuran_byte   integer NOT NULL CHECK (ukuran_byte > 0 AND ukuran_byte <= 5242880),
    sha256        bytea NOT NULL CHECK (octet_length(sha256) = 32),
    diunggah_oleh uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX logbook_bukti_logbook_idx ON logbook_bukti (logbook_id);

-- Pagar terakhir di basis data, bila ada kode yang menyimpang dari handler.
CREATE FUNCTION jaga_logbook() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Logbook tidak boleh dihapus.' USING ERRCODE = 'check_violation';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'draf' THEN
            RAISE EXCEPTION 'Logbook baru harus berstatus draf, bukan %.', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.penempatan_id <> OLD.penempatan_id
       OR NEW.minggu_mulai <> OLD.minggu_mulai THEN
        RAISE EXCEPTION 'Berkas, penempatan, dan minggu logbook tidak boleh diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status = 'divalidasi_pembimbing' THEN
        RAISE EXCEPTION 'Logbook yang sudah divalidasi terkunci dan tidak bisa diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status <> OLD.status AND NOT (
        (OLD.status = 'draf'                AND NEW.status = 'diajukan') OR
        (OLD.status = 'diajukan'            AND NEW.status IN ('dikonfirmasi_mentor', 'draf')) OR
        (OLD.status = 'dikonfirmasi_mentor' AND NEW.status IN ('divalidasi_pembimbing', 'draf'))
    ) THEN
        RAISE EXCEPTION 'Perpindahan status logbook dari % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    -- Isi hanya boleh berubah selagi draf.
    IF OLD.status <> 'draf' AND (NEW.kendala <> OLD.kendala OR NEW.refleksi <> OLD.refleksi) THEN
        RAISE EXCEPTION 'Isi logbook hanya bisa diubah selagi berstatus draf.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER logbook_jaga BEFORE INSERT OR UPDATE OR DELETE ON logbook
    FOR EACH ROW EXECUTE FUNCTION jaga_logbook();
CREATE TRIGGER logbook_tanpa_truncate BEFORE TRUNCATE ON logbook
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Isi turunan (kegiatan, CPL, bukti) hanya berubah selagi logbook draf; tanggal kegiatan harus di minggu itu.
CREATE FUNCTION jaga_isi_logbook() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    induk uuid;
    st    status_logbook;
    mulai date;
BEGIN
    induk := CASE WHEN TG_OP = 'DELETE' THEN OLD.logbook_id ELSE NEW.logbook_id END;
    SELECT status, minggu_mulai INTO st, mulai FROM logbook WHERE id = induk;
    IF st IS DISTINCT FROM 'draf' THEN
        RAISE EXCEPTION 'Isi logbook hanya bisa diubah selagi berstatus draf.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF TG_TABLE_NAME = 'logbook_kegiatan' AND TG_OP <> 'DELETE' THEN
        IF NEW.tanggal < mulai OR NEW.tanggal >= mulai + 7 THEN
            RAISE EXCEPTION 'Tanggal kegiatan % di luar minggu logbook ini.', NEW.tanggal
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END $$;
CREATE TRIGGER logbook_kegiatan_jaga BEFORE INSERT OR UPDATE OR DELETE ON logbook_kegiatan
    FOR EACH ROW EXECUTE FUNCTION jaga_isi_logbook();
CREATE TRIGGER logbook_cpl_jaga BEFORE INSERT OR UPDATE OR DELETE ON logbook_cpl
    FOR EACH ROW EXECUTE FUNCTION jaga_isi_logbook();
CREATE TRIGGER logbook_bukti_jaga BEFORE INSERT OR DELETE ON logbook_bukti
    FOR EACH ROW EXECUTE FUNCTION jaga_isi_logbook();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON logbook TO immersion_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON logbook_kegiatan, logbook_cpl TO immersion_app;
        GRANT SELECT, INSERT, DELETE ON logbook_bukti TO immersion_app;
    END IF;
END $$;
