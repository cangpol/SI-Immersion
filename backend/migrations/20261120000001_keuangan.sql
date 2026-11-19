-- M11 Keuangan. Komponen biaya per program, tagihan per berkas, dan status lunas. Status lunas hanya lahir di sini
-- (satu sumber): dikonfirmasi Biro Keuangan atau diimpor dari sistem keuangan lewat fungsi yang sama. Modul asesmen
-- dan rekognisi hanya membaca. Jumlah dalam rupiah penuh (numeric), tanpa pecahan sen.
CREATE TYPE status_tagihan AS ENUM ('belum_lunas', 'lunas');

CREATE TABLE komponen_biaya (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    program_id  uuid NOT NULL REFERENCES program(id),
    nama        text NOT NULL CHECK (char_length(nama) BETWEEN 1 AND 100),
    jumlah      numeric(14,2) NOT NULL CHECK (jumlah > 0 AND jumlah = trunc(jumlah)),
    dibuat_oleh uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada timestamptz NOT NULL DEFAULT now(),
    UNIQUE (program_id, nama)
);

-- Komponen yang sudah ditagihkan tidak boleh diubah atau dihapus: tagihan menyalin jumlahnya, tetapi komponen
-- adalah dasar "program ini punya biaya apa".
CREATE FUNCTION jaga_komponen_biaya() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM tagihan WHERE komponen_id = OLD.id) THEN
        RAISE EXCEPTION 'Komponen biaya "%" sudah ditagihkan dan tidak dapat diubah atau dihapus.', OLD.nama
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

CREATE TABLE tagihan (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id         uuid NOT NULL REFERENCES berkas_immersion(id),
    komponen_id       uuid NOT NULL REFERENCES komponen_biaya(id),
    jumlah            numeric(14,2) NOT NULL CHECK (jumlah > 0),
    status            status_tagihan NOT NULL DEFAULT 'belum_lunas',
    diterbitkan_oleh  uuid REFERENCES pengguna(id),
    diterbitkan_pada  timestamptz NOT NULL DEFAULT now(),
    dilunasi_pada     timestamptz,
    dilunasi_oleh     uuid REFERENCES pengguna(id),   -- NULL bila lunas karena impor sistem keuangan
    sumber_lunas      text CHECK (sumber_lunas IN ('konfirmasi', 'impor')),
    UNIQUE (berkas_id, komponen_id),
    CHECK ((status = 'lunas') = (dilunasi_pada IS NOT NULL AND sumber_lunas IS NOT NULL))
);
CREATE INDEX tagihan_status_idx ON tagihan (status);

CREATE TRIGGER komponen_biaya_terpakai BEFORE UPDATE OR DELETE ON komponen_biaya
    FOR EACH ROW EXECUTE FUNCTION jaga_komponen_biaya();

CREATE FUNCTION jaga_tagihan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Tagihan tidak dapat dihapus.' USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.berkas_id <> OLD.berkas_id OR NEW.komponen_id <> OLD.komponen_id OR NEW.jumlah <> OLD.jumlah THEN
        RAISE EXCEPTION 'Berkas, komponen, dan jumlah tagihan tidak dapat diubah.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF OLD.status = 'lunas' AND NEW.status <> 'lunas' THEN
        RAISE EXCEPTION 'Tagihan yang sudah lunas tidak dapat dikembalikan menjadi belum lunas.'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER tagihan_dijaga BEFORE UPDATE OR DELETE ON tagihan
    FOR EACH ROW EXECUTE FUNCTION jaga_tagihan();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON komponen_biaya, tagihan TO immersion_app;
    END IF;
END $$;
