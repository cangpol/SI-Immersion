-- Tolak oleh Staf Biro Immersion pada verifikasi kelengkapan (spesifikasi "Approval pendaftaran", langkah 3). Hanya untuk
-- alasan yang tidak bisa diperbaiki; yang masih bisa diperbaiki memakai `kembalikan`. Alasan wajib, dan seperti
-- `verifikasi`, pelakunya bukan pengaju.
INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, wajib_alasan, wajib_beda_dari)
VALUES ('diajukan', 'tolak', 'tidak_lolos', 'staf_biro_immersion', true, ARRAY['ajukan']);
