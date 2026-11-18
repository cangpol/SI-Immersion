-- M7 irisan B: kunjungan dengan berita acara, dan progress report bulanan Mentor Mitra.

-- Notifikasi boleh tidak menyangkut satu berkas (mis. kunjungan ke mitra).
ALTER TABLE antrean_notifikasi ALTER COLUMN berkas_id DROP NOT NULL;

CREATE TYPE status_kunjungan AS ENUM ('dijadwalkan', 'selesai', 'dibatalkan');

-- Kunjungan ke satu berkas ATAU satu mitra. Ubah jadwal = batalkan lalu buat baru. Berita acara (ringkasan, temuan,
-- lampiran opsional) diisi petugas saat menyelesaikan; setelah selesai atau dibatalkan baris tidak berubah lagi.
CREATE TABLE kunjungan (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id        uuid REFERENCES berkas_immersion(id),
    mitra_id         uuid REFERENCES mitra(id),
    tanggal          date NOT NULL,
    petugas_id       uuid NOT NULL REFERENCES pengguna(id),
    tujuan           text NOT NULL CHECK (length(btrim(tujuan)) BETWEEN 1 AND 500),
    status           status_kunjungan NOT NULL DEFAULT 'dijadwalkan',
    dijadwalkan_oleh uuid NOT NULL REFERENCES pengguna(id),
    dijadwalkan_pada timestamptz NOT NULL DEFAULT now(),
    ringkasan        text CHECK (ringkasan IS NULL OR length(btrim(ringkasan)) BETWEEN 1 AND 3000),
    temuan           text CHECK (temuan IS NULL OR length(btrim(temuan)) BETWEEN 1 AND 3000),
    kunci_lampiran   text,
    nama_lampiran    text,
    jenis_lampiran   text,
    sha256_lampiran  bytea,
    selesai_pada     timestamptz,
    alasan_batal     text,
    status_sejak     timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(berkas_id, mitra_id) = 1),
    CHECK (num_nonnulls(kunci_lampiran, nama_lampiran, jenis_lampiran, sha256_lampiran) IN (0, 4)),
    CHECK (status <> 'selesai' OR (ringkasan IS NOT NULL AND selesai_pada IS NOT NULL)),
    CHECK (status = 'selesai' OR (ringkasan IS NULL AND temuan IS NULL AND selesai_pada IS NULL)),
    CHECK ((status = 'dibatalkan') = (length(btrim(coalesce(alasan_batal, ''))) > 0))
);
CREATE INDEX kunjungan_berkas_idx ON kunjungan (berkas_id) WHERE berkas_id IS NOT NULL;
CREATE INDEX kunjungan_mitra_idx ON kunjungan (mitra_id) WHERE mitra_id IS NOT NULL;
CREATE INDEX kunjungan_status_idx ON kunjungan (status, tanggal);

CREATE FUNCTION jaga_kunjungan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Kunjungan tidak dapat dihapus. Batalkan kunjungan bila tidak jadi.' USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.mitra_id, NEW.tanggal, NEW.petugas_id, NEW.tujuan, NEW.dijadwalkan_oleh, NEW.dijadwalkan_pada)
       IS DISTINCT FROM
       (OLD.id, OLD.berkas_id, OLD.mitra_id, OLD.tanggal, OLD.petugas_id, OLD.tujuan, OLD.dijadwalkan_oleh, OLD.dijadwalkan_pada) THEN
        RAISE EXCEPTION 'Jadwal kunjungan tidak dapat diubah. Batalkan lalu buat kunjungan baru.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status <> 'dijadwalkan' THEN
        RAISE EXCEPTION 'Kunjungan yang sudah % tidak dapat diubah.', OLD.status USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER kunjungan_jaga BEFORE UPDATE OR DELETE ON kunjungan
    FOR EACH ROW EXECUTE FUNCTION jaga_kunjungan();
CREATE TRIGGER kunjungan_tanpa_kosongkan BEFORE TRUNCATE ON kunjungan
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Progress report bulanan dari Mentor Mitra. Koreksi = versi baru; versi lama tidak diubah dan tidak dihapus.
CREATE TABLE progress_report (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id       uuid NOT NULL REFERENCES berkas_immersion(id),
    penempatan_id   uuid NOT NULL REFERENCES penempatan(id),
    bulan           date NOT NULL CHECK (bulan = date_trunc('month', bulan)::date),
    versi           integer NOT NULL CHECK (versi > 0),
    nilai_formatif  smallint NOT NULL CHECK (nilai_formatif BETWEEN 0 AND 100),
    ringkasan       text NOT NULL CHECK (length(btrim(ringkasan)) BETWEEN 1 AND 2000),
    catatan         text CHECK (catatan IS NULL OR length(btrim(catatan)) BETWEEN 1 AND 2000),
    diisi_oleh      uuid NOT NULL REFERENCES pengguna(id),
    diisi_pada      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (penempatan_id, bulan, versi)
);
CREATE INDEX progress_report_berkas_idx ON progress_report (berkas_id, bulan);

CREATE FUNCTION jaga_progress_report() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'Progress report tidak dapat diubah atau dihapus. Isi ulang untuk membuat versi baru.'
        USING ERRCODE = 'check_violation';
END $$;
CREATE TRIGGER progress_report_jaga BEFORE UPDATE OR DELETE ON progress_report
    FOR EACH ROW EXECUTE FUNCTION jaga_progress_report();
CREATE TRIGGER progress_report_tanpa_kosongkan BEFORE TRUNCATE ON progress_report
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON kunjungan TO immersion_app;
        GRANT SELECT, INSERT ON progress_report TO immersion_app;
    END IF;
END $$;
