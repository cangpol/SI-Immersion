-- Bursa lowongan untuk mahasiswa: uang saku per bulan (rupiah; kosong = belum diumumkan mitra) dan satu aturan
-- "lowongan tayang" yang dipakai bursa, preferensi, dan rekomendasi: dipublikasikan, mitranya aktif, dan PKS-nya
-- berlaku hari ini (WIB). Tanpa pemeriksaan PKS di sini, lowongan masih bisa dipilih sampai pekerjaan harian berjalan.
ALTER TABLE lowongan ADD COLUMN uang_saku numeric(12, 0) CHECK (uang_saku >= 0);

CREATE FUNCTION lowongan_tayang(p_lowongan uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM lowongan l
        JOIN mitra m ON m.id = l.mitra_id
        JOIN pks p ON p.mitra_id = m.id
        WHERE l.id = p_lowongan AND l.status = 'dipublikasikan' AND m.status = 'aktif' AND p.status = 'berlaku'
          AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN p.tanggal_mulai AND p.tanggal_berakhir
    )
$$;
