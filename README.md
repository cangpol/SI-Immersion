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

## Pemeriksaan sebelum komit

```bash
cd backend && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && npm run lint && npm run test && npm run build
```

Setelah mengubah endpoint backend, jalankan backend lalu `npm run gen:api` di `frontend/` dan komit `src/api/schema.d.ts`.
