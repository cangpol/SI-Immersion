# Urutan Prompt Claude Code: Portal Immersion UPITRA

Prompt di bawah ini dipakai berurutan di Claude Code (VS Code). Satu prompt = satu sesi kerja = satu commit atau pull request. Jangan loncat urutan, karena prompt berikutnya bergantung pada hasil sebelumnya.

## Persiapan (sekali saja)

1. Pasang: Git, Rust stable (`rustup`), Node.js 20 LTS atau lebih baru, Docker Desktop, dan `sqlx-cli` (`cargo install sqlx-cli --no-default-features --features rustls,postgres`).
2. Pasang ekstensi **Claude Code** di VS Code, lalu login.
3. Buat folder proyek baru, misalnya `D:\Projects\immersion-upitra`, lalu salin ke dalamnya:
   - `CLAUDE.md` (dari paket ini) ke akar folder. Claude Code membacanya otomatis di setiap sesi.
   - folder `docs/` berisi `spesifikasi.md`.
4. Jalankan `git init` dan buat commit pertama berisi kedua file itu.
5. Buka folder di VS Code, buka panel Claude Code.

## Cara memakai

- Tempel satu prompt, lalu aktifkan **Plan Mode** (Shift+Tab sampai muncul "plan mode") supaya Claude menyusun rencana dulu. Baca rencananya, koreksi bila perlu, baru setujui.
- Setelah selesai, minta Claude menjalankan tes, lalu periksa hasilnya di browser. Commit sebelum lanjut ke prompt berikutnya.
- Bila sesi sudah panjang, jalankan `/clear` sebelum prompt berikutnya. Konteks penting ada di `CLAUDE.md` dan `docs/`, jadi tidak hilang.
- Bila Claude mengusulkan sesuatu yang membuat jalur ganda, tolak dan rujuk ke "Aturan utama: satu jalur" di `CLAUDE.md`.

---

## Prompt 1: kerangka monorepo

```
Baca CLAUDE.md dan bagian "Ringkasan dan prinsip satu jalur" di docs/spesifikasi.md.

Buat kerangka monorepo sesuai struktur di CLAUDE.md:
- backend/: proyek Rust (Axum, Tokio, SQLx postgres, serde, tracing, utoipa) dengan endpoint GET /api/health dan GET /api/ready (cek koneksi DB).
- frontend/: React 19 + Vite + TypeScript strict + Tailwind + React Router + TanStack Query, satu halaman kosong yang memanggil /api/health.
- deploy/docker-compose.dev.yml: PostgreSQL 17 dan MinIO untuk pengembangan lokal, dengan volume dan healthcheck.
- .env.example untuk backend dan frontend (tanpa nilai rahasia), .gitignore, README singkat cara menjalankan.
- .github/workflows/ci.yml: cargo fmt --check, clippy -D warnings, cargo test, cargo audit, npm ci, tsc, lint, build.

Selesai bila: docker compose up, cargo run, dan npm run dev berjalan, dan halaman frontend menampilkan status backend "sehat".
```

## Prompt 2: skema database inti

```
Baca bagian "Data model", "State machine tiap entitas", dan "Rincian M6: presensi foto berlokasi" di docs/spesifikasi.md.

Buat migrasi SQLx untuk tabel inti: pengguna, peran_pengguna (peran + cakupan + masa berlaku), sesi, prodi, cpl, pemetaan_sks, mahasiswa_siakad (cermin SIAKAD, read-only untuk aplikasi), dosen, periode, skema, aturan_skema (versi, dikunci per periode), program, mitra, pks, lowongan, titik_absen, berkas_immersion, dokumen_berkas, transisi_berkas, riwayat_status, jejak_audit.

Ketentuan:
- status sebagai ENUM sesuai daftar status Berkas di spesifikasi.
- UNIQUE (mahasiswa_id, periode_id) di berkas_immersion; unique partial index satu penempatan aktif per berkas (siapkan tabel penempatan juga).
- lowongan hanya bisa dibuat bila PKS mitra aktif (constraint atau trigger).
- dua role database: immersion_migrator (pemilik) dan immersion_app (tanpa UPDATE/DELETE pada riwayat_status dan jejak_audit).
- seed tabel transisi_berkas dari state machine di spesifikasi, lengkap dengan peran yang boleh melakukan tiap transisi. Tampilkan tabel transisinya ke saya untuk dicek sebelum ditulis.
- seed data contoh: 2 prodi, 1 periode, 4 skema, 2 mitra dengan koordinat, 5 mahasiswa, akun untuk setiap peran.

Selesai bila: sqlx migrate run bersih dari database kosong, dan ada tes yang membuktikan berkas kedua untuk mahasiswa dan periode yang sama ditolak.
```

