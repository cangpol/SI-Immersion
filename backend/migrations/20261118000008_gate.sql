-- M10 Gate dan keputusan pimpinan (irisan A): paket gate, isinya, catatan Dekan, dan penetap yang dapat dikonfigurasi.
-- Gate berlaku untuk satu periode sekaligus. Paket disusun otomatis dari data berkas; keputusan memindahkan status
-- semua berkas dalam paket lewat mesin status (irisan B). Program Readiness dan Completion menyusul bersama modul
-- pemiliknya (Program dan Pelaksanaan); nilai enum ditambahkan saat itu.

CREATE TYPE jenis_gate AS ENUM ('eligibility', 'placement');
CREATE TYPE status_paket_gate AS ENUM ('disusun', 'diajukan', 'direkomendasikan', 'ditetapkan', 'dikembalikan');

-- Delegasi penetapan belum diputuskan (spesifikasi, "Pertanyaan terbuka"): peran penetap dibaca dari sini, bukan kode.
CREATE TABLE konfigurasi_gate (
    jenis_gate    jenis_gate PRIMARY KEY,
    peran_penetap peran NOT NULL CHECK (peran_penetap IN ('rektor', 'wr_akademik')),
    diubah_oleh   uuid REFERENCES pengguna(id),
    diubah_pada   timestamptz NOT NULL DEFAULT now()
);
INSERT INTO konfigurasi_gate (jenis_gate, peran_penetap) VALUES ('eligibility', 'rektor'), ('placement', 'rektor');

CREATE TABLE paket_gate (
    id                       uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    jenis                    jenis_gate NOT NULL,
    periode_id               uuid NOT NULL REFERENCES periode(id),
    susulan                  boolean NOT NULL DEFAULT false,
    status                   status_paket_gate NOT NULL DEFAULT 'disusun',
    nomor_sk                 text UNIQUE,
    catatan_biro             text,
    disusun_oleh             uuid NOT NULL REFERENCES pengguna(id),
    disusun_pada             timestamptz NOT NULL DEFAULT now(),
    diajukan_oleh            uuid REFERENCES pengguna(id),
    diajukan_pada            timestamptz,
    -- Peran penetap dibekukan saat paket diajukan: mengubah konfigurasi tidak mengubah paket yang sedang berjalan.
    peran_penetap            peran CHECK (peran_penetap IN ('rektor', 'wr_akademik')),
    direkomendasikan_oleh    uuid REFERENCES pengguna(id),
    direkomendasikan_pada    timestamptz,
    ditetapkan_oleh          uuid REFERENCES pengguna(id),
    ditetapkan_pada          timestamptz,
    dikembalikan_oleh        uuid REFERENCES pengguna(id),
    dikembalikan_pada        timestamptz,
    alasan_pengembalian      text,
    UNIQUE (id, periode_id),
    CHECK (status <> 'ditetapkan' OR (nomor_sk IS NOT NULL AND ditetapkan_oleh IS NOT NULL AND ditetapkan_pada IS NOT NULL)),
    CHECK (status <> 'dikembalikan' OR (dikembalikan_oleh IS NOT NULL AND length(btrim(coalesce(alasan_pengembalian, ''))) > 0)),
    CHECK (status = 'disusun' OR (diajukan_oleh IS NOT NULL AND peran_penetap IS NOT NULL))
);
-- Satu paket utama per gate per periode; paket yang dikembalikan tidak lagi menghalangi, paket susulan boleh banyak.
CREATE UNIQUE INDEX paket_gate_satu_utama ON paket_gate (jenis, periode_id) WHERE NOT susulan AND status <> 'dikembalikan';
CREATE INDEX paket_gate_periode_idx ON paket_gate (periode_id, jenis, status);

-- Foreign key gabungan: berkas dalam paket pasti berasal dari periode paket.
ALTER TABLE berkas_immersion ADD CONSTRAINT berkas_id_periode_unik UNIQUE (id, periode_id);

