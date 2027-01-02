# Portal Immersion UPITRA

Aplikasi web untuk seluruh proses magang Immersion di Universitas Pignatelli Triputra: 8 tahap, 4 gate, 1 tahun (40 SKS), 4 skema (Internship/Co-op, Research & Outreach, Entrepreneurship, Learning Experience).

Spesifikasi lengkap ada di `docs/spesifikasi.md`. Baca bagian yang relevan sebelum mengerjakan modul apa pun. Jika kode dan spesifikasi bertentangan, berhenti dan tanyakan, jangan menebak.

## Aturan utama: satu jalur

Ini aturan yang paling penting di proyek ini. Setiap fitur wajib mematuhinya.

1. **Satu sumber per data.** Data akademik (IPK, SKS, status aktif) hanya dari tabel cermin SIAKAD, tidak pernah diisi pengguna. Syarat dasar pendaftaran: SKS lulus minimal 80 (parameter `periode.min_sks_lulus`), dicek di server; tidak ada dispensasi atau override di aplikasi. Data mitra hanya dari modul Mitra. Nilai hanya dari modul Asesmen.
2. **Satu pemilik per keputusan.** Setiap aksi persetujuan hanya bisa dilakukan oleh satu peran sesuai matriks RACI di spesifikasi. Jangan membuat endpoint yang membiarkan Admin menyetujui atas nama unit lain.
3. **Satu alur status.** Status tidak pernah dikirim dari frontend. Frontend mengirim **aksi** (`ajukan`, `verifikasi`, `kembalikan`, `tolak`, ...). Backend memvalidasi aksi terhadap status saat ini, peran, dan cakupan lewat satu fungsi `workflow::jalankan_aksi`. Revisi selalu kembali ke pengaju, dan ajukan ulang selalu menempuh urutan approval yang sama dari awal (pendaftaran: sistem -> Staf Biro -> Kaprodi; logbook: Mentor Mitra -> Dosen Pembimbing). Pengecualian: aksi yang tidak mengubah status berkas (misalnya `tunjuk_pembimbing`, `ganti_pembimbing`, `ganti_mentor`) punya satu fungsi sendiri di `backend/src/workflow/` (contoh: `workflow/pembimbing.rs`), tetap dengan cek peran dan cakupan, alasan wajib bila mengganti, serta catatan di `riwayat_status` dan `jejak_audit`. Ini bukan pintu kedua, asalkan hanya ada satu endpoint per aksi.
4. **Satu pintu masuk per aksi.** Tidak ada endpoint kedua yang mengubah data yang sama. Tidak ada fitur "input atas nama" kecuali tertulis di spesifikasi.
5. **Isi sekali, pakai berkali-kali.** Jangan membuat formulir yang meminta data yang sudah ada di database.
6. **Satu Berkas per mahasiswa per periode**, satu Penempatan aktif per Berkas (dijaga constraint database).
7. **Empat skema, satu alur.** Perbedaan skema dibaca dari tabel `aturan_skema`, tidak di-hardcode dengan `if skema == ...`.

Bila sebuah permintaan akan melanggar aturan di atas, jelaskan pelanggarannya dan usulkan alternatif sebelum menulis kode.

