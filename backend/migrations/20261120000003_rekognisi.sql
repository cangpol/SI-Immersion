-- M8 irisan C: rekognisi 40 SKS. Baris hanya lahir saat BAA memposting ke SIAKAD (jadi selalu terposting) dan tidak
-- pernah diubah atau dihapus. `versi` > 1 disediakan untuk Koreksi Nilai (satu-satunya jalan mengubah nilai terposting).
CREATE TABLE rekognisi (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid NOT NULL REFERENCES berkas_immersion(id),
    kode_mk          text NOT NULL CHECK (char_length(kode_mk) BETWEEN 1 AND 50),
    nama_mk          text NOT NULL CHECK (char_length(nama_mk) BETWEEN 1 AND 200),
    sks              smallint NOT NULL CHECK (sks > 0),
    nilai_angka      numeric(5,2) NOT NULL CHECK (nilai_angka BETWEEN 0 AND 100),
    nilai_huruf      text NOT NULL REFERENCES skala_nilai(huruf),
    bobot_mutu       numeric(3,2) NOT NULL CHECK (bobot_mutu BETWEEN 0 AND 4),
    versi            integer NOT NULL DEFAULT 1 CHECK (versi > 0),
    diposting_oleh   uuid NOT NULL REFERENCES pengguna(id),
    diposting_pada   timestamptz NOT NULL DEFAULT now(),
    referensi_siakad text NOT NULL CHECK (char_length(referensi_siakad) BETWEEN 1 AND 200),
    UNIQUE (berkas_id, kode_mk, versi)
);
CREATE TRIGGER rekognisi_append_only BEFORE UPDATE OR DELETE ON rekognisi
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Posting hanya lewat modul Asesmen (butuh nilai, status lunas, dan SiakadSink), bukan endpoint aksi umum.
UPDATE transisi_berkas SET hanya_modul = true WHERE aksi = 'rekognisi';

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT ON rekognisi TO immersion_app;
    END IF;
END $$;
