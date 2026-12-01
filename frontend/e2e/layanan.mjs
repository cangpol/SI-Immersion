// SATU tempat tes e2e menjangkau PostgreSQL dan MinIO, dipakai siapkan.mjs dan bantu.ts. Dua cara:
//   - lewat kontainer (bawaan, untuk lokal): `docker exec` ke kontainer docker-compose.dev.yml;
//   - koneksi langsung (CI): E2E_POSTGRES_CONTAINER / E2E_MINIO_CONTAINER diisi KOSONG, lalu `psql` / `mc` di mesin ini
//     memakai alamat dari MIGRATOR_DATABASE_URL / S3_ENDPOINT.
// Kata sandi diteruskan lewat variabel lingkungan, bukan argumen perintah.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** Nilai backend/.env (bila ada) ditimpa variabel lingkungan. Di CI tidak ada berkas .env. */
export function bacaEnv() {
  const hasil = {};
  try {
    for (const baris of readFileSync(fileURLToPath(new URL("../../backend/.env", import.meta.url)), "utf8").split(/\r?\n/)) {
      const m = baris.match(/^([A-Z0-9_]+)=(.*)$/);
      if (m) hasil[m[1]] = m[2].trim();
    }
  } catch (e) {
    if (e.code !== "ENOENT") throw e;
  }
  return { ...hasil, ...process.env };
}

export function perlu(env, nama) {
  if (!env[nama]) throw new Error(`Variabel ${nama} kosong. Lengkapi backend/.env (lihat backend/.env.example) atau lingkungan.`);
  return env[nama];
}

/** Menjalankan psql pada database `db` sebagai role migrator (pemilik skema); `input` dikirim lewat stdin. */
export function psql(db, args, input) {
  const env = bacaEnv();
  const url = new URL(perlu(env, "MIGRATOR_DATABASE_URL"));
  const sandi = decodeURIComponent(url.password);
  const wadah = env.E2E_POSTGRES_CONTAINER ?? "immersion-dev-postgres-1";
  // Di dalam kontainer, Postgres selalu ada di 127.0.0.1:5432.
  const tujuan = wadah === "" ? ["-h", url.hostname, "-p", url.port || "5432"] : ["-h", "127.0.0.1"];
  const semua = [...tujuan, "-U", decodeURIComponent(url.username), "-d", db, "-v", "ON_ERROR_STOP=1", ...args];
  const opsi = { input, stdio: ["pipe", "pipe", "inherit"], encoding: "utf8" };
  return wadah === ""
    ? execFileSync("psql", semua, { ...opsi, env: { ...process.env, PGPASSWORD: sandi } })
    : execFileSync("docker", ["exec", "-i", "-e", "PGPASSWORD", wadah, "psql", ...semua], { ...opsi, env: { ...process.env, PGPASSWORD: sandi } });
}

/** Menghapus lalu membuat ulang bucket tes. */
export function kosongkanBucket(bucket) {
  const env = bacaEnv();
  const kunci = perlu(env, "S3_ACCESS_KEY");
  const rahasia = perlu(env, "S3_SECRET_KEY");
  const wadah = env.E2E_MINIO_CONTAINER ?? "immersion-dev-minio-1";
  const skrip = '(mc rb --force "e2e/$B" >/dev/null 2>&1 || true) && mc mb "e2e/$B" >/dev/null';
  if (wadah === "") {
    const alamat = new URL(perlu(env, "S3_ENDPOINT"));
    alamat.username = encodeURIComponent(kunci);
    alamat.password = encodeURIComponent(rahasia);
    // Folder konfigurasi sementara: alias mc milik pengguna mesin ini tidak disentuh.
    const konfig = mkdtempSync(join(tmpdir(), "immersion-e2e-mc-"));
    try {
      execFileSync("sh", ["-c", skrip], {
        stdio: "inherit",
        env: { ...process.env, B: bucket, MC_CONFIG_DIR: konfig, MC_HOST_e2e: alamat.toString().replace(/\/$/, "") },
      });
    } finally {
      rmSync(konfig, { recursive: true, force: true });
    }
    return;
  }
  execFileSync(
    "docker",
    ["exec", "-e", "K", "-e", "S", "-e", "B", wadah, "sh", "-c", `mc alias set e2e http://127.0.0.1:9000 "$K" "$S" >/dev/null && ${skrip}`],
    { stdio: "inherit", env: { ...process.env, K: kunci, S: rahasia, B: bucket } },
  );
}
