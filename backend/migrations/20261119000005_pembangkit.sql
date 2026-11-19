-- M7 irisan E: pembangkit pengingat dan eskalasi.

-- Kasus yang dibuka sistem (tugas pemeriksa tertunggak 14 hari) membawa kunci unik agar tidak pernah dibuat dua kali.
ALTER TABLE kasus
    ADD COLUMN kunci_otomatis text,
    ADD CONSTRAINT kasus_kunci_otomatis_unik UNIQUE (kunci_otomatis),
    ADD CONSTRAINT kasus_otomatis_tanpa_pembuka CHECK (kunci_otomatis IS NULL OR dibuka_oleh IS NULL);

CREATE OR REPLACE FUNCTION jaga_kasus() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Kasus tidak dapat dihapus. Tutup kasus bila sudah selesai.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.judul, NEW.uraian, NEW.dibuka_oleh, NEW.dibuka_pada, NEW.kunci_otomatis)
       IS DISTINCT FROM (OLD.id, OLD.berkas_id, OLD.judul, OLD.uraian, OLD.dibuka_oleh, OLD.dibuka_pada, OLD.kunci_otomatis) THEN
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

-- Peringatan dini yang sedang berlaku, dicatat sejak pertama terdeteksi: dasar tenggat respons 2 hari kerja dan
-- eskalasi ke Kepala Biro. Peringatannya sendiri tetap diturunkan saat dibaca; tabel ini hanya menyimpan "sejak kapan".
CREATE TABLE peringatan_tercatat (
    id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    berkas_id       uuid NOT NULL REFERENCES berkas_immersion(id),
    jenis           text NOT NULL CHECK (jenis IN ('logbook_telat', 'nilai_formatif_rendah', 'kehadiran_rendah')),
    sejak           timestamptz NOT NULL DEFAULT now(),
    selesai_pada    timestamptz,
    dieskalasi_pada timestamptz,
    CHECK (selesai_pada IS NULL OR selesai_pada >= sejak),
    CHECK (dieskalasi_pada IS NULL OR dieskalasi_pada >= sejak)
);
-- Satu peringatan terbuka per berkas per jenis; yang sudah ditutup boleh diikuti catatan baru bila muncul lagi.
CREATE UNIQUE INDEX peringatan_tercatat_terbuka ON peringatan_tercatat (berkas_id, jenis) WHERE selesai_pada IS NULL;

CREATE FUNCTION jaga_peringatan_tercatat() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Catatan peringatan tidak dapat dihapus.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.jenis, NEW.sejak) IS DISTINCT FROM (OLD.id, OLD.berkas_id, OLD.jenis, OLD.sejak) THEN
        RAISE EXCEPTION 'Isi catatan peringatan tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.selesai_pada IS NOT NULL THEN
        RAISE EXCEPTION 'Peringatan yang sudah ditutup tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.dieskalasi_pada IS NOT NULL AND NEW.dieskalasi_pada IS DISTINCT FROM OLD.dieskalasi_pada THEN
        RAISE EXCEPTION 'Penanda eskalasi hanya boleh diisi sekali.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER peringatan_tercatat_jaga BEFORE UPDATE OR DELETE ON peringatan_tercatat
    FOR EACH ROW EXECUTE FUNCTION jaga_peringatan_tercatat();
CREATE TRIGGER peringatan_tercatat_tanpa_kosongkan BEFORE TRUNCATE ON peringatan_tercatat
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON peringatan_tercatat TO immersion_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO immersion_app;
    END IF;
END $$;
