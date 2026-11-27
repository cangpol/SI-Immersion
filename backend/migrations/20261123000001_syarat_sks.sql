-- Syarat dasar pendaftaran: SKS lulus minimal per periode (spesifikasi "Approval pendaftaran (syarat 80 SKS)").
-- Angka ini parameter universitas. Sengaja TIDAK ada endpoint atau layar untuk mengubahnya; perubahan angka
-- dilakukan Biro IT atas penetapan WR Akademik. Aturan Skema boleh lebih ketat, tidak boleh lebih rendah.
ALTER TABLE periode
    ADD COLUMN min_sks_lulus integer NOT NULL DEFAULT 80,
    ADD CONSTRAINT periode_min_sks_lulus_positif CHECK (min_sks_lulus > 0);

-- Nilai SKS dan IPK pada saat pengajuan terakhir yang lolos cek otomatis. Diisi workflow::jalankan_aksi dalam
-- transaksi yang sama; kosong untuk berkas yang belum pernah diajukan sejak kolom ini ada.
-- Data akademik yang berlaku tetap dibaca dari mahasiswa_siakad.
ALTER TABLE berkas_immersion
    ADD COLUMN sks_lulus_saat_ajukan smallint CHECK (sks_lulus_saat_ajukan >= 0),
    ADD COLUMN ipk_saat_ajukan numeric(3,2) CHECK (ipk_saat_ajukan BETWEEN 0 AND 4);
