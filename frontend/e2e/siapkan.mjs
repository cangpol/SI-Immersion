// Menyiapkan lingkungan tes ujung ke ujung: database sekali pakai `immersion_e2e` (dibuat ulang, dimigrasi, diberi
// seed) dan bucket `immersion-e2e` di MinIO (dikosongkan). Database dan bucket pengembangan TIDAK disentuh.
//
// Prasyarat: `docker compose -f deploy/docker-compose.dev.yml up -d` (postgres + minio + IdP tiruan + Mailpit), sqlx-cli
// terpasang, dan backend/.env terisi (README). Nilai bisa diganti lewat variabel lingkungan; cara menjangkau layanan
// (kontainer atau langsung) ada di layanan.mjs.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { bacaEnv, kosongkanBucket, perlu, psql } from "./layanan.mjs";

const akar = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const backend = resolve(akar, "backend");
const env = bacaEnv();

export const NAMA_DB = process.env.E2E_DB ?? "immersion_e2e";
export const NAMA_BUCKET = process.env.E2E_BUCKET ?? "immersion-e2e";
const migrator = new URL(perlu(env, "MIGRATOR_DATABASE_URL"));
migrator.pathname = `/${NAMA_DB}`;

if (!/^[a-z0-9_]+$/.test(NAMA_DB) || NAMA_DB === "immersion") {
  throw new Error(`Nama database e2e "${NAMA_DB}" tidak aman. Pakai huruf kecil/angka/garis bawah dan jangan "immersion".`);
}

console.log(`[e2e] membuat ulang database ${NAMA_DB}`);
psql("postgres", ["-c", `DROP DATABASE IF EXISTS ${NAMA_DB} WITH (FORCE)`, "-c", `CREATE DATABASE ${NAMA_DB}`]);

console.log("[e2e] migrasi");
execFileSync("sqlx", ["migrate", "run", "--database-url", migrator.toString()], { cwd: backend, stdio: "inherit" });

console.log("[e2e] seed (dev.sql + e2e.sql + e2e_m5.sql + e2e_m6.sql + e2e_sso.sql)");
for (const berkas of ["dev.sql", "e2e.sql", "e2e_m5.sql", "e2e_m6.sql", "e2e_sso.sql"]) {
  psql(NAMA_DB, [], readFileSync(resolve(backend, "seeds", berkas)));
}

console.log(`[e2e] mengosongkan bucket ${NAMA_BUCKET}`);
kosongkanBucket(NAMA_BUCKET);
// Kotak masuk Mailpit dikosongkan supaya kode dari putaran sebelumnya tidak terbaca.
const mailpit = process.env.E2E_MAILPIT_URL ?? "http://127.0.0.1:8025";
const kosong = await fetch(`${mailpit}/api/v1/messages`, { method: "DELETE" });
if (!kosong.ok) throw new Error(`Mailpit di ${mailpit} tidak dapat dikosongkan (${kosong.status}).`);
console.log("[e2e] siap");
