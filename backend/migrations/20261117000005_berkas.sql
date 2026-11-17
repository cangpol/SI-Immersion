-- Tabel aturan transisi: satu-satunya sumber "dari status mana, aksi apa, oleh peran siapa".
-- Diisi oleh migrasi seed; dibaca oleh workflow::jalankan_aksi.
CREATE TABLE transisi_berkas (
    id                 smallint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    dari_status        status_berkas NOT NULL,
    aksi               text NOT NULL,
    ke_status          status_berkas NOT NULL,
    peran              peran,                                -- NULL bila dijalankan sistem
    kondisi            text,                                 -- mis. jenis kasus yang menentukan pemilik
    oleh_sistem        boolean NOT NULL DEFAULT false,
    melalui_paket_gate boolean NOT NULL DEFAULT false,       -- diputuskan per angkatan, bukan per mahasiswa
    wajib_alasan       boolean NOT NULL DEFAULT false,
    CHECK (dari_status <> ke_status),
    CHECK ((peran IS NULL) = oleh_sistem)
);
-- Satu pemilik per (status, aksi, kondisi).
CREATE UNIQUE INDEX transisi_berkas_pemilik_unik
    ON transisi_berkas (dari_status, aksi, COALESCE(kondisi, ''));

CREATE TABLE berkas_immersion (
    id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    mahasiswa_id         uuid NOT NULL REFERENCES mahasiswa_siakad(id),
    periode_id           uuid NOT NULL REFERENCES periode(id),
    program_id           uuid,
    status               status_berkas NOT NULL DEFAULT 'draf',
    tahap                smallint GENERATED ALWAYS AS (
        CASE status
            WHEN 'draf' THEN 3 WHEN 'diajukan' THEN 3 WHEN 'terverifikasi' THEN 3 WHEN 'eligible' THEN 3
            WHEN 'matching' THEN 4 WHEN 'diterima_mitra' THEN 4 WHEN 'ditempatkan' THEN 4 WHEN 'la_lengkap' THEN 4
            WHEN 'berjalan' THEN 5 WHEN 'intervensi' THEN 6 WHEN 'selesai' THEN 6
            WHEN 'dinilai' THEN 7 WHEN 'direkognisi' THEN 7 WHEN 'ditutup' THEN 8
            ELSE NULL END
    ) STORED,
    dosen_pembimbing_id  uuid REFERENCES dosen(id),
    status_sejak         timestamptz NOT NULL DEFAULT now(),
    versi                integer NOT NULL DEFAULT 1,         -- penguncian optimistis
    dibuat_pada          timestamptz NOT NULL DEFAULT now(),
    diperbarui_pada      timestamptz NOT NULL DEFAULT now(),
    -- Satu Berkas per mahasiswa per periode.
    CONSTRAINT berkas_satu_per_mahasiswa_periode UNIQUE (mahasiswa_id, periode_id),
    -- Program harus berasal dari periode yang sama dengan berkas.
    FOREIGN KEY (program_id, periode_id) REFERENCES program (id, periode_id)
);
CREATE INDEX berkas_status_idx ON berkas_immersion (periode_id, status);
CREATE INDEX berkas_program_idx ON berkas_immersion (program_id);

-- Status hanya boleh bergerak lewat transisi yang terdaftar. Pagar terakhir bila ada kode yang menyimpang.
CREATE FUNCTION jaga_status_berkas() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'draf' THEN
            RAISE EXCEPTION 'Berkas baru harus berstatus draf, bukan %.', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status THEN
        IF NOT EXISTS (
            SELECT 1 FROM transisi_berkas WHERE dari_status = OLD.status AND ke_status = NEW.status
        ) THEN
            RAISE EXCEPTION 'Perpindahan status % ke % tidak terdaftar di transisi_berkas.', OLD.status, NEW.status
                USING ERRCODE = 'check_violation';
        END IF;
        NEW.status_sejak := now();
        NEW.versi := OLD.versi + 1;
    END IF;
    NEW.diperbarui_pada := now();
    RETURN NEW;
END $$;
CREATE TRIGGER berkas_jaga_status BEFORE INSERT OR UPDATE ON berkas_immersion
    FOR EACH ROW EXECUTE FUNCTION jaga_status_berkas();

CREATE TABLE dokumen_berkas (
    id                 uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id          uuid NOT NULL REFERENCES berkas_immersion(id),
    jenis              text NOT NULL,
    kunci_objek        text NOT NULL UNIQUE,                 -- nama acak di penyimpanan S3
    nama_asli          text NOT NULL,
    jenis_isi          text NOT NULL,                        -- dari magic bytes, bukan dari klien
    ukuran_byte        integer NOT NULL CHECK (ukuran_byte > 0 AND ukuran_byte <= 5242880),
    sha256             bytea NOT NULL CHECK (octet_length(sha256) = 32),
    status_verifikasi  status_verifikasi_dokumen NOT NULL DEFAULT 'menunggu',
    versi              integer NOT NULL DEFAULT 1 CHECK (versi > 0),
    diunggah_oleh      uuid NOT NULL REFERENCES pengguna(id),
    dibuat_pada        timestamptz NOT NULL DEFAULT now(),
    UNIQUE (berkas_id, jenis, versi)
);

CREATE TABLE penempatan (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    berkas_id       uuid NOT NULL REFERENCES berkas_immersion(id),
    lowongan_id     uuid NOT NULL REFERENCES lowongan(id),
    mentor_id       uuid REFERENCES pengguna(id),
    tanggal_mulai   date NOT NULL,
    tanggal_selesai date,
    status          status_penempatan NOT NULL DEFAULT 'aktif',
    alasan_tutup    text,
    ditutup_pada    timestamptz,
    dibuat_pada     timestamptz NOT NULL DEFAULT now(),
    CHECK (tanggal_selesai IS NULL OR tanggal_selesai >= tanggal_mulai),
    CHECK ((status = 'ditutup') = (ditutup_pada IS NOT NULL))
);
-- Satu Penempatan aktif per Berkas.
CREATE UNIQUE INDEX penempatan_satu_aktif_per_berkas ON penempatan (berkas_id) WHERE status = 'aktif';
CREATE INDEX penempatan_lowongan_idx ON penempatan (lowongan_id);

-- Riwayat perpindahan status semua entitas bermesin status. Hanya INSERT (lihat migrasi hak akses).
CREATE TABLE riwayat_status (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    entitas     text NOT NULL,           -- mis. 'berkas_immersion', 'program', 'lowongan'
    entitas_id  uuid NOT NULL,
    dari_status text,
    ke_status   text NOT NULL,
    aksi        text NOT NULL,
    pelaku_id   uuid REFERENCES pengguna(id),   -- NULL = sistem
    peran       peran,
    alasan      text,
    waktu       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX riwayat_status_entitas_idx ON riwayat_status (entitas, entitas_id, waktu);
