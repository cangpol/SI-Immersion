-- M6 presensi foto berlokasi, irisan A: skema.
-- Presensi append-only: setelah terkirim, kolomnya tidak bisa diubah. Yang boleh berubah hanya (a) keputusan Mentor
-- sekali dari 'menunggu', dan (b) penanda foto sudah dihapus oleh tugas masa simpan. Waktu selalu dari server (now()).

-- Jadwal kerja: diisi PIC Mitra di lowongan, disalin beku ke Learning Agreement saat LA dibuat. Bentuk:
-- [{"hari": 1..7 (1 = Senin), "mulai": "08:00", "selesai": "17:00"}], jam WIB. Pemeriksaan isi ada di aplikasi.
ALTER TABLE lowongan ADD COLUMN jadwal_kerja jsonb
    CHECK (jadwal_kerja IS NULL OR (jsonb_typeof(jadwal_kerja) = 'array' AND jsonb_array_length(jadwal_kerja) > 0));
ALTER TABLE learning_agreement ADD COLUMN jadwal_kerja jsonb
    CHECK (jadwal_kerja IS NULL OR (jsonb_typeof(jadwal_kerja) = 'array' AND jsonb_array_length(jadwal_kerja) > 0));

-- Persetujuan lokasi (UU 27/2022) dicatat bersama tanda tangan mahasiswa. NOT VALID: tanda tangan lama tetap utuh
-- (tidak pernah diubah); mahasiswa yang menandatangani sebelum migrasi ini belum punya persetujuan lokasi, sehingga
-- belum bisa absen sampai LA-nya diamandemen dan ditandatangani ulang.
ALTER TABLE tanda_tangan_la ADD COLUMN persetujuan_lokasi boolean NOT NULL DEFAULT false;
ALTER TABLE tanda_tangan_la ADD CONSTRAINT tanda_tangan_la_lokasi_mahasiswa
    CHECK (urutan <> 1 OR persetujuan_lokasi) NOT VALID;

-- Isi LA dibekukan; jadwal kerja ikut dibekukan.
CREATE OR REPLACE FUNCTION jaga_status_la() RETURNS trigger LANGUAGE plpgsql AS $$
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
       OR NEW.jadwal_kerja IS DISTINCT FROM OLD.jadwal_kerja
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

CREATE TYPE jenis_presensi AS ENUM ('masuk', 'pulang');
CREATE TYPE hasil_presensi AS ENUM ('sesuai_titik', 'di_luar_titik');
CREATE TYPE konfirmasi_presensi AS ENUM ('tidak_perlu', 'menunggu', 'dikonfirmasi', 'ditolak');
CREATE TYPE jenis_izin_presensi AS ENUM ('lokasi_lain', 'sakit', 'izin');
CREATE TYPE status_izin_presensi AS ENUM ('diajukan', 'disetujui', 'ditolak');

-- Izin: Lokasi Lain (diajukan sebelum hari itu, membawa lokasi pembanding), Sakit, atau Izin (dengan bukti).
-- Diputuskan Mentor Mitra. Pemilik dan Mentor ditentukan dari penempatan, bukan dari kolom di sini.
CREATE TABLE izin_presensi (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id      uuid NOT NULL REFERENCES berkas_immersion(id),
    penempatan_id  uuid NOT NULL REFERENCES penempatan(id),
    jenis          jenis_izin_presensi NOT NULL,
    tanggal        date NOT NULL,
    keterangan     text NOT NULL CHECK (length(btrim(keterangan)) > 0),
    lokasi_nama    text,
    latitude       numeric(9,6) CHECK (latitude BETWEEN -90 AND 90),
    longitude      numeric(9,6) CHECK (longitude BETWEEN -180 AND 180),
    radius_m       integer CHECK (radius_m BETWEEN 10 AND 5000),
    kunci_bukti    text,
    status         status_izin_presensi NOT NULL DEFAULT 'diajukan',
    diajukan_oleh  uuid NOT NULL REFERENCES pengguna(id),
    diajukan_pada  timestamptz NOT NULL DEFAULT now(),
    diputuskan_oleh uuid REFERENCES pengguna(id),
    diputuskan_pada timestamptz,
    alasan         text,
    CHECK (jenis <> 'lokasi_lain'
           OR (lokasi_nama IS NOT NULL AND latitude IS NOT NULL AND longitude IS NOT NULL AND radius_m IS NOT NULL)),
    CHECK (jenis = 'lokasi_lain'
           OR (lokasi_nama IS NULL AND latitude IS NULL AND longitude IS NULL AND radius_m IS NULL)),
    CHECK (jenis = 'lokasi_lain' OR kunci_bukti IS NOT NULL),
    CHECK ((status = 'diajukan') = (diputuskan_oleh IS NULL AND diputuskan_pada IS NULL)),
    CHECK (status <> 'ditolak' OR length(btrim(coalesce(alasan, ''))) > 0)
);
-- Satu izin yang masih berlaku (diajukan atau disetujui) per penempatan per hari; yang ditolak boleh diajukan ulang.
CREATE UNIQUE INDEX izin_presensi_satu_per_hari ON izin_presensi (penempatan_id, tanggal) WHERE status <> 'ditolak';
CREATE INDEX izin_presensi_berkas_idx ON izin_presensi (berkas_id, tanggal);