## Prompt 3: fondasi backend

```
Baca CLAUDE.md bagian Keamanan.

Bangun fondasi backend:
- config.rs dari variabel lingkungan, gagal start dengan pesan jelas bila ada yang kurang.
- AppError dengan format { "kode", "pesan" } berbahasa Indonesia dan kode HTTP yang tepat.
- middleware: request id, tracing, batas ukuran body, CORS hanya untuk origin frontend, header keamanan (HSTS, CSP, X-Content-Type-Options, Referrer-Policy), pembatasan laju (tower_governor).
- modul audit: setiap request yang mengubah data mencatat siapa, kapan, aksi, entitas, nilai lama dan baru ke jejak_audit.
- dokumen OpenAPI di /api/docs/openapi.json dengan utoipa, dan skrip npm run gen:api di frontend untuk membangkitkan klien TypeScript.

Selesai bila: tes integrasi (#[sqlx::test]) untuk format galat dan pencatatan audit lulus.
```

## Prompt 4: autentikasi dan otorisasi

```
Baca bagian "Peran dan hak akses" di docs/spesifikasi.md dan bagian Keamanan di CLAUDE.md.

Implementasikan:
- login SSO kampus via OpenID Connect (konfigurasi issuer, client id, secret dari env). Karena SSO kampus belum tersedia, buat juga mode login pengembangan yang HANYA aktif bila APP_ENV=development, dan pastikan mati di production.
- login akun mitra: email + kata sandi Argon2id + OTP email, kunci 15 menit setelah 5 gagal.
- sesi di tabel sesi, cookie HttpOnly Secure SameSite=Lax 8 jam, logout menghapus sesi, token CSRF untuk request non-GET.
- extractor Pengguna yang memuat peran dan cakupan, plus helper wajib_peran(...) dan wajib_dalam_cakupan(...).
- endpoint GET /api/saya (profil, peran, cakupan, menu yang boleh dilihat).

Selesai bila: tes membuktikan mahasiswa A tidak bisa membaca data mahasiswa B, Kaprodi prodi X tidak bisa membaca berkas prodi Y, dan mode login pengembangan menolak bila APP_ENV=production.
```

## Prompt 5: mesin status (workflow)

```
Baca bagian "State machine tiap entitas" dan "Workflow persetujuan dan 4 gate" di docs/spesifikasi.md.

Buat modul backend/src/workflow:
- enum Aksi (ajukan, verifikasi, validasi_akademik, kembalikan, tolak, mundur, ...) dan pemetaan aksi -> status tujuan berdasarkan status saat ini.
- fungsi jalankan_aksi(db, pengguna, berkas_id, aksi, alasan) dalam satu transaksi: kunci baris (FOR UPDATE), cek cakupan, cek tabel transisi_berkas, cek alasan wajib untuk kembalikan/tolak, cek pengaju != penyetuju, panggil periksa_prasyarat dari aturan_skema, ubah status, tulis riwayat_status, antre notifikasi.
- endpoint POST /api/berkas/{id}/aksi dan GET /api/berkas/{id} yang mengembalikan aksi_tersedia untuk pengguna saat ini.
- TIDAK ada endpoint yang menerima field status secara langsung.

Selesai bila: ada tes tabel (table-driven) untuk setiap baris transisi: sah -> 200, urutan salah -> 409, peran salah -> 403, di luar cakupan -> 403, alasan kosong -> 422.
```

## Prompt 6: fondasi frontend dan desain biru-putih

