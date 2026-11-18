-- M7 Monitoring: tiket Kasus (spesifikasi: state machine "Kasus", RACI baris 6). Satu kasus tetap satu walau dieskalasi:
-- eskalasi hanya menaikkan `tingkat`, penanggung jawab tidak berpindah. Riwayat status memakai `riwayat_status`
-- (entitas 'kasus', hanya INSERT), jadi tidak ada tabel riwayat kedua.

CREATE TYPE jenis_kasus AS ENUM ('akademik', 'nonakademik', 'mitra');
CREATE TYPE status_kasus AS ENUM ('dibuka', 'ditriase', 'ditangani', 'selesai', 'ditutup');

CREATE TABLE kasus (
    id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id            uuid NOT NULL REFERENCES berkas_immersion(id),
    jenis                jenis_kasus NOT NULL,
    tingkat              smallint NOT NULL DEFAULT 1 CHECK (tingkat IN (1, 2)),
    status               status_kasus NOT NULL DEFAULT 'dibuka',
    judul                text NOT NULL CHECK (length(btrim(judul)) BETWEEN 1 AND 120),
    uraian               text NOT NULL CHECK (length(btrim(uraian)) BETWEEN 1 AND 2000),
    dibuka_oleh          uuid REFERENCES pengguna(id),     -- kosong bila dibuka sistem
    dibuka_pada          timestamptz NOT NULL DEFAULT now(),
    penanggung_jawab_id  uuid REFERENCES pengguna(id),     -- ditetapkan saat triase, tidak berpindah
    -- Kasus ini yang memindahkan berkas ke Intervensi; hanya kasus ini yang boleh mengembalikannya.
    membuka_intervensi   boolean NOT NULL DEFAULT false,
    tindakan             text,
    status_sejak         timestamptz NOT NULL DEFAULT now(),
    CHECK ((status = 'dibuka') = (penanggung_jawab_id IS NULL)),
    CHECK (status NOT IN ('selesai', 'ditutup') OR length(btrim(coalesce(tindakan, ''))) > 0),
    CHECK (NOT membuka_intervensi OR status <> 'dibuka')
);
-- Satu kasus yang masih berjalan per berkas per jenis; kasus yang sudah ditutup boleh diikuti kasus baru.
CREATE UNIQUE INDEX kasus_satu_aktif_per_jenis ON kasus (berkas_id, jenis) WHERE status <> 'ditutup';
CREATE INDEX kasus_berkas_idx ON kasus (berkas_id);
CREATE INDEX kasus_status_idx ON kasus (status, dibuka_pada) WHERE status <> 'ditutup';

-- Pagar basis data: urutan status satu arah, isi awal tidak berubah, jenis hanya berubah saat triase, tingkat hanya naik,
-- penanggung jawab hanya ditetapkan sekali, dan tidak ada DELETE.
CREATE FUNCTION jaga_kasus() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Kasus tidak dapat dihapus. Tutup kasus bila sudah selesai.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.judul, NEW.uraian, NEW.dibuka_oleh, NEW.dibuka_pada)
       IS DISTINCT FROM (OLD.id, OLD.berkas_id, OLD.judul, OLD.uraian, OLD.dibuka_oleh, OLD.dibuka_pada) THEN
        RAISE EXCEPTION 'Isi awal kasus tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.jenis IS DISTINCT FROM OLD.jenis AND NOT (OLD.status = 'dibuka' AND NEW.status = 'ditriase') THEN
        RAISE EXCEPTION 'Jenis kasus hanya dapat diubah saat triase.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.tingkat < OLD.tingkat THEN
        RAISE EXCEPTION 'Tingkat kasus tidak dapat diturunkan.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.penanggung_jawab_id IS NOT NULL AND NEW.penanggung_jawab_id IS DISTINCT FROM OLD.penanggung_jawab_id THEN
        RAISE EXCEPTION 'Penanggung jawab kasus tidak dapat diganti. Eskalasi menaikkan tingkat, kasus tetap satu.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status AND NOT (
           (OLD.status = 'dibuka'    AND NEW.status = 'ditriase')
        OR (OLD.status = 'ditriase'  AND NEW.status = 'ditangani')
        OR (OLD.status = 'ditangani' AND NEW.status = 'selesai')
        OR (OLD.status = 'ditangani' AND NEW.status = 'ditutup')   -- pindah tempat menutup kasus langsung
        OR (OLD.status = 'selesai'   AND NEW.status = 'ditutup')) THEN
        RAISE EXCEPTION 'Perpindahan status kasus % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER kasus_jaga BEFORE UPDATE OR DELETE ON kasus
    FOR EACH ROW EXECUTE FUNCTION jaga_kasus();
CREATE TRIGGER kasus_tanpa_kosongkan BEFORE TRUNCATE ON kasus
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON kasus TO immersion_app;
    END IF;
END $$;
