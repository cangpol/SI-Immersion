-- M6 Pelaksanaan, laporan berkala sesuai Aturan Skema. Slot (jenis, nomor) diturunkan dari `aturan_skema.jenis_laporan`
-- dan penempatan aktif; baris baru dibuat saat mahasiswa pemilik mengunggah (unggah = pengajuan). `belum_diunggah`
-- bukan baris. Dokumen tersimpan per versi dan tidak pernah ditimpa.
--
-- Siklus: diunggah -> diperiksa_mentor -> diterima_pembimbing (terkunci). `kembalikan` (Mentor atau Dosen, alasan wajib)
-- -> dikembalikan; mahasiswa mengunggah ulang (versi dokumen baru) -> diunggah, mulai lagi dari Mentor.

CREATE TYPE status_laporan AS ENUM ('diunggah', 'diperiksa_mentor', 'diterima_pembimbing', 'dikembalikan');

CREATE TABLE laporan (
    id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id              uuid NOT NULL REFERENCES berkas_immersion(id),
    penempatan_id          uuid NOT NULL REFERENCES penempatan(id),
    -- Disalin dari Aturan Skema saat dibuat, supaya perubahan aturan kemudian tidak mengubah laporan yang ada.
    jenis                  text NOT NULL CHECK (length(btrim(jenis)) BETWEEN 1 AND 100),
    nomor                  integer NOT NULL CHECK (nomor >= 1),
    periode_mulai          date NOT NULL,
    periode_selesai        date,
    status                 status_laporan NOT NULL DEFAULT 'diunggah',
    status_sejak           timestamptz NOT NULL DEFAULT now(),
    -- Unggahan PERTAMA tidak pernah dihapus: penanda terlambat dinilai dari sini, bukan dari unggah ulang.
    pertama_diunggah_pada  timestamptz NOT NULL DEFAULT now(),
    diperiksa_pada         timestamptz,
    diperiksa_oleh         uuid REFERENCES pengguna(id),
    diterima_pada          timestamptz,
    diterima_oleh          uuid REFERENCES pengguna(id),
    versi                  integer NOT NULL DEFAULT 1,
    dibuat_pada            timestamptz NOT NULL DEFAULT now(),
    diperbarui_pada        timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT laporan_satu_per_slot UNIQUE (berkas_id, jenis, nomor),
    CHECK (periode_selesai IS NULL OR periode_selesai >= periode_mulai),
    CONSTRAINT laporan_penanda_sesuai_status CHECK (
        CASE status
            WHEN 'diunggah' THEN diperiksa_pada IS NULL AND diterima_pada IS NULL
            WHEN 'dikembalikan' THEN diperiksa_pada IS NULL AND diterima_pada IS NULL
            WHEN 'diperiksa_mentor' THEN diperiksa_pada IS NOT NULL AND diperiksa_oleh IS NOT NULL AND diterima_pada IS NULL
            WHEN 'diterima_pembimbing' THEN diperiksa_pada IS NOT NULL AND diperiksa_oleh IS NOT NULL
                 AND diterima_pada IS NOT NULL AND diterima_oleh IS NOT NULL
        END
    )
);
CREATE INDEX laporan_status_idx ON laporan (status, status_sejak);
CREATE INDEX laporan_penempatan_idx ON laporan (penempatan_id);

CREATE TABLE laporan_dokumen (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    laporan_id    uuid NOT NULL REFERENCES laporan(id),
    versi         integer NOT NULL CHECK (versi >= 1),
    kunci_objek   text NOT NULL UNIQUE,
    nama_asli     text NOT NULL,
    jenis_isi     text NOT NULL,
    ukuran_byte   integer NOT NULL CHECK (ukuran_byte > 0 AND ukuran_byte <= 5242880),
    sha256        bytea NOT NULL CHECK (octet_length(sha256) = 32),
    diunggah_oleh uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (laporan_id, versi)
);

CREATE FUNCTION jaga_laporan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Laporan tidak boleh dihapus.' USING ERRCODE = 'check_violation';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'diunggah' THEN
            RAISE EXCEPTION 'Laporan baru harus berstatus diunggah, bukan %.', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.penempatan_id <> OLD.penempatan_id OR NEW.jenis <> OLD.jenis
       OR NEW.nomor <> OLD.nomor OR NEW.periode_mulai <> OLD.periode_mulai
       OR NEW.periode_selesai IS DISTINCT FROM OLD.periode_selesai THEN
        RAISE EXCEPTION 'Berkas, jenis, nomor, dan periode laporan tidak boleh diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status = 'diterima_pembimbing' THEN
        RAISE EXCEPTION 'Laporan yang sudah diterima terkunci dan tidak bisa diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status <> OLD.status AND NOT (
        (OLD.status = 'diunggah'         AND NEW.status IN ('diperiksa_mentor', 'dikembalikan')) OR
        (OLD.status = 'diperiksa_mentor' AND NEW.status IN ('diterima_pembimbing', 'dikembalikan')) OR
        (OLD.status = 'dikembalikan'     AND NEW.status = 'diunggah')
    ) THEN
        RAISE EXCEPTION 'Perpindahan status laporan dari % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER laporan_jaga BEFORE INSERT OR UPDATE OR DELETE ON laporan
    FOR EACH ROW EXECUTE FUNCTION jaga_laporan();
CREATE TRIGGER laporan_tanpa_truncate BEFORE TRUNCATE ON laporan
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Dokumen hanya bertambah (tidak diubah atau dihapus), dan hanya saat laporannya berstatus diunggah.
CREATE FUNCTION jaga_laporan_dokumen() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    st status_laporan;
BEGIN
    SELECT status INTO st FROM laporan WHERE id = NEW.laporan_id;
    IF st IS DISTINCT FROM 'diunggah' THEN
        RAISE EXCEPTION 'Dokumen laporan hanya bisa ditambah saat laporan berstatus diunggah.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER laporan_dokumen_jaga BEFORE INSERT ON laporan_dokumen
    FOR EACH ROW EXECUTE FUNCTION jaga_laporan_dokumen();
CREATE TRIGGER laporan_dokumen_append_only BEFORE UPDATE OR DELETE ON laporan_dokumen
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER laporan_dokumen_tanpa_truncate BEFORE TRUNCATE ON laporan_dokumen
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON laporan TO immersion_app;
        GRANT SELECT, INSERT ON laporan_dokumen TO immersion_app;
    END IF;
END $$;
