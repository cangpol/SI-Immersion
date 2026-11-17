-- M5 irisan E: pindah tempat. Kandidat yang diterima harus bisa dibatalkan ketika penempatannya ditutup, supaya
-- berkas yang kembali ke Matching bisa diterima di tempat lain (satu kandidat diterima per berkas). Hanya
-- perpindahan diterima -> dibatalkan yang ditambahkan; semua perpindahan lain tetap dilarang.
ALTER TYPE status_kandidat ADD VALUE IF NOT EXISTS 'dibatalkan';

CREATE OR REPLACE FUNCTION jaga_status_kandidat() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'diajukan' THEN
            RAISE EXCEPTION 'Kandidat baru harus berstatus diajukan, bukan %.', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.lowongan_id <> OLD.lowongan_id OR NEW.program_id <> OLD.program_id THEN
        RAISE EXCEPTION 'Berkas dan lowongan sebuah kandidat tidak dapat diganti.' USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status = 'diterima' AND NEW.status::text = 'dibatalkan' THEN
        -- Keputusan mitra (siapa dan kapan) tetap; hanya status dan alasan pembatalan yang berubah.
        IF NEW.diputuskan_oleh IS DISTINCT FROM OLD.diputuskan_oleh
           OR NEW.diputuskan_pada IS DISTINCT FROM OLD.diputuskan_pada
           OR NEW.diajukan_oleh <> OLD.diajukan_oleh OR NEW.dibuat_pada <> OLD.dibuat_pada THEN
            RAISE EXCEPTION 'Pembatalan kandidat tidak boleh mengubah keputusan mitra.' USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status
       AND NOT (OLD.status = 'diajukan' AND NEW.status::text IN ('diterima', 'ditolak', 'ditarik')) THEN
        RAISE EXCEPTION 'Perpindahan status kandidat % ke % tidak diizinkan.', OLD.status, NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.status <> 'diajukan' AND NEW IS DISTINCT FROM OLD THEN
        RAISE EXCEPTION 'Kandidat yang sudah diputuskan tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
