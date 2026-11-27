-- Kelola Mentor oleh PIC Mitra.

-- Jabatan orang di organisasinya (diisi saat PIC mengundang Mentor).
ALTER TABLE pengguna ADD COLUMN jabatan text CHECK (char_length(jabatan) <= 100);

-- Satu-satunya definisi "Mentor yang boleh dipilih dan sedang bertugas": akun mitra aktif dengan peran mentor_mitra yang
-- berlaku sekarang di mitra itu. Dipakai penetapan penempatan, aksi Mentor, layar Tim Mentor, dan peringatan Inbox.
CREATE FUNCTION mentor_aktif(orang uuid, di_mitra uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM pengguna p
        JOIN peran_pengguna pp ON pp.pengguna_id = p.id
        WHERE p.id = orang AND p.aktif AND p.tipe = 'mitra'
          AND pp.peran = 'mentor_mitra' AND pp.mitra_id = di_mitra
          AND pp.berlaku_mulai <= now() AND (pp.berlaku_sampai IS NULL OR pp.berlaku_sampai > now())
    )
$$;
