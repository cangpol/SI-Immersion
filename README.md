# Portal Immersion UPITRA

Aplikasi web proses magang Immersion. Aturan proyek: [CLAUDE.md](CLAUDE.md). Spesifikasi: [docs/spesifikasi.md](docs/spesifikasi.md).

## Prasyarat
Rust stable, Node 20+, Docker (untuk PostgreSQL dan MinIO).

## Menjalankan secara lokal

```bash
# 1. PostgreSQL 17 + MinIO
cp deploy/.env.example deploy/.env        # lalu ganti nilai GANTI_*
docker compose --env-file deploy/.env -f deploy/docker-compose.dev.yml up -d

# 2. Backend (http://localhost:8080)
cp backend/.env.example backend/.env      # samakan kata sandi dengan deploy/.env
# (gunakan 127.0.0.1, bukan localhost, di URL basis data: lihat catatan di backend/.env.example)
cd backend && cargo run

# 3. Frontend (http://localhost:5173), terminal lain
cd frontend && npm ci && npm run dev
```

Buka http://localhost:5173: kartu status menampilkan "Backend sehat". Cek DB: `curl localhost:8080/api/ready`.

## Basis data

Skrip `deploy/initdb/01-roles.sh` membuat dua role saat volume Postgres pertama kali dibuat: `immersion_migrator` (pemilik skema) dan `immersion_app` (dipakai backend; tidak punya UPDATE/DELETE pada `riwayat_status` dan `jejak_audit`). Bila volume sudah ada sebelum skrip ini, hapus dengan `docker compose ... down -v` lalu naikkan lagi.

```bash
cargo install sqlx-cli --version 0.8.6 --no-default-features --features postgres,native-tls   # sekali saja
cd backend
sqlx migrate run --database-url "$MIGRATOR_DATABASE_URL"    # nilai ada di backend/.env
# data contoh (hanya lokal): akun tiap peran, 2 prodi, 2 mitra, 5 mahasiswa
docker exec -i immersion-dev-postgres-1 sh -c 'psql -U $POSTGRES_USER -d $POSTGRES_DB -v ON_ERROR_STOP=1' < seeds/dev.sql
# tes basis data memakai role migrator (butuh CREATEDB)
DATABASE_URL="$MIGRATOR_DATABASE_URL" cargo test
```

## Fondasi backend

- Semua galat API berformat `{ "kode", "pesan" }` (`error.rs`); handler mengembalikan `GalatApi`, masukan JSON memakai `JsonAman`.
- Handler yang mengubah data wajib memanggil `audit::catat(&mut tx, &konteks, Entri{..})` di dalam transaksi yang sama dengan perubahannya. Request yang mengubah data tanpa catatan audit dilaporkan sebagai ERROR di log.
- Dokumen OpenAPI: `GET /api/docs/openapi.json`. Setelah mengubah endpoint: jalankan backend lalu `npm run gen:api` di `frontend/`.
- Setelah mengubah kueri `sqlx::query!`: `cargo sqlx prepare --database-url "$MIGRATOR_DATABASE_URL" -- --all-targets` dan komit `backend/.sqlx/` (dibutuhkan CI yang berjalan offline).

## Autentikasi dan otorisasi

- Login: SSO kampus (OIDC, `/api/auth/oidc/masuk`), akun mitra (kata sandi Argon2id + OTP email, kunci 15 menit setelah 5 gagal), dan login pengembangan (`POST /api/auth/dev/masuk {"email": ...}`, hanya `APP_ENV=development`; akun contoh ada di `backend/seeds/dev.sql`).
- Sesi: cookie `sesi` (HttpOnly, Secure, SameSite=Lax, 8 jam) dan cookie `csrf` (terbaca JS). Request selain GET wajib mengirim isi cookie `csrf` sebagai header `X-CSRF-Token`.
- Handler memakai extractor `Pengguna`, lalu `wajib_peran(...)` dan `wajib_dalam_cakupan(...)`. Aturan siapa boleh melihat berkas mana hanya ada di `backend/src/auth/cakupan.rs`.
- Email OTP: di development kode ditulis ke log backend; di production belum ada pengirim email (login mitra menjawab 503) sampai SMTP dikonfigurasi.
- Handler yang mengubah data wajib mengisi `peran` pada `audit::Entri` dengan peran yang dipakai untuk aksi itu.

## Mesin status (workflow)

