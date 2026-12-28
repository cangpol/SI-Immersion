import { randomUUID } from "node:crypto";
import { defineConfig } from "@playwright/test";
import { DOMAIN_EMAIL, EKSPOR_DIR, LOG_API, OIDC_ISSUER, SMTP_PORT } from "./e2e/konstanta";
import { bacaEnv } from "./e2e/layanan.mjs";

// Tes ujung ke ujung memakai backend dan frontend KHUSUS di port berbeda dari pengembangan (8081 dan 5174) dengan
// database `immersion_e2e` yang disiapkan `npm run e2e:siapkan`. Sesi pengembangan Anda tidak terganggu.
const PORT_API = 8081;
const PORT_WEB = 5174;
const DB = process.env.E2E_DB ?? "immersion_e2e";
const BUCKET = process.env.E2E_BUCKET ?? "immersion-e2e";

const env = bacaEnv();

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
        // Acak dimatikan agar hasil spek 08 pasti; aturannya diuji di backend/tests/pelaksanaan.rs.
        PRESENSI_CEK_ACAK_PERSEN: "0",
        S3_ENDPOINT: env.S3_ENDPOINT ?? "http://127.0.0.1:9000",
        S3_ACCESS_KEY: env.S3_ACCESS_KEY ?? "",
        S3_SECRET_KEY: env.S3_SECRET_KEY ?? "",
        S3_BUCKET: BUCKET,
        SIAKAD_CSV_DIR: "",
        SIAKAD_EKSPOR_DIR: EKSPOR_DIR,
        // SSO e2e selalu ke IdP tiruan, juga bila backend/.env berisi SSO lain. Tiruan menerima client secret apa pun.
        OIDC_ISSUER,
        OIDC_CLIENT_ID: "portal-e2e",
        OIDC_CLIENT_SECRET: randomUUID(),
        OIDC_REDIRECT_URL: `http://localhost:${PORT_WEB}/api/auth/oidc/callback`,
        OIDC_KLAIM_NIM: "nim",
        // Email e2e selalu lewat SMTP ke Mailpit, juga bila backend/.env berisi SMTP lain: tes tidak boleh mengirim email
        // sungguhan.
        SMTP_HOST: "127.0.0.1",
        SMTP_PORT,
        SMTP_TLS: "tanpa",
        SMTP_USER: "e2e",
        SMTP_PASSWORD: randomUUID(),
        SMTP_DARI: `Portal Immersion E2E <portal@${DOMAIN_EMAIL}>`,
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
