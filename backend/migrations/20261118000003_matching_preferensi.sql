-- M5 Matching (irisan A): preferensi lowongan mahasiswa. Maksimal 3, dan lowongan harus berasal dari program
-- (skema + periode) yang sama dengan berkas; keduanya dijaga basis data, bukan hanya aplikasi.

ALTER TABLE lowongan ADD CONSTRAINT lowongan_id_program_unik UNIQUE (id, program_id);
ALTER TABLE berkas_immersion ADD CONSTRAINT berkas_id_program_unik UNIQUE (id, program_id);

CREATE TABLE preferensi (
    berkas_id   uuid NOT NULL,
    lowongan_id uuid NOT NULL,
    program_id  uuid NOT NULL,
    urutan      smallint NOT NULL CHECK (urutan BETWEEN 1 AND 3),
    dibuat_pada timestamptz NOT NULL DEFAULT now(),
    -- Paling banyak 3 baris per berkas (urutan 1 sampai 3, masing-masing sekali) dan satu lowongan sekali saja.
    PRIMARY KEY (berkas_id, urutan),
    UNIQUE (berkas_id, lowongan_id),
    FOREIGN KEY (berkas_id, program_id) REFERENCES berkas_immersion (id, program_id),
    FOREIGN KEY (lowongan_id, program_id) REFERENCES lowongan (id, program_id)
);
CREATE INDEX preferensi_lowongan_idx ON preferensi (lowongan_id);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON preferensi TO immersion_app;
    END IF;
END $$;