```
Baca CLAUDE.md bagian Desain dan Bahasa, serta bagian "Dashboard dan laporan" di docs/spesifikasi.md.

Bangun fondasi frontend:
- token warna biru-putih sebagai variabel CSS + tema Tailwind, font Plus Jakarta Sans dan Inter.
- komponen ui: Button (primary, outline, ghost, danger), Card, Table dengan pencarian dan paginasi, StatusBadge (teks + ikon), Stepper 8 tahap, ConfirmDialog, Toast dengan Urungkan, EmptyState, FormField dengan pesan galat.
- layout: sidebar navy untuk desktop, bottom navigation untuk HP (khusus mahasiswa), header dengan nama dan peran.
- halaman login (tombol "Masuk dengan SSO Kampus" + tab akun mitra).
- halaman Beranda per peran: Inbox tugas (dari endpoint /api/inbox yang juga dibuat sekarang) di atas, ringkasan di bawah. Menu hanya yang diizinkan /api/saya.
- semua data lewat TanStack Query dan klien hasil gen:api.

Selesai bila: tampilan rapi di lebar 375 px dan 1440 px, kontras lolos WCAG AA, navigasi bisa dipakai dengan keyboard. Tunjukkan tangkapan layar atau jelaskan hasilnya.
```

## Prompt 7: Program, Aturan Skema, dan Mitra (M2, M3)

```
Baca bagian "Empat skema, satu alur", modul M2 dan M3, dan baris RACI terkait di docs/spesifikasi.md.

Implementasikan backend + frontend:
- Biro Immersion mengelola Periode, Program per skema, kuota, dan Aturan Skema (syarat eligibilitas, dokumen wajib, templat LA, jenis laporan + frekuensi, rubrik + bobot). Aturan Skema berversi dan terkunci setelah Gate Program Readiness.
- Biro Kerja Sama: registrasi dan verifikasi mitra, PKS dengan tanggal berakhir, peringatan 90 hari sebelum kedaluwarsa.
- PIC Mitra: kelola lowongan/proyek dan titik absen di peta (Leaflet, klik untuk menandai, radius default 100 m); Staf Biro memverifikasi sebelum lowongan terbit.

Selesai bila: tes membuktikan Aturan Skema yang terkunci tidak bisa diubah dan lowongan tidak bisa dibuat untuk mitra dengan PKS kedaluwarsa.
```

## Prompt 8: pendaftaran dan eligibilitas (M4)

```
Baca modul M4, bagian Tahap 3, dan baris "Pendaftaran mahasiswa" di rantai persetujuan pada docs/spesifikasi.md.

Implementasikan:
- tugas sinkron SIAKAD di backend/src/jobs: untuk sekarang impor CSV terjadwal dari folder yang dikonfigurasi (format kolom ditulis di README), dengan antarmuka trait SiakadSource supaya nanti bisa diganti API.
- halaman mahasiswa "Daftar Immersion": data akademik tampil terkunci dari mahasiswa_siakad, pilih satu Program (skema), isi formulir dan dokumen sesuai Aturan Skema, simpan draf otomatis, tombol Ajukan.
- cek eligibilitas otomatis dari Aturan Skema, hasil per syarat disimpan dan ditampilkan.
- antrean Staf Biro (verifikasi kelengkapan) dan antrean Kaprodi (validasi akademik), semuanya lewat POST /api/berkas/{id}/aksi.
- unggah dokumen ke MinIO sesuai aturan unggah di CLAUDE.md.

Selesai bila: tes ujung ke ujung (Playwright) dari mahasiswa mendaftar sampai berstatus eligible lulus, dan tidak ada isian IPK/SKS yang bisa diketik mahasiswa.
```

## Prompt 9: matching, penempatan, Learning Agreement (M5)

```
Baca modul M5 dan bagian Tahap 4 di docs/spesifikasi.md.

Implementasikan:
- mahasiswa eligible memilih maksimal 3 preferensi lowongan sesuai skema programnya.
- rekomendasi kecocokan sederhana (minat, kompetensi, CPL) untuk Staf Biro; shortlist dikirim ke PIC Mitra.
- PIC Mitra menerima/menolak kandidat; Kepala Biro menetapkan penempatan (setelah catatan Kaprodi soal CPL).
- LA digital dibangkitkan otomatis dari templat skema, ditandatangani berurutan: mahasiswa, PIC Mitra, Kaprodi. Amandemen = versi baru lewat urutan yang sama.
- pindah tempat magang hanya lewat kasus (siapkan endpoint, UI kasus menyusul di Prompt 13).

Selesai bila: tes membuktikan satu berkas tidak bisa punya dua penempatan aktif dan LA tidak bisa ditandatangani di luar urutan.
```

