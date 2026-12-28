-- Absen lebih sulit dimanipulasi: koordinat berasal dari peramban mahasiswa, jadi aplikasi lokasi palsu bisa lolos.
-- (a) Kode yang berganti di layar tempat magang (`modules/presensi/kode.rs`), dan (b) sebagian absen yang lolos dipilih
-- acak server untuk dicek fotonya oleh Mentor. Keduanya memakai konfirmasi Mentor yang sudah ada, bukan jalur baru.

-- Kunci pembentuk kode per mitra; hanya dibaca server dan tidak pernah dikirim ke klien. Bawaannya dihitung per baris.
ALTER TABLE mitra ADD COLUMN rahasia_absen bytea NOT NULL
    DEFAULT sha256(uuid_send(gen_random_uuid()) || uuid_send(gen_random_uuid())) CHECK (length(rahasia_absen) = 32);

-- Staf Biro dapat membebaskan lowongan yang tempatnya tidak punya layar atau berpindah-pindah.
ALTER TABLE lowongan ADD COLUMN wajib_kode_absen boolean NOT NULL DEFAULT true;

-- kode_sah: true = kode cocok, false = dikirim tanpa kode, NULL = kode tidak diwajibkan (termasuk absen lama).
ALTER TABLE presensi ADD COLUMN kode_sah boolean;
ALTER TABLE presensi ADD COLUMN dicek_acak boolean NOT NULL DEFAULT false;

-- Dulu: sesuai titik = tidak perlu konfirmasi. Sekarang absen sesuai titik tanpa kode atau yang terpilih acak juga
-- menunggu Mentor. Aturan lama dilepas menurut isinya karena namanya dibuat otomatis.
DO $$
DECLARE
    nama text;
BEGIN
    SELECT conname INTO STRICT nama FROM pg_constraint
     WHERE conrelid = 'presensi'::regclass AND contype = 'c'
       AND pg_get_constraintdef(oid) LIKE '%sesuai_titik%tidak_perlu%';
    EXECUTE format('ALTER TABLE presensi DROP CONSTRAINT %I', nama);
END $$;
ALTER TABLE presensi ADD CONSTRAINT presensi_konfirmasi_sesuai_hasil
    CHECK ((konfirmasi = 'tidak_perlu') = (hasil = 'sesuai_titik' AND kode_sah IS NOT FALSE AND NOT dicek_acak));
ALTER TABLE presensi ADD CONSTRAINT presensi_cek_acak_sah
    CHECK (NOT dicek_acak OR (hasil = 'sesuai_titik' AND kode_sah IS NOT FALSE));

CREATE OR REPLACE FUNCTION jaga_presensi() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Presensi tidak dapat dihapus. Penghapusan foto hanya lewat masa simpan.'
            USING ERRCODE = 'check_violation';
    END IF;
    IF (NEW.id, NEW.berkas_id, NEW.penempatan_id, NEW.tanggal, NEW.jenis, NEW.waktu, NEW.kunci_foto, NEW.latitude,
        NEW.longitude, NEW.akurasi_m, NEW.titik_id, NEW.izin_id, NEW.jarak_m, NEW.hasil, NEW.kode_sah, NEW.dicek_acak)
       IS DISTINCT FROM
       (OLD.id, OLD.berkas_id, OLD.penempatan_id, OLD.tanggal, OLD.jenis, OLD.waktu, OLD.kunci_foto, OLD.latitude,
        OLD.longitude, OLD.akurasi_m, OLD.titik_id, OLD.izin_id, OLD.jarak_m, OLD.hasil, OLD.kode_sah, OLD.dicek_acak) THEN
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