## Penanganan error
Bila menemukan error (tes gagal, galat kompilasi, clippy, lint, e2e, atau perilaku yang salah), JANGAN langsung menambal di titik error. Urutannya wajib:
1. Baca pesan error lengkap dan reproduksi errornya. Jangan menebak.
2. Cari akar masalah: telusuri dari titik error ke sumbernya (fungsi pemanggil, migrasi, data seed, konfigurasi, tipe di schema.d.ts). Tanyakan "mengapa" sampai ketemu penyebab pertama, bukan gejalanya.
3. Periksa dampak menyeluruh: cari (grep) semua tempat lain yang memakai kode, kolom, endpoint, atau pola yang sama, termasuk modul lain, job, tes, e2e, frontend, dan README. Bila pola salah yang sama ada di tempat lain, catat semuanya.
4. Laporkan ke saya sebelum mengubah apa pun: akar masalah, daftar file yang terdampak, dan rencana perbaikan. Untuk error kecil yang akarnya jelas dan hanya di satu tempat, cukup tulis ringkasannya lalu lanjutkan.
5. Perbaiki di akar masalah, sekali, untuk semua tempat yang terdampak. Tidak boleh:
   - menambah pengecualian, if khusus, unwrap_or, try/catch, atau nilai bawaan hanya untuk membungkam error;
   - melemahkan, melewati (skip/only), atau menghapus tes agar lulus;
   - menambah #[allow(...)], eslint-disable, atau `any` untuk menutupi peringatan;
   - membuat endpoint, fungsi, atau jalur kedua di samping yang rusak (melanggar aturan satu jalur);
   - mengubah data uji atau seed agar cocok dengan perilaku yang salah.
6. Tambahkan tes yang gagal sebelum perbaikan dan lulus sesudahnya.
7. Jalankan ulang seluruh tes yang relevan (cargo test, npm run test, dan npm run e2e bila menyentuh alur UI), bukan hanya tes yang tadi gagal.
8. Bila setelah dua kali percobaan errornya belum selesai, berhenti dan laporkan temuan kepada saya. Jangan terus mencoba tambalan baru.

## Stack

- **Backend** (`backend/`): Rust stable, Axum, Tokio, SQLx (PostgreSQL, kueri dicek saat kompilasi), serde, validator, argon2, openidconnect, tower-http, tower_governor, utoipa, tracing, object_store/aws-sdk-s3.
- **Database**: PostgreSQL 16/17. Migrasi hanya lewat `sqlx migrate` di `backend/migrations/`. Kunci utama `uuid`, waktu `timestamptz`, nilai dan uang `numeric`, status sebagai `ENUM`.
- **Frontend** (`frontend/`): React 19 + Vite + TypeScript strict, React Router, TanStack Query, React Hook Form + Zod, Tailwind CSS, Radix UI/shadcn, Lucide, Leaflet. Klien API dibangkitkan dari OpenAPI (`frontend/src/api/`), jangan ditulis manual.
- **Penyimpanan berkas**: S3-kompatibel (MinIO). Database hanya menyimpan metadata dan hash.
- **Deploy**: Docker Compose + Caddy (`deploy/`).

## Struktur

```
backend/src/{main.rs, config.rs, auth/, workflow/, modules/<modul>/, integrations/, jobs/, audit.rs}
frontend/src/{app/, features/<modul>/, components/ui/, api/, styles/}
docs/spesifikasi.md
```

Nama modul di backend dan frontend sama: `berkas`, `mitra`, `program`, `matching`, `pelaksanaan`, `presensi`, `monitoring`, `asesmen`, `gate`, `keuangan`, `outcome`, `laporan`.

## Perintah

```bash
# backend
cd backend && cargo fmt && cargo clippy -- -D warnings && cargo test
sqlx migrate run            # butuh DATABASE_URL
cargo sqlx prepare          # setelah mengubah kueri, untuk build offline di CI
# frontend
cd frontend && npm run dev | npm run build | npm run test | npm run lint
npm run gen:api             # bangkitkan ulang klien dari OpenAPI backend
# semua layanan lokal
docker compose -f deploy/docker-compose.dev.yml up -d   # postgres + minio
```

Setelah mengubah kode, jalankan tes yang relevan dan laporkan hasilnya apa adanya.

## Keamanan (wajib)