## Prompt 10: gate dan keputusan pimpinan (M10)

```
Baca bagian "Empat gate" dan "Pertanyaan terbuka" di docs/spesifikasi.md.

Implementasikan:
- Biro menekan "Ajukan Paket Gate": paket disusun otomatis dari data (daftar berkas atau program + kriteria), tidak diketik.
- Dekan memberi catatan (tanpa tombol setuju), WR Akademik meninjau dan merekomendasikan, Rektor menetapkan. Buat peran penetap gate bisa dikonfigurasi (Rektor atau WR Akademik) karena delegasi belum diputuskan.
- penetapan dalam satu transaksi: simpan keputusan, nomor SK, nama dan waktu dari sesi + server, lalu pindahkan status semua berkas di paket sekaligus. Nama yang dicoret pindah ke tidak_lolos dengan alasan.
- paket susulan memakai tombol dan kriteria yang sama.
- cetak SK sebagai PDF.

Selesai bila: tes membuktikan hanya penetap yang bisa menetapkan, dan berkas yang tidak memenuhi kriteria tidak bisa masuk paket.
```

## Prompt 11: logbook dan laporan (M6)

```
Baca modul M6 dan state machine Logbook dan Laporan di docs/spesifikasi.md.

Implementasikan:
- logbook mingguan HANYA dibuat oleh mahasiswa pemilik berkas (tidak ada endpoint pembuatan untuk peran lain): kegiatan, jam, bukti. Draf tersimpan lokal bila offline.
- alur: diisi -> dikonfirmasi Mentor Mitra -> divalidasi Dosen Pembimbing; dikembalikan -> diisi.
- laporan sesuai jenis dan frekuensi di Aturan Skema.
- tampilan mahasiswa mobile-first dengan kalender minggu; antrean mentor dan dosen.

Selesai bila: tes membuktikan Admin/Koordinator tidak bisa membuat logbook atas nama mahasiswa, dan alur status logbook tidak bisa dilompati.
```

## Prompt 12: presensi foto berlokasi

```
Baca "Rincian M6: presensi foto berlokasi" di docs/spesifikasi.md.

Implementasikan:
- tombol Absen Masuk/Pulang hanya aktif di jam kerja LA. Foto dari kamera (getUserMedia, kamera depan) + geolocation enableHighAccuracy. TIDAK ada unggah dari galeri.
- tampilkan peta kecil titik absen + posisi pengguna sebelum kirim; kompres foto di klien.
- backend: waktu dari server, hitung jarak haversine ke titik absen terdekat milik penempatan, hasil sesuai_titik / di_luar_titik, simpan foto ke MinIO.
- absen di_luar_titik masuk antrean Mentor Mitra (konfirmasi/tolak + alasan, tenggat 3 hari kerja).
- Izin Lokasi Lain dan Izin Sakit/Izin diajukan sebelumnya, diputuskan Mentor Mitra.
- persetujuan lokasi dicatat saat tanda tangan LA; tugas latar menghapus foto setelah masa simpan.

Selesai bila: tes unit untuk perhitungan jarak dan penentuan hasil, dan tes yang membuktikan waktu dari klien diabaikan.
```

## Prompt 13: monitoring, kasus, notifikasi (M7)

```
Baca modul M7, bagian "Notifikasi dan SLA", dan baris RACI kasus di docs/spesifikasi.md.

Implementasikan:
- kunjungan dan berita acara, progress report mitra.
- peringatan dini otomatis (2 logbook telat, nilai formatif rendah, kehadiran di bawah ambang) dengan ambang yang bisa diatur per periode.
- tiket kasus dengan jenis (akademik, nonakademik, mitra) dan satu penanggung jawab sesuai RACI; eskalasi naik ke atasan, kasus tetap satu.
- pekerja notifikasi: tabel antrean dibaca FOR UPDATE SKIP LOCKED, kirim email (SMTP) dan WhatsApp (antarmuka penyedia, implementasi awal mencatat ke log), setiap pesan berisi tautan ke aplikasi. Pengingat logbook Senin 12.00 WIB dan eskalasi tenggat.

Selesai bila: tes membuktikan satu notifikasi tidak terkirim dua kali walau dua pekerja berjalan.
```

## Prompt 14: asesmen, rekognisi 40 SKS, keuangan (M8, M11)

