import { tmpdir } from "node:os";
import { join } from "node:path";

/** Folder tujuan ekspor rekognisi ke SIAKAD pada backend e2e (dipakai playwright.config.ts dan spek 10). */
export const EKSPOR_DIR = join(tmpdir(), "immersion-e2e-ekspor");

/** Keluaran backend e2e; dibaca orang bila server gagal menyala. */
export const LOG_API = join(tmpdir(), "immersion-e2e-api.log");

/** Penerbit IdP OIDC tiruan (layanan `idp` di docker-compose.dev.yml; di CI service container dengan port yang sama). */
export const OIDC_ISSUER = process.env.E2E_OIDC_ISSUER ?? "http://127.0.0.1:8099/immersion";

/** API Mailpit (layanan `mailpit`): backend e2e mengirim semua email ke sana lewat SMTP, dan tes membacanya dari sana. */
export const MAILPIT_URL = process.env.E2E_MAILPIT_URL ?? "http://127.0.0.1:8025";
export const SMTP_PORT = process.env.E2E_SMTP_PORT ?? "1025";
/** Domain pengirim email e2e; juga domain Message-ID. */
export const DOMAIN_EMAIL = "contoh.upitra.test";
