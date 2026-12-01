-- Tambahan seed KHUSUS tes SSO (frontend/e2e/13-sso.spec.ts). Dijalankan sesudah dev.sql pada database sekali pakai
-- `immersion_e2e`; jangan dipakai di database lain.
-- Dua mahasiswa aktif di cermin SIAKAD yang BELUM punya akun: satu untuk login SSO pertama, satu untuk email yang
-- belum diverifikasi IdP.
BEGIN;

INSERT INTO mahasiswa_siakad (nim, nama, prodi_id, semester, ipk, sks_lulus, status_aktif, email)
SELECT v.nim, v.nama, pr.id, 5, 3.40, 88, true, v.email
FROM (VALUES
    ('MHS-SSO-0001', 'Mahasiswa SSO Baru',          'sso.baru@contoh.upitra.test'),
    ('MHS-SSO-0002', 'Mahasiswa SSO Belum Terbukti', 'sso.belum@contoh.upitra.test')
) AS v(nim, nama, email)
JOIN prodi pr ON pr.kode = 'TI';

COMMIT;
