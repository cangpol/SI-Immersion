CREATE TABLE jejak_audit (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    waktu       timestamptz NOT NULL DEFAULT now(),
    pelaku_id   uuid REFERENCES pengguna(id),   -- NULL = sistem
    peran       peran,
    aksi        text NOT NULL,
    entitas     text NOT NULL,
    entitas_id  uuid,
    nilai_lama  jsonb,
    nilai_baru  jsonb,
    alasan      text,
    ip          inet,
    id_permintaan text
);
CREATE INDEX jejak_audit_entitas_idx ON jejak_audit (entitas, entitas_id, waktu);
CREATE INDEX jejak_audit_pelaku_idx ON jejak_audit (pelaku_id, waktu);

-- Tabel append-only: UPDATE, DELETE, dan TRUNCATE ditolak untuk siapa pun, termasuk pemilik.
CREATE FUNCTION tolak_ubah_tabel_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'Tabel % hanya menerima INSERT; data riwayat tidak boleh diubah atau dihapus.', TG_TABLE_NAME
        USING ERRCODE = 'insufficient_privilege';
END $$;

CREATE TRIGGER riwayat_status_append_only BEFORE UPDATE OR DELETE ON riwayat_status
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER riwayat_status_tanpa_truncate BEFORE TRUNCATE ON riwayat_status
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER jejak_audit_append_only BEFORE UPDATE OR DELETE ON jejak_audit
    FOR EACH ROW EXECUTE FUNCTION tolak_ubah_tabel_append_only();
CREATE TRIGGER jejak_audit_tanpa_truncate BEFORE TRUNCATE ON jejak_audit
    FOR EACH STATEMENT EXECUTE FUNCTION tolak_ubah_tabel_append_only();

-- Hak akses. Role dibuat di luar migrasi (deploy/initdb/01-roles.sh), karena role bersifat level klaster.
-- Bila role belum ada (mis. database sekali pakai), bagian ini dilewati tanpa galat.
-- Migrasi berikutnya yang menambah tabel wajib memberi GRANT sendiri; tidak ada hak otomatis.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'immersion_app') THEN
        GRANT USAGE ON SCHEMA public TO immersion_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO immersion_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO immersion_app;

        -- Append-only
        REVOKE UPDATE, DELETE, TRUNCATE ON riwayat_status, jejak_audit FROM immersion_app;
        -- Cermin SIAKAD dan master/konfigurasi: hanya baca
        REVOKE INSERT, UPDATE, DELETE, TRUNCATE ON mahasiswa_siakad, skema, transisi_berkas FROM immersion_app;
    END IF;
END $$;