CREATE TABLE presensi (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid NOT NULL REFERENCES berkas_immersion(id),
    penempatan_id    uuid NOT NULL REFERENCES penempatan(id),
    tanggal          date NOT NULL,                       -- tanggal WIB menurut waktu server
    jenis            jenis_presensi NOT NULL,
    waktu            timestamptz NOT NULL DEFAULT now(),  -- waktu server; tidak pernah dari klien
    kunci_foto       text NOT NULL,
    latitude         numeric(9,6) NOT NULL CHECK (latitude BETWEEN -90 AND 90),
    longitude        numeric(9,6) NOT NULL CHECK (longitude BETWEEN -180 AND 180),
    akurasi_m        numeric(8,2) NOT NULL CHECK (akurasi_m >= 0),
    titik_id         uuid REFERENCES titik_absen(id),     -- titik terdekat; kosong bila pembandingnya lokasi izin
    izin_id          uuid REFERENCES izin_presensi(id),   -- Izin Lokasi Lain yang dipakai sebagai pembanding
    jarak_m          numeric(10,2) CHECK (jarak_m >= 0),
    hasil            hasil_presensi NOT NULL,
    konfirmasi       konfirmasi_presensi NOT NULL,
    dikonfirmasi_oleh uuid REFERENCES pengguna(id),
    dikonfirmasi_pada timestamptz,
    alasan           text,
    foto_dihapus_pada timestamptz,                         -- diisi tugas masa simpan; metadata tetap
    UNIQUE (penempatan_id, tanggal, jenis),
    CHECK ((hasil = 'sesuai_titik') = (konfirmasi = 'tidak_perlu')),
    CHECK ((konfirmasi IN ('dikonfirmasi', 'ditolak')) = (dikonfirmasi_oleh IS NOT NULL AND dikonfirmasi_pada IS NOT NULL)),
    CHECK (konfirmasi <> 'ditolak' OR length(btrim(coalesce(alasan, ''))) > 0)
);
CREATE INDEX presensi_berkas_idx ON presensi (berkas_id, tanggal);
CREATE INDEX presensi_menunggu_idx ON presensi (penempatan_id) WHERE konfirmasi = 'menunggu';

CREATE FUNCTION jaga_presensi() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Presensi tidak dapat dihapus. Penghapusan foto hanya lewat masa simpan.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.penempatan_id, NEW.tanggal, NEW.jenis, NEW.waktu, NEW.kunci_foto, NEW.latitude,
        NEW.longitude, NEW.akurasi_m, NEW.titik_id, NEW.izin_id, NEW.jarak_m, NEW.hasil)
       IS DISTINCT FROM
       (OLD.id, OLD.berkas_id, OLD.penempatan_id, OLD.tanggal, OLD.jenis, OLD.waktu, OLD.kunci_foto, OLD.latitude,
        OLD.longitude, OLD.akurasi_m, OLD.titik_id, OLD.izin_id, OLD.jarak_m, OLD.hasil) THEN
        RAISE EXCEPTION 'Isi presensi tidak dapat diubah setelah terkirim.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.foto_dihapus_pada IS DISTINCT FROM OLD.foto_dihapus_pada
       AND (OLD.foto_dihapus_pada IS NOT NULL OR NEW.foto_dihapus_pada IS NULL) THEN
        RAISE EXCEPTION 'Penanda penghapusan foto hanya boleh diisi sekali.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.konfirmasi IS DISTINCT FROM OLD.konfirmasi THEN
        IF OLD.konfirmasi <> 'menunggu' OR NEW.konfirmasi NOT IN ('dikonfirmasi', 'ditolak') THEN
            RAISE EXCEPTION 'Perpindahan konfirmasi presensi % ke % tidak diizinkan.', OLD.konfirmasi, NEW.konfirmasi
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF NEW.dikonfirmasi_oleh IS DISTINCT FROM OLD.dikonfirmasi_oleh
       OR NEW.dikonfirmasi_pada IS DISTINCT FROM OLD.dikonfirmasi_pada
       OR NEW.alasan IS DISTINCT FROM OLD.alasan THEN
        RAISE EXCEPTION 'Keputusan presensi tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER presensi_jaga BEFORE UPDATE OR DELETE ON presensi
    FOR EACH ROW EXECUTE FUNCTION jaga_presensi();
CREATE TRIGGER presensi_tanpa_kosongkan BEFORE TRUNCATE ON presensi
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Izin: hanya keputusan sekali dari 'diajukan'; isinya tidak berubah dan tidak dihapus.
CREATE FUNCTION jaga_izin_presensi() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Izin tidak dapat dihapus.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.penempatan_id, NEW.jenis, NEW.tanggal, NEW.keterangan, NEW.lokasi_nama,
        NEW.latitude, NEW.longitude, NEW.radius_m, NEW.kunci_bukti, NEW.diajukan_oleh, NEW.diajukan_pada)
       IS DISTINCT FROM
       (OLD.id, OLD.berkas_id, OLD.penempatan_id, OLD.jenis, OLD.tanggal, OLD.keterangan, OLD.lokasi_nama,
        OLD.latitude, OLD.longitude, OLD.radius_m, OLD.kunci_bukti, OLD.diajukan_oleh, OLD.diajukan_pada) THEN
        RAISE EXCEPTION 'Isi izin tidak dapat diubah. Ajukan izin baru bila perlu.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status <> 'diajukan' OR NEW.status NOT IN ('disetujui', 'ditolak') THEN
        RAISE EXCEPTION 'Perpindahan status izin % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER izin_presensi_jaga BEFORE UPDATE OR DELETE ON izin_presensi
    FOR EACH ROW EXECUTE FUNCTION jaga_izin_presensi();
CREATE TRIGGER izin_presensi_tanpa_kosongkan BEFORE TRUNCATE ON izin_presensi
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON presensi, izin_presensi TO immersion_app;
    END IF;
END $$;
