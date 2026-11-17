-- Tambahan seed KHUSUS tes ujung ke ujung (frontend/e2e). Dijalankan SETELAH seeds/dev.sql pada database
-- sekali pakai `immersion_e2e`; jangan dipakai di database lain.
-- Menyiapkan satu program Internship/Co-op yang membuka pendaftaran dengan syarat dan dokumen wajib yang diketahui tes:
--   IPK >= 3,00, SKS lulus >= 80, semester >= 5; dokumen wajib: cv dan portofolio.
-- Akun dari dev.sql: mhs1 (IPK 3,75), mhs2 (3,40), mhs3 (2,95: di bawah syarat), mhs4 dan mhs5 (prodi MJ).
BEGIN;

INSERT INTO aturan_skema (skema_id, periode_id, syarat_eligibilitas, dokumen_wajib)
SELECT s.id, p.id,
       '{"ipk_minimum": 3.0, "sks_lulus_minimum": 80, "semester_minimum": 5}'::jsonb,
       '["cv", "portofolio"]'::jsonb
FROM skema s, periode p
WHERE s.jenis = 'internship_coop' AND p.nama = 'Immersion Contoh 1';

INSERT INTO program (periode_id, skema_id, aturan_skema_id, kuota, status)
SELECT a.periode_id, a.skema_id, a.id, 30, 'dibuka' FROM aturan_skema a;

COMMIT;
