-- M6 presensi, irisan E: penghapusan bukti izin setelah masa simpan (UU 27/2022). Foto presensi sudah punya penandanya
-- (`foto_dihapus_pada`); bukti izin (data kesehatan) kini sama. Metadata izin tetap; hanya objek di penyimpanan yang
-- dihapus oleh tugas latar, dan penandanya boleh diisi sekali.
ALTER TABLE izin_presensi ADD COLUMN bukti_dihapus_pada timestamptz;
ALTER TABLE izin_presensi ADD CONSTRAINT izin_presensi_bukti_dihapus_sah
    CHECK (bukti_dihapus_pada IS NULL OR kunci_bukti IS NOT NULL);

CREATE OR REPLACE FUNCTION jaga_izin_presensi() RETURNS trigger LANGUAGE plpgsql AS $$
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
    IF NEW.bukti_dihapus_pada IS DISTINCT FROM OLD.bukti_dihapus_pada
       AND (OLD.bukti_dihapus_pada IS NOT NULL OR NEW.bukti_dihapus_pada IS NULL) THEN
        RAISE EXCEPTION 'Penanda penghapusan bukti hanya boleh diisi sekali.' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status THEN
        IF OLD.status <> 'diajukan' OR NEW.status NOT IN ('disetujui', 'ditolak') THEN
            RAISE EXCEPTION 'Perpindahan status izin % ke % tidak diizinkan.', OLD.status, NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF NEW.diputuskan_oleh IS DISTINCT FROM OLD.diputuskan_oleh
       OR NEW.diputuskan_pada IS DISTINCT FROM OLD.diputuskan_pada
       OR NEW.alasan IS DISTINCT FROM OLD.alasan THEN
        RAISE EXCEPTION 'Keputusan izin tidak dapat diubah.' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
