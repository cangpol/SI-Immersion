import { tmpdir } from "node:os";
import { join } from "node:path";

/** Folder tujuan ekspor rekognisi ke SIAKAD pada backend e2e (dipakai playwright.config.ts dan spek 10). */
export const EKSPOR_DIR = join(tmpdir(), "immersion-e2e-ekspor");