- Status Berkas HANYA berubah lewat `workflow::jalankan_aksi` (satu transaksi: kunci baris, cek peran dan cakupan, alasan, pengaju ≠ penyetuju, prasyarat Aturan Skema, ubah status, `riwayat_status`, `jejak_audit`, `antrean_notifikasi`). Tidak ada endpoint yang menerima field status; klien hanya mengirim aksi.
- Aturan "dari status apa, aksi apa, oleh siapa, menuju status apa" ada di tabel `transisi_berkas` (satu sumber). Menambah atau mengubah transisi = migrasi baru.
- Endpoint publik: `GET /api/berkas/{id}` (memuat `aksi_tersedia`) dan `POST /api/berkas/{id}/aksi` (`{"aksi": "...", "alasan": "..."}`). Tidak semua aksi lewat endpoint ini: keputusan gate (`Pemicu::Gate`), job sistem (`Pemicu::Sistem`), penutupan kasus dan pindah tempat (`Pemicu::Kasus`), serta aksi matching/LA (`Pemicu::Modul`) dijalankan modul pemiliknya dengan memanggil `jalankan_aksi` dan dijawab 409 `aksi_tidak_tersedia` bila dicoba lewat endpoint publik (403 bila pelakunya memang tidak boleh melihat berkas, mis. Biro Kerja Sama). Untuk `Modul` dan `Kasus`, mesin status hanya memeriksa PERAN; cakupan (mis. penanggung jawab kasus yang ditetapkan saat triase) wajib sudah diperiksa modul pemanggil.
- Kode galat: 404 berkas tidak ada, 403 peran/cakupan salah atau pengaju menyetujui sendiri, 409 `urutan_tidak_sah`, 422 alasan kosong atau `prasyarat_belum_terpenuhi`.
- Prasyarat dibaca dari Aturan Skema: `syarat_eligibilitas` (`ipk_minimum`, `sks_lulus_minimum`, `semester_minimum`) dan `dokumen_wajib`. Kunci yang belum dikenal membuat aksi ditolak (gagal tertutup).

## Inbox dan frontend

- `GET /api/inbox?halaman=&ukuran=&cari=`: tugas menunggu tindakan pengguna. Tugas **diturunkan dari status berkas**
  (`transisi_berkas` + peran + cakupan, memakai `workflow::aksi_dari_data` dan `peran_boleh_lihat_berkas`), bukan dari
  `antrean_notifikasi`, sehingga tugas hilang sendiri begitu status berpindah. Tenggat belum ada (menunggu M2);
  yang tampil baru lama menunggu.
- Frontend: token desain ada di `frontend/src/styles/index.css` (satu sumber, dibaca juga oleh tes kontras). Komponen di
  `src/components/ui/`, kerangka di `src/app/`, fitur di `src/features/<modul>/`. Menu dan rute hanya dari `/api/saya`;
  modul yang belum dibangun menampilkan halaman "belum dibuka", bukan jalur sementara.
- Aksi dari Inbox memakai satu-satunya pintu `POST /api/berkas/{id}/aksi`; frontend tidak pernah mengirim status.
- Masuk mode pengembangan (`npm run dev`) menampilkan panel "Masuk (pengembangan)"; tidak ikut build produksi.

## Lowongan dan titik absen (M3)

- PIC Mitra menyusun lowongan **hanya untuk mitranya sendiri**: `POST /api/mitra/{id}/lowongan`, `PUT /api/lowongan/{id}`
  dan titik absen (`/api/lowongan/{id}/titik`, `/api/titik-absen/{id}`), semuanya hanya saat Draf. Alur status lewat
  `POST /api/lowongan/{id}/aksi` (`ajukan` PIC, `publikasikan` atau `kembalikan` Staf Biro Immersion, `tutup` PIC);
  status tidak pernah dikirim klien. Staf Biro memverifikasi tiap titik (`POST /api/titik-absen/{id}/verifikasi`) sebelum publikasi.
- Lowongan tidak bisa dibuat, diajukan, atau dipublikasikan bila mitra tidak punya PKS yang berlaku hari ini (422 dengan
  penjelasan; trigger basis data `wajibkan_pks_aktif` menjadi jaring pengaman). Pengaju tidak boleh memverifikasi atau
  mempublikasikan lowongannya sendiri. Mengubah titik, atau mengembalikan lowongan, membatalkan verifikasi titik.
- Peta di frontend memakai Leaflet dengan ubin OpenStreetMap (`tile.openstreetmap.org`, permintaan ke pihak ketiga):
  CSP/Caddy produksi perlu mengizinkannya, atau ganti penyedia ubin. Koordinat selalu bisa diketik tanpa peta.

## Pemeriksaan sebelum komit

```bash
cd backend && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && npm run lint && npm run test && npm run build
```

Setelah mengubah endpoint backend, jalankan backend lalu `npm run gen:api` di `frontend/` dan komit `src/api/schema.d.ts`.