```
Baca modul M8 dan M11 serta baris RACI terkait di docs/spesifikasi.md.

Implementasikan:
- penilaian per semester per komponen sesuai rubrik dan bobot Aturan Skema; nilai akhir ditetapkan Kaprodi.
- konversi ke mata kuliah dari pemetaan_sks (total 40 SKS).
- rekognisi: cek status lunas dari modul keuangan, lalu BAA memposting ke SIAKAD (trait SiakadSink; implementasi awal ekspor file). Setelah terposting, nilai terkunci; perubahan hanya via Koreksi Nilai (diajukan Kaprodi, diputus BAA).
- keuangan: komponen biaya per program, tagihan, status lunas (impor dari sistem keuangan via trait).

Selesai bila: tes membuktikan nilai terposting tidak bisa diubah tanpa Koreksi Nilai.
```

## Prompt 15: outcome, PPEPP, dashboard (M9, M12)

```
Baca modul M9 dan bagian "Dashboard dan laporan" di docs/spesifikasi.md.

Implementasikan survei mahasiswa dan mitra, tracer study, ketercapaian CPL, evaluasi PPEPP oleh LPM, tindakan perbaikan yang masuk Inbox pemilik M1/M2, dashboard per peran dengan indikator utama, dan ekspor CSV/PDF untuk akreditasi. Grafik memakai warna token biru, dengan tabel data di sampingnya.
```

## Prompt 16: audit keamanan

```
Jalankan /security-review untuk seluruh perubahan, lalu periksa secara manual daftar di CLAUDE.md bagian Keamanan satu per satu. Buat tabel: butir, status (lulus/gagal), bukti (file:baris atau tes). Perbaiki yang gagal, mulai dari yang paling berisiko. Tambahkan tes otorisasi untuk setiap endpoint yang belum punya.
```

## Prompt 17: deploy

```
Siapkan deploy produksi di deploy/: Dockerfile backend multi-stage (biner Rust di image minimal, user non-root), Dockerfile frontend (build Vite, disajikan Caddy), docker-compose.prod.yml (backend, worker, postgres, minio, caddy), Caddyfile dengan HTTPS otomatis dan header keamanan, skrip backup pg_dump harian + retensi, dan panduan restore. Migrasi berjalan otomatis saat backend start dengan role immersion_migrator. Tulis RUNBOOK.md singkat untuk Biro IT.
```

## Prompt 18: migrasi data dari website lama

```
Website lama ada di D:\NEW WEBSITE\Website Biro IT\Immersion (data di backend/data/immersion.json atau PostgreSQL lama). Lihat bagian "Perbandingan dengan website Immersion yang ada" di docs/spesifikasi.md.

Buat alat impor sekali jalan (biner Rust terpisah di backend/src/bin/impor_lama.rs) yang membaca data lama dan memetakan: mahasiswa, dosen, mitra (dengan lat/long menjadi titik absen awal), kurikulum, dan pengajuan berjalan menjadi Berkas dengan status baru. Tampilkan tabel pemetaan status lama -> baru untuk saya setujui sebelum menulis kode. Hasilkan laporan baris yang gagal diimpor beserta alasannya. Jangan pernah mengimpor IPK dari data lama; IPK hanya dari SIAKAD.
```

---

## Prompt bantu (pakai kapan saja)

**Cek jalur ganda**
```
Periksa modul <nama modul> terhadap "Aturan utama: satu jalur" di CLAUDE.md. Cari: endpoint yang menerima status langsung, dua endpoint yang mengubah data sama, persetujuan yang bisa dilakukan peran selain pemiliknya di RACI, data akademik yang bisa diketik pengguna, tanggal tertulis mati. Laporkan sebagai daftar file:baris, jangan ubah kode dulu.
```

**Perbaiki bug**
```
Bug: <jelaskan yang terjadi dan yang seharusnya>. Langkah mengulang: <langkah>. Tulis dulu tes yang gagal karena bug ini, lalu perbaiki, lalu jalankan tes modul itu.
```

**Rapikan tampilan**
```
Halaman <nama halaman> terasa ramai. Rapikan sesuai CLAUDE.md bagian Desain: satu tombol primary per kartu, judul berupa kalimat tindakan, empty state yang jelas, mobile-first. Jangan ubah perilaku atau API.
```
