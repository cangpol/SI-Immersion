// Menyiapkan lingkungan tes ujung ke ujung: database sekali pakai `immersion_e2e` (dibuat ulang, dimigrasi, diberi
// seed) dan bucket `immersion-e2e` di MinIO (dikosongkan). Database dan bucket pengembangan TIDAK disentuh.
//
// Prasyarat: `docker compose -f deploy/docker-compose.dev.yml up -d` (postgres + minio), sqlx-cli terpasang,
// dan backend/.env terisi (README). Semua nilai bisa diganti lewat variabel lingkungan E2E_*.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const akar = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const backend = resolve(akar, "backend");

function bacaEnv(berkas) {
  const hasil = {};
  for (const baris of readFileSync(berkas, "utf8").split(/\r?\n/)) {
    const m = baris.match(/^([A-Z0-9_]+)=(.*)$/);
    if (m) hasil[m[1]] = m[2].trim();
  }
  return hasil;
}

const env = { ...bacaEnv(resolve(backend, ".env")), ...process.env };
const perlu = (k) => {
  if (!env[k]) throw new Error(`Variabel ${k} kosong. Lengkapi backend/.env (lihat backend/.env.example).`);
  return env[k];
};

export const NAMA_DB = process.env.E2E_DB ?? "immersion_e2e";
export const NAMA_BUCKET = process.env.E2E_BUCKET ?? "immersion-e2e";
const wadahPg = process.env.E2E_POSTGRES_CONTAINER ?? "immersion-dev-postgres-1";
const wadahMinio = process.env.E2E_MINIO_CONTAINER ?? "immersion-dev-minio-1";

function gantiDb(url, db) {
  const u = new URL(url);
  u.pathname = `/${db}`;
  return u;
}

const migrator = gantiDb(perlu("MIGRATOR_DATABASE_URL"), NAMA_DB);
const kataSandi = decodeURIComponent(migrator.password);

function psql(db, args, input) {
  return execFileSync(
    "docker",
    ["exec", "-i", "-e", `PGPASSWORD=${kataSandi}`, wadahPg, "psql", "-h", "127.0.0.1", "-U", decodeURIComponent(migrator.username), "-d", db, "-v", "ON_ERROR_STOP=1", ...args],
    { input, stdio: ["pipe", "pipe", "inherit"] },
  );
}

if (!/^[a-z0-9_]+$/.test(NAMA_DB) || NAMA_DB === "immersion") {
  throw new Error(`Nama database e2e "${NAMA_DB}" tidak aman. Pakai huruf kecil/angka/garis bawah dan jangan "immersion".`);
}

console.log(`[e2e] membuat ulang database ${NAMA_DB}`);
psql("postgres", ["-c", `DROP DATABASE IF EXISTS ${NAMA_DB} WITH (FORCE)`, "-c", `CREATE DATABASE ${NAMA_DB}`]);

console.log("[e2e] migrasi");
execFileSync("sqlx", ["migrate", "run", "--database-url", migrator.toString()], { cwd: backend, stdio: "inherit" });

console.log("[e2e] seed (dev.sql + e2e.sql + e2e_m5.sql + e2e_m6.sql)");
for (const berkas of ["dev.sql", "e2e.sql", "e2e_m5.sql", "e2e_m6.sql"]) {
  psql(NAMA_DB, [], readFileSync(resolve(backend, "seeds", berkas)));
}

console.log(`[e2e] mengosongkan bucket ${NAMA_BUCKET}`);
execFileSync(
  "docker",
  [
    "exec", "-e", `K=${perlu("S3_ACCESS_KEY")}`, "-e", `S=${perlu("S3_SECRET_KEY")}`, "-e", `B=${NAMA_BUCKET}`, wadahMinio, "sh", "-c",
    'mc alias set e2e http://127.0.0.1:9000 "$K" "$S" >/dev/null && (mc rb --force "e2e/$B" >/dev/null 2>&1 || true) && mc mb "e2e/$B" >/dev/null',
  ],
  { stdio: "inherit" },
);
console.log("[e2e] siap");