- Sesi via cookie `HttpOnly; Secure; SameSite=Lax`, 8 jam. Jangan simpan token di `localStorage`. Token CSRF untuk semua request yang mengubah data.
- Otorisasi di server untuk setiap request: peran + cakupan (prodi/fakultas/mitra). Kueri daftar selalu disaring cakupan. Menyembunyikan tombol di frontend bukan pengaman.
- Pengaju tidak boleh menyetujui item yang sama.
- Hanya kueri SQLx berparameter. Jangan menyusun SQL dari string.
- Unggah: cek jenis dari isi berkas (magic bytes), maksimal 5 MB, nama acak, unduh via signed URL 5 menit setelah cek akses.
- Kata sandi mitra: Argon2id. Pembatasan laju untuk login, OTP, unggah.
- Rahasia hanya dari variabel lingkungan. Jangan pernah menulis kredensial ke repo, log, atau contoh kode.
- Setiap aksi tercatat di `jejak_audit` dan `riwayat_status`; aplikasi tidak punya hak UPDATE/DELETE di kedua tabel itu.
- Data pribadi (UU 27/2022): lokasi hanya diambil saat absen, foto presensi punya masa simpan, ekspor hanya untuk peran berwenang.
- Waktu selalu dari server (`now()`), tidak dari klien. Jangan menulis tanggal tetap di kode.

## Desain: biru dan putih

Token warna (pasang sebagai variabel CSS + Tailwind theme):

| Token | Hex |
| --- | --- |
| primary | #006BBD |
| primary-hover | #005A9E |
| navy | #000940 |
| sky (aksen, bukan teks) | #02A7DF |
| aksen kuning (dekoratif; teks di atasnya navy) | #FFD400 |
| surface (latar halaman) | #F4F8FD |
| card | #FFFFFF |
| border | #DCE6F2 |
| text | #0B1233 |
| text-muted | #475569 |
| success / warning / danger | #15803D / #B45309 / #B91C1C |

- Font: Plus Jakarta Sans (judul), Inter (isi), 15-16 px.
- Gradasi palet: tombol primary `#006BBD` ke `#18218C` (teks putih); judul halaman `#18238D` ke `#016ABD` (`.teks-gradasi`); kartu angka `.gradasi-biru` / `.gradasi-langit` (`#84CEE7` ke `#02A7DF`, teks navy) / `.gradasi-kuning` (teks navy). Teks putih tidak boleh di atas `#84CEE7`, `#02A7DF`, atau `#FFD400`.
- Latar putih dominan; biru untuk aksi. Satu tombol primary per kartu. Kartu radius 16 px, border tipis, bayangan sangat lembut. Gaya dashboard mengikuti template DropX Admin (sidebar putih, kartu angka bergradasi via `KartuAngka`).
- Footer kerangka wajib memuat kredit "Designed & developed by DataDropX" dengan tautan https://datadropx.net (syarat lisensi template).
- Blok besar berwarna hanya: Header Berkas (gradien navy ke primary + stepper 8 tahap) dan baris kartu angka di dashboard.
- Badge status selalu teks + ikon, tidak hanya warna. Kontras teks minimal 4,5:1.
- Halaman mahasiswa mobile-first (logbook dan presensi dipakai harian dari HP). Target sentuh minimal 44 px.
- Setiap halaman punya empty state yang menunjukkan aksi berikutnya.

## Bahasa dan format

- Semua teks antarmuka, pesan galat API (`{ "kode": "...", "pesan": "..." }`), dan nama domain dalam bahasa Indonesia. Nama tabel/kolom/fungsi juga bahasa Indonesia, `snake_case` di Rust/SQL, `camelCase` di TypeScript.
- Tanggal `17 Nov 2026`, jam WIB 24 jam, desimal koma (`3,75`).
- Pesan galat menjelaskan cara memperbaiki, bukan hanya "gagal".

## Cara bekerja di repo ini

- Untuk tugas yang menyentuh lebih dari satu file, buat rencana dulu dan tunggu persetujuan.
- Satu modul per pekerjaan. Jangan menyentuh modul lain tanpa alasan yang disebutkan.
- Setiap transisi status baru wajib punya tes: aksi sah berhasil, urutan salah ditolak 409, peran salah ditolak 403, di luar cakupan ditolak 403.
- Jangan menambah dependensi baru tanpa menyebut alasannya.
- Jangan membuat halaman atau endpoint duplikat. Jika fitur serupa sudah ada, perluas yang ada.
