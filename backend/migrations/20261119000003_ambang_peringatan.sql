-- M7 irisan C: ambang peringatan dini per periode. Tanpa baris, nilai bawaan di kode dipakai. Peringatannya sendiri
-- tidak disimpan: diturunkan saat dibaca dari logbook, progress report, dan presensi.
CREATE TABLE ambang_peringatan (
    periode_id            uuid PRIMARY KEY REFERENCES periode(id),
    logbook_telat_maks    smallint NOT NULL CHECK (logbook_telat_maks BETWEEN 1 AND 10),
    nilai_formatif_min    smallint NOT NULL CHECK (nilai_formatif_min BETWEEN 1 AND 100),
    kehadiran_min_persen  smallint NOT NULL CHECK (kehadiran_min_persen BETWEEN 1 AND 100),
    diubah_oleh           uuid NOT NULL REFERENCES pengguna(id),
    diubah_pada           timestamptz NOT NULL DEFAULT now()
);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON ambang_peringatan TO immersion_app;
    END IF;
END $$;
