-- Mesin status: aturan pengaju != penyetuju berbasis data, penanda aksi khusus modul, dan antrean notifikasi.

-- Aksi yang pelakunya TIDAK BOLEH sama dengan pelaku aksi-aksi ini pada berkas yang sama
-- (pelaku terakhir tiap aksi menurut riwayat_status). Diisi per baris transisi, bukan di kode.
ALTER TABLE transisi_berkas
    ADD COLUMN wajib_beda_dari text[] NOT NULL DEFAULT '{}',
    -- Aksi yang butuh data/validasi modul lain (shortlist mitra, LA): hanya dijalankan modul itu lewat workflow,
    -- tidak lewat endpoint publik POST /api/berkas/{id}/aksi.
    ADD COLUMN hanya_modul boolean NOT NULL DEFAULT false;

-- Rantai pendaftaran: pemeriksa kelengkapan bukan pengaju; pemutus (Kaprodi) bukan pengaju maupun pemeriksa.
UPDATE transisi_berkas SET wajib_beda_dari = ARRAY['ajukan']
 WHERE dari_status = 'diajukan' AND aksi = 'verifikasi';
UPDATE transisi_berkas SET wajib_beda_dari = ARRAY['ajukan', 'verifikasi']
 WHERE dari_status = 'terverifikasi' AND peran = 'kaprodi';

UPDATE transisi_berkas SET hanya_modul = true
 WHERE aksi IN ('terima_kandidat', 'tetapkan_penempatan', 'tandatangani_la');

-- Antrean keluar notifikasi. Pemrosesan (kirim, tampil di Inbox) dikerjakan modul lain; di sini hanya dicatat
-- dalam transaksi yang sama dengan perubahan status, sehingga tidak ada notifikasi yang hilang atau berlebih.
CREATE TABLE antrean_notifikasi (
    id                   bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    jenis                text NOT NULL,
    berkas_id            uuid NOT NULL REFERENCES berkas_immersion(id),
    penerima_peran       peran,
    penerima_pengguna_id uuid REFERENCES pengguna(id),
    pesan                text NOT NULL,
    dibuat_pada          timestamptz NOT NULL DEFAULT now(),
    diproses_pada        timestamptz,
    CHECK (num_nonnulls(penerima_peran, penerima_pengguna_id) >= 1)
);
CREATE INDEX antrean_notifikasi_belum_diproses_idx ON antrean_notifikasi (id) WHERE diproses_pada IS NULL;
CREATE INDEX antrean_notifikasi_pengguna_idx ON antrean_notifikasi (penerima_pengguna_id);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        -- Tanpa DELETE: notifikasi ditandai diproses, tidak dihapus.
        GRANT SELECT, INSERT, UPDATE ON antrean_notifikasi TO immersion_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO immersion_app;
    END IF;
END $$;
