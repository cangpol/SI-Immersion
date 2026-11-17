-- Seed state machine Berkas Immersion (spesifikasi: "State machine tiap entitas", RACI, "Empat gate").
-- Kolom: dari, aksi, ke, peran (satu pemilik), kondisi, oleh_sistem, melalui_paket_gate, wajib_alasan.

INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, kondisi, oleh_sistem, melalui_paket_gate, wajib_alasan) VALUES
-- Tahap 3: pendaftaran dan kesiapan
('draf',          'ajukan',               'diajukan',       'mahasiswa',             NULL, false, false, false),
('diajukan',      'verifikasi',           'terverifikasi',  'staf_biro_immersion',   NULL, false, false, false),
('diajukan',      'kembalikan',           'draf',           'staf_biro_immersion',   NULL, false, false, true),
('terverifikasi', 'setujui_eligibilitas', 'eligible',       'kaprodi',               NULL, false, false, false),
('terverifikasi', 'kembalikan',           'draf',           'kaprodi',               NULL, false, false, true),
('terverifikasi', 'tolak',                'tidak_lolos',    'kaprodi',               NULL, false, false, true),
-- Gate Eligibility: diputuskan Rektor per angkatan lewat paket gate
('eligible',      'tetapkan_gate',        'matching',       'rektor',                NULL, false, true,  false),
('eligible',      'coret_gate',           'tidak_lolos',    'rektor',                NULL, false, true,  true),
-- Tahap 4: matching dan penempatan
('matching',       'terima_kandidat',     'diterima_mitra', 'pic_mitra',             NULL, false, false, false),
('diterima_mitra', 'tetapkan_penempatan', 'ditempatkan',    'kepala_biro_immersion', NULL, false, false, false),
('ditempatkan',    'tandatangani_la',     'la_lengkap',     'kaprodi',               NULL, false, false, false),
-- Gate Placement
('la_lengkap',    'tetapkan_gate',        'berjalan',       'rektor',                NULL, false, true,  false),
-- Tahap 5-6: pelaksanaan dan monitoring
('berjalan',      'buka_intervensi',      'intervensi',     'staf_biro_immersion',   NULL, false, false, true),
('berjalan',      'selesaikan',           'selesai',        'staf_biro_immersion',   NULL, false, false, false),
-- Gate Completion
('selesai',       'tetapkan_gate',        'dinilai',        'rektor',                NULL, false, true,  false),
-- Tahap 7-8: asesmen, rekognisi, outcome
('dinilai',       'rekognisi',            'direkognisi',    'baa',                   NULL, false, false, false),
('direkognisi',   'tutup',                'ditutup',        'staf_biro_immersion',   NULL, false, false, false);

-- Menutup intervensi dan pindah tempat: pemilik mengikuti jenis kasus (RACI, tepat satu A per jenis).
INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, kondisi, wajib_alasan)
SELECT dari, aksi, ke, p.peran::peran, p.kondisi, alasan
FROM (VALUES
    ('intervensi'::status_berkas, 'tutup_intervensi', 'berjalan'::status_berkas, false),
    ('ditempatkan',               'pindah_tempat',    'matching',                true),
    ('la_lengkap',                'pindah_tempat',    'matching',                true),
    ('intervensi',                'pindah_tempat',    'matching',                true)
) AS t(dari, aksi, ke, alasan)
CROSS JOIN (VALUES
    ('kaprodi',            'kasus_akademik'),
    ('biro_kemahasiswaan', 'kasus_nonakademik'),
    ('biro_kerja_sama',    'kasus_mitra')
) AS p(peran, kondisi);

-- Status akhir lain untuk Tahap 3 sampai 6.
INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, wajib_alasan)
SELECT s, 'mundur', 'mengundurkan_diri', 'mahasiswa', true
FROM unnest(ARRAY['draf','diajukan','terverifikasi','eligible','matching','diterima_mitra',
                  'ditempatkan','la_lengkap','berjalan','intervensi']::status_berkas[]) AS s;

INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, wajib_alasan)
SELECT s, 'batalkan', 'dibatalkan', 'kepala_biro_immersion', true
FROM unnest(ARRAY['draf','diajukan','terverifikasi','eligible','matching','diterima_mitra',
                  'ditempatkan','la_lengkap','berjalan','intervensi']::status_berkas[]) AS s;

-- Kedaluwarsa dijalankan sistem (tenggat pendaftaran terlewat).
INSERT INTO transisi_berkas (dari_status, aksi, ke_status, peran, oleh_sistem, wajib_alasan)
SELECT s, 'kedaluwarsa', 'kedaluwarsa', NULL, true, false
FROM unnest(ARRAY['draf','diajukan','terverifikasi']::status_berkas[]) AS s;
