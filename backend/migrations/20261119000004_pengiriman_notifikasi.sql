-- M7 irisan D: pekerja notifikasi. `antrean_notifikasi` tetap satu-satunya tempat kejadian dicatat; pengirimannya per
-- penerima dan per kanal dicatat terpisah supaya satu pesan tidak pernah terkirim dua kali ke orang dan kanal yang sama.

-- Notifikasi lama (sebelum pekerja ada) tidak pernah dikirim ke mana pun. Ditandai selesai agar tidak membanjiri
-- pengguna dengan pesan basi begitu pekerja pertama berjalan.
UPDATE antrean_notifikasi SET diproses_pada = now() WHERE diproses_pada IS NULL;

CREATE TYPE kanal_notifikasi AS ENUM ('email', 'whatsapp');
CREATE TYPE status_pengiriman AS ENUM ('menunggu', 'terkirim', 'gagal');

-- `tautan`: jalur di dalam aplikasi (mis. /modul/monitoring/kasus/...), kosong = beranda dan Inbox. Tidak pernah URL
-- luar atau berisi token: notifikasi hanya memberi tahu, tindakan hanya di dalam aplikasi.
-- `kunci_dedup`: pembangkit terjadwal memakainya agar kejadian yang sama tidak diantre dua kali.
ALTER TABLE antrean_notifikasi
    ADD COLUMN tautan text CHECK (tautan IS NULL OR tautan ~ '^/([A-Za-z0-9_.~-][A-Za-z0-9/_.~-]*)?$'),
    ADD COLUMN kunci_dedup text,
    ADD CONSTRAINT antrean_notifikasi_kunci_dedup_unik UNIQUE (kunci_dedup);

CREATE TABLE pengiriman_notifikasi (
    id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    notifikasi_id  bigint NOT NULL REFERENCES antrean_notifikasi(id),
    penerima_id    uuid NOT NULL REFERENCES pengguna(id),
    kanal          kanal_notifikasi NOT NULL,
    status         status_pengiriman NOT NULL DEFAULT 'menunggu',
    percobaan      smallint NOT NULL DEFAULT 0 CHECK (percobaan >= 0),
    coba_lagi_pada timestamptz NOT NULL DEFAULT now(),
    dikirim_pada   timestamptz,
    galat          text,
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    -- Satu pesan per orang per kanal, apa pun yang terjadi pada pekerja.
    CONSTRAINT pengiriman_unik UNIQUE (notifikasi_id, penerima_id, kanal),
    CHECK ((status = 'terkirim') = (dikirim_pada IS NOT NULL))
);
CREATE INDEX pengiriman_menunggu_idx ON pengiriman_notifikasi (coba_lagi_pada, id) WHERE status = 'menunggu';

-- Yang sudah terkirim atau gagal permanen tidak diubah lagi; baris tidak dihapus.
CREATE FUNCTION jaga_pengiriman() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Catatan pengiriman tidak dapat dihapus.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.notifikasi_id, NEW.penerima_id, NEW.kanal, NEW.dibuat_pada)
       IS DISTINCT FROM (OLD.id, OLD.notifikasi_id, OLD.penerima_id, OLD.kanal, OLD.dibuat_pada) THEN
        RAISE EXCEPTION 'Tujuan pengiriman tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status <> 'menunggu' THEN
        RAISE EXCEPTION 'Pengiriman yang sudah % tidak dapat diubah.', OLD.status USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER pengiriman_jaga BEFORE UPDATE OR DELETE ON pengiriman_notifikasi
    FOR EACH ROW EXECUTE FUNCTION jaga_pengiriman();
CREATE TRIGGER pengiriman_tanpa_kosongkan BEFORE TRUNCATE ON pengiriman_notifikasi
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Nomor WhatsApp opsional, diisi pemilik akun sendiri. Nomor dan persetujuannya selalu bersama (UU 27/2022):
-- tanpa persetujuan tidak ada nomor, jadi tidak ada pesan WhatsApp.
ALTER TABLE pengguna
    ADD COLUMN nomor_whatsapp text CHECK (nomor_whatsapp ~ '^\+[1-9][0-9]{7,14}$'),
    ADD COLUMN persetujuan_whatsapp_pada timestamptz,
    ADD CONSTRAINT pengguna_whatsapp_dengan_persetujuan
        CHECK ((nomor_whatsapp IS NULL) = (persetujuan_whatsapp_pada IS NULL));

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON pengiriman_notifikasi TO immersion_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO immersion_app;
    END IF;
END $$;
