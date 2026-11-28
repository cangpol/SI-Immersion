import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";
import { EKSPOR_DIR, LOG_API } from "./e2e/konstanta";

// Tes ujung ke ujung memakai backend dan frontend KHUSUS di port berbeda dari pengembangan (8081 dan 5174) dengan
// database `immersion_e2e` yang disiapkan `npm run e2e:siapkan`. Sesi pengembangan Anda tidak terganggu.
const PORT_API = 8081;
const PORT_WEB = 5174;
const DB = process.env.E2E_DB ?? "immersion_e2e";
const BUCKET = process.env.E2E_BUCKET ?? "immersion-e2e";

function bacaEnv(): Record<string, string> {
  const hasil: Record<string, string> = {};
  try {
    for (const baris of readFileSync(resolve(fileURLToPath(new URL(".", import.meta.url)), "../backend/.env"), "utf8").split(/\r?\n/)) {
      const m = baris.match(/^([A-Z0-9_]+)=(.*)$/);
      if (m?.[1] && m[2] !== undefined) hasil[m[1]] = m[2].trim();
    }
  } catch {
    /* tanpa backend/.env, nilai harus datang dari lingkungan */
  }
  return hasil;
}
const env = { ...bacaEnv(), ...(process.env as Record<string, string>) };

function urlDb(asal = env.DATABASE_URL): string {
  const u = new URL(asal ?? "");
  u.pathname = `/${DB}`;
  return u.toString();
}

export default defineConfig({
  testDir: "./e2e",
  // Semua tes memakai satu database dan saling bergantung pada data awal yang sama: jalan berurutan.
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL: `http://localhost:${PORT_WEB}`,
    // Edge sudah ada di mesin pengembangan; di CI pakai E2E_BROWSER=chromium setelah `npx playwright install chromium`.
    channel: process.env.E2E_BROWSER === "chromium" ? undefined : (process.env.E2E_BROWSER ?? "msedge"),
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    locale: "id-ID",
    timezoneId: "Asia/Jakarta",
    // Kamera dan mikrofon palsu untuk tes presensi: aliran video buatan dan izin kamera otomatis (bukan perangkat nyata).
    launchOptions: { args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"] },
  },
  webServer: [
    {
      // Keluaran ke berkas (lihat LOG_API). Bila backend gagal menyala, galatnya ada di berkas itu.
      command: `cargo run --quiet > "${LOG_API}" 2>&1`,
      cwd: "../backend",
      url: `http://127.0.0.1:${PORT_API}/api/health`,
      timeout: 300_000,
      reuseExistingServer: false,
      env: {
        ...process.env,
        DATABASE_URL: urlDb(),
        // Role immersion_sinkron untuk unggah CSV SIAKAD di spek 12.
        DATABASE_URL_SINKRON: urlDb(env.DATABASE_URL_SINKRON),
        APP_ENV: "development",
        BIND_ADDR: `127.0.0.1:${PORT_API}`,
        FRONTEND_ORIGIN: `http://localhost:${PORT_WEB}`,
        COOKIE_SECURE: "false",
        AUTH_RATE_LIMIT_PER_MENIT: "1000",
        RATE_LIMIT_PER_MENIT: "10000",
        S3_ENDPOINT: env.S3_ENDPOINT ?? "http://127.0.0.1:9000",
        S3_ACCESS_KEY: env.S3_ACCESS_KEY ?? "",
        S3_SECRET_KEY: env.S3_SECRET_KEY ?? "",
        S3_BUCKET: BUCKET,
        SIAKAD_CSV_DIR: "",
        SIAKAD_EKSPOR_DIR: EKSPOR_DIR,
      },
    },
    {
      command: `npm run dev -- --port ${PORT_WEB} --strictPort`,
      url: `http://localhost:${PORT_WEB}/`,
      reuseExistingServer: false,
      env: { ...process.env, VITE_API_TARGET: `http://127.0.0.1:${PORT_API}` },
    },
  ],
});