CREATE TABLE paket_gate_berkas (
    paket_id             uuid NOT NULL,
    berkas_id            uuid NOT NULL,
    periode_id           uuid NOT NULL,
    status_saat_disusun  status_berkas NOT NULL,
    dicoret              boolean NOT NULL DEFAULT false,
    alasan_coret         text,
    PRIMARY KEY (paket_id, berkas_id),
    FOREIGN KEY (paket_id, periode_id) REFERENCES paket_gate (id, periode_id),
    FOREIGN KEY (berkas_id, periode_id) REFERENCES berkas_immersion (id, periode_id),
    CHECK (dicoret = (length(btrim(coalesce(alasan_coret, ''))) > 0))
);
CREATE INDEX paket_gate_berkas_berkas_idx ON paket_gate_berkas (berkas_id);

-- Dekan memberi catatan, bukan persetujuan: tabel ini tidak punya kolom keputusan dan hanya menerima INSERT.
CREATE TABLE catatan_dekan (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    paket_id    uuid NOT NULL REFERENCES paket_gate(id),
    fakultas    text NOT NULL,
    isi         text NOT NULL CHECK (length(btrim(isi)) > 0),
    dibuat_oleh uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX catatan_dekan_paket_idx ON catatan_dekan (paket_id);
CREATE TRIGGER catatan_dekan_append_only BEFORE UPDATE OR DELETE ON catatan_dekan
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER catatan_dekan_tanpa_truncate BEFORE TRUNCATE ON catatan_dekan
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

CREATE FUNCTION jaga_catatan_dekan() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    s status_paket_gate;
BEGIN
    SELECT status INTO s FROM paket_gate WHERE id = NEW.paket_id;
    IF s NOT IN ('diajukan', 'direkomendasikan') THEN
        RAISE EXCEPTION 'Catatan Dekan hanya dapat diberikan pada paket yang diajukan atau direkomendasikan, bukan %.', s
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER catatan_dekan_jaga BEFORE INSERT ON catatan_dekan
    FOR EACH ROW EXECUTE FUNCTION jaga_catatan_dekan();

-- Pagar terakhir paket: identitas tetap, status hanya maju (disusun, diajukan, direkomendasikan, ditetapkan; atau
-- dikembalikan dari diajukan/direkomendasikan), dan paket yang sudah ditetapkan atau dikembalikan tidak berubah lagi.
CREATE FUNCTION jaga_paket_gate() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.jenis <> OLD.jenis OR NEW.periode_id <> OLD.periode_id OR NEW.susulan <> OLD.susulan
       OR NEW.disusun_oleh <> OLD.disusun_oleh OR NEW.disusun_pada <> OLD.disusun_pada THEN
        RAISE EXCEPTION 'Identitas paket gate (jenis, periode, penyusun) tidak boleh diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status IN ('ditetapkan', 'dikembalikan') THEN
        RAISE EXCEPTION 'Paket gate yang sudah % tidak boleh diubah lagi.', OLD.status
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status AND NOT (
           (OLD.status = 'disusun'          AND NEW.status = 'diajukan')
        OR (OLD.status = 'diajukan'         AND NEW.status IN ('direkomendasikan', 'dikembalikan'))
        OR (OLD.status = 'direkomendasikan' AND NEW.status IN ('ditetapkan', 'dikembalikan'))
    ) THEN
        RAISE EXCEPTION 'Perpindahan status paket gate % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER paket_gate_jaga BEFORE UPDATE ON paket_gate
    FOR EACH ROW EXECUTE FUNCTION jaga_paket_gate();
CREATE FUNCTION tolak_hapus_paket_gate() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'Paket gate dan isinya tidak boleh dihapus; keputusan pimpinan tercatat permanen.'
        USING ERRCODE = 'insufficient_privilege';
END $$;
CREATE TRIGGER paket_gate_tanpa_hapus BEFORE DELETE ON paket_gate
    FOR EACH ROW EXECUTE FUNCTION tolak_hapus_paket_gate();
CREATE TRIGGER paket_gate_berkas_tanpa_hapus BEFORE DELETE ON paket_gate_berkas
    FOR EACH ROW EXECUTE FUNCTION tolak_hapus_paket_gate();

-- Pagar isi paket: berkas hanya masuk saat paket disusun, sesuai status yang disyaratkan jenis gatenya, dan tidak
-- boleh berada di dua paket aktif (belum dikembalikan) pada gate yang sama. Berkas dikunci lebih dulu supaya dua
-- penyusunan bersamaan tidak sama-sama lolos. Pencoretan (dicoret) hanya saat paket direkomendasikan.
CREATE FUNCTION jaga_paket_gate_berkas() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    p paket_gate%ROWTYPE;
    status_berkas_kini status_berkas;
    wajib status_berkas;
BEGIN
    SELECT * INTO p FROM paket_gate WHERE id = NEW.paket_id;
    IF TG_OP = 'INSERT' THEN
        IF p.status <> 'disusun' THEN
            RAISE EXCEPTION 'Isi paket gate hanya dapat ditambah saat paket masih disusun, bukan %.', p.status
                USING ERRCODE = 'check_violation';
        END IF;
        IF NEW.dicoret THEN
            RAISE EXCEPTION 'Berkas tidak boleh sudah dicoret saat masuk paket.' USING ERRCODE = 'check_violation';
        END IF;
        SELECT status INTO status_berkas_kini FROM berkas_immersion WHERE id = NEW.berkas_id FOR UPDATE;
        wajib := CASE p.jenis WHEN 'eligibility' THEN 'eligible'::status_berkas ELSE 'la_lengkap'::status_berkas END;
        IF status_berkas_kini <> wajib OR NEW.status_saat_disusun <> wajib THEN
            RAISE EXCEPTION 'Berkas berstatus % tidak memenuhi kriteria gate % (harus %).', status_berkas_kini, p.jenis, wajib
                USING ERRCODE = 'check_violation';
        END IF;
        IF EXISTS (
            SELECT 1 FROM paket_gate_berkas pb JOIN paket_gate pk ON pk.id = pb.paket_id
            WHERE pb.berkas_id = NEW.berkas_id AND pk.jenis = p.jenis AND pk.status <> 'dikembalikan' AND pk.id <> p.id
        ) THEN
            RAISE EXCEPTION 'Berkas ini sudah berada di paket gate % yang masih berjalan.', p.jenis
                USING ERRCODE = 'unique_violation';
        END IF;
        RETURN NEW;
    END IF;
    -- UPDATE: hanya pencoretan, pada paket yang sudah direkomendasikan.
    IF NEW.paket_id <> OLD.paket_id OR NEW.berkas_id <> OLD.berkas_id OR NEW.periode_id <> OLD.periode_id
       OR NEW.status_saat_disusun <> OLD.status_saat_disusun THEN
        RAISE EXCEPTION 'Isi paket gate tidak boleh diubah selain pencoretan.' USING ERRCODE = 'check_violation';
    END IF;
    IF p.status <> 'direkomendasikan' OR OLD.dicoret THEN
        RAISE EXCEPTION 'Pencoretan hanya dapat dilakukan sekali, pada paket yang sudah direkomendasikan.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER paket_gate_berkas_jaga BEFORE INSERT OR UPDATE ON paket_gate_berkas
    FOR EACH ROW EXECUTE FUNCTION jaga_paket_gate_berkas();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, UPDATE ON konfigurasi_gate TO immersion_app;
        GRANT SELECT, INSERT, UPDATE ON paket_gate, paket_gate_berkas TO immersion_app;
        GRANT SELECT, INSERT ON catatan_dekan TO immersion_app;
    END IF;
END $$;
