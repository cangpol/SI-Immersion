-- Tipe ENUM. Menambah nilai di masa depan: ALTER TYPE ... ADD VALUE (migrasi baru).

CREATE TYPE peran AS ENUM (
    'mahasiswa', 'dosen_pembimbing', 'kaprodi', 'dekan', 'pic_mitra', 'mentor_mitra',
    'staf_biro_immersion', 'kepala_biro_immersion', 'biro_kerja_sama', 'wr_akademik',
    'rektor', 'baa', 'biro_keuangan', 'biro_kemahasiswaan', 'lpm', 'biro_it'
);

-- Daftar status Berkas Immersion (spesifikasi: "State machine tiap entitas").
CREATE TYPE status_berkas AS ENUM (
    'draf', 'diajukan', 'terverifikasi', 'eligible',                -- tahap 3
    'matching', 'diterima_mitra', 'ditempatkan', 'la_lengkap',      -- tahap 4
    'berjalan', 'intervensi', 'selesai',                            -- tahap 5-6
    'dinilai', 'direkognisi', 'ditutup',                            -- tahap 7-8
    'tidak_lolos', 'kedaluwarsa', 'mengundurkan_diri', 'dibatalkan' -- status akhir lain
);

CREATE TYPE jenis_skema AS ENUM (
    'internship_coop', 'research_outreach', 'entrepreneurship', 'learning_experience'
);
CREATE TYPE status_periode AS ENUM ('direncanakan', 'berjalan', 'selesai');
CREATE TYPE status_program AS ENUM (
    'draf', 'ditinjau_prodi', 'siap_gate', 'dibuka', 'pendaftaran_ditutup',
    'berjalan', 'selesai', 'dievaluasi', 'tidak_dibuka'
);
CREATE TYPE jenis_mitra AS ENUM ('industri', 'lembaga_riset', 'desa', 'inkubator');
CREATE TYPE status_mitra AS ENUM ('diundang', 'mengisi_profil', 'diverifikasi_bks', 'aktif', 'nonaktif');
CREATE TYPE status_pks AS ENUM ('draf', 'ditandatangani', 'berlaku', 'kedaluwarsa');
CREATE TYPE status_lowongan AS ENUM ('draf', 'diajukan', 'dipublikasikan', 'penuh', 'ditutup');
CREATE TYPE status_penempatan AS ENUM ('aktif', 'ditutup');
CREATE TYPE status_verifikasi_dokumen AS ENUM ('menunggu', 'terverifikasi', 'ditolak');
CREATE TYPE tipe_akun AS ENUM ('kampus', 'mitra');
