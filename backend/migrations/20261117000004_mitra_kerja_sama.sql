CREATE TABLE pks (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    mitra_id         uuid NOT NULL REFERENCES mitra(id),
    nomor            text NOT NULL UNIQUE,
    ruang_lingkup    text,
    tanggal_mulai    date NOT NULL,
    tanggal_berakhir date NOT NULL,
    status           status_pks NOT NULL DEFAULT 'draf',
    versi            integer NOT NULL DEFAULT 1 CHECK (versi > 0),
    menggantikan_id  uuid REFERENCES pks(id),   -- perpanjangan = versi baru
    kunci_dokumen    text,                       -- kunci objek di penyimpanan S3
    CHECK (tanggal_berakhir > tanggal_mulai)
);
CREATE INDEX pks_mitra_idx ON pks (mitra_id);

CREATE TABLE lowongan (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    mitra_id    uuid NOT NULL REFERENCES mitra(id),
    program_id  uuid NOT NULL REFERENCES program(id),
    judul       text NOT NULL,
    deskripsi   text,
    kompetensi  text,
    kuota       integer NOT NULL CHECK (kuota > 0),
    lokasi      text,
    mentor_id   uuid REFERENCES pengguna(id),
    status      status_lowongan NOT NULL DEFAULT 'draf',
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lowongan_mitra_idx ON lowongan (mitra_id);
CREATE INDEX lowongan_program_idx ON lowongan (program_id);

-- Lowongan hanya boleh dibuat/dipublikasikan bila mitra punya PKS yang berlaku hari ini (waktu server, WIB).
CREATE FUNCTION wajibkan_pks_aktif() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pks
        WHERE mitra_id = NEW.mitra_id
          AND status = 'berlaku'
          AND (now() AT TIME ZONE 'Asia/Jakarta')::date BETWEEN tanggal_mulai AND tanggal_berakhir
    ) THEN
        RAISE EXCEPTION 'Mitra belum memiliki PKS yang berlaku. Minta Biro Kerja Sama menerbitkan atau memperpanjang PKS sebelum membuat lowongan.'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER lowongan_pks_aktif_ins BEFORE INSERT ON lowongan
    FOR EACH ROW EXECUTE FUNCTION wajibkan_pks_aktif();
CREATE TRIGGER lowongan_pks_aktif_upd BEFORE UPDATE OF status ON lowongan
    FOR EACH ROW WHEN (NEW.status = 'dipublikasikan' AND OLD.status IS DISTINCT FROM NEW.status)
    EXECUTE FUNCTION wajibkan_pks_aktif();

CREATE TABLE titik_absen (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    lowongan_id       uuid NOT NULL REFERENCES lowongan(id),
    nama              text NOT NULL,
    latitude          numeric(9,6) NOT NULL CHECK (latitude BETWEEN -90 AND 90),
    longitude         numeric(9,6) NOT NULL CHECK (longitude BETWEEN -180 AND 180),
    radius_m          integer NOT NULL DEFAULT 100 CHECK (radius_m BETWEEN 10 AND 5000),
    diverifikasi_oleh uuid REFERENCES pengguna(id),   -- Staf Biro Immersion
    diverifikasi_pada timestamptz,
    CHECK ((diverifikasi_oleh IS NULL) = (diverifikasi_pada IS NULL))
);
CREATE INDEX titik_absen_lowongan_idx ON titik_absen (lowongan_id);
