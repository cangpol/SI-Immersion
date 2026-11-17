-- M4 Pendaftaran: catatan hasil cek eligibilitas dan isian formulir pendaftaran.
-- Data akademik TIDAK disimpan di sini; selalu dibaca dari mahasiswa_siakad (satu sumber).

-- Hasil terakhir per syarat untuk satu Berkas. Dihitung sistem (workflow::prasyarat), bukan diisi pengguna.
CREATE TABLE hasil_eligibilitas (
    berkas_id    uuid NOT NULL REFERENCES berkas_immersion(id),
    kunci        text NOT NULL,
    lolos        boolean NOT NULL,
    nilai_dibaca text,
    nilai_syarat text,
    keterangan   text,
    dicek_pada   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (berkas_id, kunci)
);

-- Isian formulir (draf tersimpan otomatis). Bentuk isinya dijaga aplikasi; satu baris per Berkas.
CREATE TABLE isian_berkas (
    berkas_id       uuid PRIMARY KEY REFERENCES berkas_immersion(id),
    isi             jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(isi) = 'object'),
    diperbarui_pada timestamptz NOT NULL DEFAULT now(),
    diperbarui_oleh uuid REFERENCES pengguna(id)
);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON hasil_eligibilitas, isian_berkas TO immersion_app;
    END IF;
END $$;
