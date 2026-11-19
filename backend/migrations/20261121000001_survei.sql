-- M9 irisan A: survei mahasiswa, survei mitra, dan tracer study. Biro menyusun instrumen per periode (draf), lalu
-- membukanya; sesudah dibuka pertanyaan dikunci. Jawaban append-only dan unik per instrumen per berkas, sehingga
-- tidak ada jawaban ganda maupun jawaban yang diubah. Responden selalu orang yang menjawab (tanpa "input atas nama").
CREATE TYPE jenis_survei AS ENUM ('mahasiswa', 'mitra', 'tracer');
CREATE TYPE tipe_pertanyaan AS ENUM ('skala', 'pilihan', 'teks');

CREATE TABLE instrumen_survei (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    periode_id  uuid NOT NULL REFERENCES periode(id),
    jenis       jenis_survei NOT NULL,
    judul       text NOT NULL CHECK (char_length(judul) BETWEEN 1 AND 150),
    dibuat_oleh uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada timestamptz NOT NULL DEFAULT now(),
    dibuka_pada timestamptz,
    dibuka_oleh uuid REFERENCES pengguna(id),
    UNIQUE (periode_id, jenis),
    CHECK ((dibuka_pada IS NULL) = (dibuka_oleh IS NULL))
);

CREATE TABLE pertanyaan_survei (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    instrumen_id  uuid NOT NULL REFERENCES instrumen_survei(id),
    urutan        integer NOT NULL CHECK (urutan > 0),
    teks          text NOT NULL CHECK (char_length(teks) BETWEEN 1 AND 500),
    tipe          tipe_pertanyaan NOT NULL,
    wajib         boolean NOT NULL DEFAULT true,
    opsi          text[],            -- hanya tipe 'pilihan'
    opsi_positif  text[],            -- opsi yang dihitung "bekerja atau lanjut studi" pada tracer
    UNIQUE (instrumen_id, urutan),
    CHECK (CASE tipe
        WHEN 'pilihan' THEN opsi IS NOT NULL AND cardinality(opsi) BETWEEN 2 AND 10
                            AND (opsi_positif IS NULL OR opsi_positif <@ opsi)
        ELSE opsi IS NULL AND opsi_positif IS NULL END)
);

-- Instrumen: hanya boleh dibuka sekali; identitasnya tidak berubah. Pertanyaan: hanya boleh berubah selama draf.
CREATE FUNCTION jaga_instrumen_survei() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.periode_id <> OLD.periode_id OR NEW.jenis <> OLD.jenis OR NEW.judul <> OLD.judul
       OR NEW.dibuat_oleh <> OLD.dibuat_oleh OR NEW.dibuat_pada <> OLD.dibuat_pada THEN
        RAISE EXCEPTION 'Periode, jenis, dan judul instrumen tidak dapat diubah.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF OLD.dibuka_pada IS NOT NULL AND NEW.dibuka_pada IS DISTINCT FROM OLD.dibuka_pada THEN
        RAISE EXCEPTION 'Instrumen sudah dibuka dan tidak dapat dibuka ulang atau ditutup kembali.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER instrumen_survei_dijaga BEFORE UPDATE ON instrumen_survei
    FOR EACH ROW EXECUTE FUNCTION jaga_instrumen_survei();

CREATE FUNCTION jaga_pertanyaan_survei() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE id_instrumen uuid; dibuka timestamptz;
BEGIN
    id_instrumen := CASE WHEN TG_OP = 'INSERT' THEN NEW.instrumen_id ELSE OLD.instrumen_id END;
    SELECT dibuka_pada INTO dibuka FROM instrumen_survei WHERE id = id_instrumen;
    IF dibuka IS NOT NULL THEN
        RAISE EXCEPTION 'Instrumen sudah dibuka; pertanyaannya terkunci agar semua jawaban memakai pertanyaan yang sama.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'UPDATE' AND NEW.instrumen_id <> OLD.instrumen_id THEN
        RAISE EXCEPTION 'Pertanyaan tidak dapat dipindah ke instrumen lain.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER pertanyaan_survei_dijaga BEFORE INSERT OR UPDATE OR DELETE ON pertanyaan_survei
    FOR EACH ROW EXECUTE FUNCTION jaga_pertanyaan_survei();

CREATE TABLE jawaban_survei (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    instrumen_id uuid NOT NULL REFERENCES instrumen_survei(id),
    berkas_id    uuid NOT NULL REFERENCES berkas_immersion(id),
    responden_id uuid NOT NULL REFERENCES pengguna(id),
    peran        peran NOT NULL,
    dikirim_pada timestamptz NOT NULL DEFAULT now(),
    UNIQUE (instrumen_id, berkas_id)
);
CREATE INDEX jawaban_survei_berkas_idx ON jawaban_survei (berkas_id);

CREATE TABLE jawaban_butir (
    jawaban_id    uuid NOT NULL REFERENCES jawaban_survei(id),
    pertanyaan_id uuid NOT NULL REFERENCES pertanyaan_survei(id),
    skala         smallint CHECK (skala BETWEEN 1 AND 5),
    pilihan       text,
    teks          text CHECK (char_length(teks) <= 2000),
    PRIMARY KEY (jawaban_id, pertanyaan_id),
    CHECK (num_nonnulls(skala, pilihan, teks) = 1)
);

CREATE TRIGGER jawaban_survei_append_only BEFORE UPDATE OR DELETE ON jawaban_survei
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER jawaban_butir_append_only BEFORE UPDATE OR DELETE ON jawaban_butir
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Jawaban hanya untuk instrumen yang sudah dibuka; butir hanya untuk pertanyaan dari instrumen yang sama.
CREATE FUNCTION jaga_jawaban_survei() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE dibuka timestamptz;
BEGIN
    SELECT dibuka_pada INTO dibuka FROM instrumen_survei WHERE id = NEW.instrumen_id;
    IF dibuka IS NULL THEN
        RAISE EXCEPTION 'Instrumen belum dibuka, jadi belum dapat dijawab.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER jawaban_survei_dijaga BEFORE INSERT ON jawaban_survei
    FOR EACH ROW EXECUTE FUNCTION jaga_jawaban_survei();

CREATE FUNCTION jaga_jawaban_butir() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM jawaban_survei j JOIN pertanyaan_survei q ON q.instrumen_id = j.instrumen_id
                    WHERE j.id = NEW.jawaban_id AND q.id = NEW.pertanyaan_id) THEN
        RAISE EXCEPTION 'Pertanyaan bukan bagian dari instrumen yang dijawab.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER jawaban_butir_dijaga BEFORE INSERT ON jawaban_butir
    FOR EACH ROW EXECUTE FUNCTION jaga_jawaban_butir();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE ON instrumen_survei TO immersion_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON pertanyaan_survei TO immersion_app;
        GRANT SELECT, INSERT ON jawaban_survei, jawaban_butir TO immersion_app;
    END IF;
END $$;
