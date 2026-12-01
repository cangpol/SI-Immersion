import { tmpdir } from "node:os";
import { join } from "node:path";

/** Folder tujuan ekspor rekognisi ke SIAKAD pada backend e2e (dipakai playwright.config.ts dan spek 10). */
export const EKSPOR_DIR = join(tmpdir(), "immersion-e2e-ekspor");

/**
 * Keluaran backend e2e. Di mode pengembangan email tidak dikirim, hanya dicatat di log; spek 07b membaca kode OTP login
 * mitra dari sini, sama seperti orang membacanya dari email. Tidak ada fitur khusus tes di aplikasi.
 */
export const LOG_API = join(tmpdir(), "immersion-e2e-api.log");

/** Penerbit IdP OIDC tiruan (layanan `idp` di docker-compose.dev.yml; di CI service container dengan port yang sama). */
export const OIDC_ISSUER = process.env.E2E_OIDC_ISSUER ?? "http://127.0.0.1:8099/immersion";
