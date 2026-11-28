-- Pengguna dan Peran (M0): akun mahasiswa otomatis saat login SSO pertama, dan pembimbing yang perannya dicabut.

-- Email dari SIAKAD (kolom CSV opsional). Dipakai hanya untuk mencocokkan login SSO pertama. Sengaja tanpa constraint
-- unik: email ganda di SIAKAD tidak boleh menggagalkan impor; login yang cocok dengan lebih dari satu baris ditolak.
ALTER TABLE mahasiswa_siakad ADD COLUMN email text CHECK (char_length(email) <= 254);
CREATE INDEX mahasiswa_siakad_email_idx ON mahasiswa_siakad (lower(email));

-- Pembimbing yang masih sah untuk mahasiswa prodi itu: data dosen dan akunnya aktif, dan peran `dosen_pembimbing`
-- di prodi tersebut berlaku sekarang. Dipakai daftar dan peringatan Kaprodi.
CREATE FUNCTION pembimbing_aktif(id_dosen uuid, di_prodi uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1
        FROM dosen d
        JOIN pengguna p ON p.id = d.pengguna_id
        JOIN peran_pengguna pp ON pp.pengguna_id = p.id AND pp.peran = 'dosen_pembimbing' AND pp.prodi_id = di_prodi
             AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
        WHERE d.id = id_dosen AND d.aktif AND p.aktif
    )
$$;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        -- Hak per KOLOM: aplikasi boleh menautkan akun ke mahasiswa (login SSO pertama). Data akademik (IPK, SKS,
        -- semester, status aktif) tetap hanya bisa ditulis role immersion_sinkron.
        GRANT UPDATE (pengguna_id) ON mahasiswa_siakad TO immersion_app;
    END IF;
END $$;
