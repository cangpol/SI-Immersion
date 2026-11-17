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

## Pemeriksaan sebelum komit

```bash
cd backend && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && npm run lint && npm run test && npm run build
```

Setelah mengubah endpoint backend, jalankan backend lalu `npm run gen:api` di `frontend/` dan komit `src/api/schema.d.ts`.
