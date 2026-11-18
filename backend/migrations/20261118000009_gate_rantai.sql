-- M10 Gate (irisan B): rantai keputusan. Dua penyesuaian pagar dari irisan A (CREATE OR REPLACE, migrasi lama tidak diubah):
--  1. Berkas yang dicoret pimpinan tidak lagi menghalangi paket lain. Pada Gate Placement, berkas yang dicoret tetap di
--     Tahap 4 dan masuk paket susulan, jadi ia harus boleh masuk paket baru.
--  2. Bila penetap gate adalah WR Akademik, WR yang menetapkan tidak lagi meninjau: paket boleh langsung dari
--     `diajukan` ke `ditetapkan` (pemutusnya tetap satu orang per gate). Pencoretan ikut boleh pada tahap itu.

CREATE OR REPLACE FUNCTION jaga_paket_gate() RETURNS trigger LANGUAGE plpgsql AS $$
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
    IF OLD.peran_penetap IS NOT NULL AND NEW.peran_penetap IS DISTINCT FROM OLD.peran_penetap THEN
        RAISE EXCEPTION 'Peran penetap paket gate dibekukan saat diajukan dan tidak boleh diubah.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status AND NOT (
           (OLD.status = 'disusun'          AND NEW.status = 'diajukan')
        OR (OLD.status = 'diajukan'         AND NEW.status IN ('direkomendasikan', 'dikembalikan'))
        OR (OLD.status = 'diajukan'         AND NEW.status = 'ditetapkan' AND NEW.peran_penetap = 'wr_akademik')
        OR (OLD.status = 'direkomendasikan' AND NEW.status IN ('ditetapkan', 'dikembalikan'))
    ) THEN
        RAISE EXCEPTION 'Perpindahan status paket gate % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION jaga_paket_gate_berkas() RETURNS trigger LANGUAGE plpgsql AS $$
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
            WHERE pb.berkas_id = NEW.berkas_id AND pk.jenis = p.jenis AND pk.status <> 'dikembalikan'
              AND pk.id <> p.id AND NOT pb.dicoret
        ) THEN
            RAISE EXCEPTION 'Berkas ini sudah berada di paket gate % yang masih berjalan.', p.jenis
                USING ERRCODE = 'unique_violation';
        END IF;
        RETURN NEW;
    END IF;
    -- UPDATE: hanya pencoretan, saat paket menunggu keputusan penetap.
    IF NEW.paket_id <> OLD.paket_id OR NEW.berkas_id <> OLD.berkas_id OR NEW.periode_id <> OLD.periode_id
       OR NEW.status_saat_disusun <> OLD.status_saat_disusun THEN
        RAISE EXCEPTION 'Isi paket gate tidak boleh diubah selain pencoretan.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.dicoret OR NOT (
           p.status = 'direkomendasikan' OR (p.status = 'diajukan' AND p.peran_penetap = 'wr_akademik')
       ) THEN
        RAISE EXCEPTION 'Pencoretan hanya dapat dilakukan sekali, pada paket yang menunggu keputusan penetap.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
