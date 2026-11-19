import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Browser, type BrowserContext, type Page } from "@playwright/test";

/** Alamat frontend e2e (lihat playwright.config.ts). Semua permintaan API lewat proxy Vite, seperti pengguna sungguhan. */
export const WEB = "http://localhost:5174";

/** Akun dari backend/seeds/dev.sql. */
export const AKUN = {
  mhs1: "mhs1@contoh.upitra.test", // TI, IPK 3,75
  mhs2: "mhs2@contoh.upitra.test", // TI, IPK 3,40
  mhs3: "mhs3@contoh.upitra.test", // TI, IPK 2,95 (di bawah syarat 3,00)
  mhs4: "mhs4@contoh.upitra.test", // MJ
  mhs5: "mhs5@contoh.upitra.test", // MJ
  staf: "staf.biro@contoh.upitra.test",
  kaprodiTI: "kaprodi@contoh.upitra.test",
  dekan: "dekan@contoh.upitra.test",
  wr: "wr@contoh.upitra.test",
  rektor: "rektor@contoh.upitra.test",
  mhs6: "mhs6@contoh.upitra.test", // TI, IPK 3,55 (e2e_m5.sql)
  mentor: "mentor@mitra-a.contoh.test",
  dosen: "dosen@contoh.upitra.test",
  pic: "pic@mitra-a.contoh.test",
  kepala: "kepala.biro@contoh.upitra.test",
  baa: "baa@contoh.upitra.test",
  keuangan: "keuangan@contoh.upitra.test",
} as const;

export const NAMA = {
  mhs1: "Mahasiswa Contoh 1",
  mhs2: "Mahasiswa Contoh 2",
  mhs3: "Mahasiswa Contoh 3",
} as const;

/** PDF minimal; server menentukan jenis dari isinya (magic bytes). */
export const PDF = Buffer.from("%PDF-1.7\n1 0 obj << >> endobj\n%%EOF\n");

/** PNG minimal (hanya tanda tangan berkas); server membaca jenis dari isinya. */
export const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0]);

export type Sesi = { konteks: BrowserContext; halaman: Page };

export type Lokasi = { latitude: number; longitude: number; accuracy: number };

/**
 * Seperti `masuk`, tetapi dengan izin kamera dan lokasi palsu (mahasiswa memakai HP). Kamera berasal dari argumen peluncur
 * di playwright.config.ts; lokasi dapat digeser lewat `konteks.setGeolocation`. Ubin peta OpenStreetMap diblokir supaya tes
 * tidak bergantung pada internet.
 */
export async function masukDenganPerangkat(browser: Browser, email: string, viewport: { width: number; height: number }, lokasi: Lokasi): Promise<Sesi> {
  const konteks = await browser.newContext({ baseURL: WEB, viewport, permissions: ["geolocation", "camera"], geolocation: lokasi });
  await konteks.route("**/tile.openstreetmap.org/**", (r) => r.abort());
  const r = await konteks.request.post("/api/auth/dev/masuk", { data: { email } });
  expect(r.ok(), `masuk sebagai ${email}`).toBeTruthy();
  return { konteks, halaman: await konteks.newPage() };
}

/** Masuk lewat satu-satunya jalur pengembangan (POST /api/auth/dev/masuk); cookie sesi dan CSRF tersimpan di konteks. */
export async function masuk(browser: Browser, email: string, viewport = { width: 1280, height: 900 }): Promise<Sesi> {
  const konteks = await browser.newContext({ baseURL: WEB, viewport });
  const r = await konteks.request.post("/api/auth/dev/masuk", { data: { email } });
  expect(r.ok(), `masuk sebagai ${email}`).toBeTruthy();
  return { konteks, halaman: await konteks.newPage() };
}

/** Permintaan API langsung dengan cookie sesi dan token CSRF konteks ini (untuk memeriksa apa yang ditolak server). */
export async function api(konteks: BrowserContext, metode: "GET" | "POST" | "PUT", path: string, data?: unknown) {
  const csrf = (await konteks.cookies()).find((c) => c.name === "csrf")?.value ?? "";
  return konteks.request.fetch(path, { method: metode, data, headers: { "X-CSRF-Token": csrf } });
}

/** Nomor berkas dari alamat halaman detail (`/modul/berkas/<id>`). */
export function idDariUrl(url: string): string {
  const id = url.split("/modul/berkas/")[1];
  if (!id) throw new Error(`Alamat bukan halaman detail berkas: ${url}`);
  return id;
}

/** Mahasiswa memilih program dan memulai pendaftaran; mengembalikan nomor berkas. */
export async function mulaiPendaftaran(s: Sesi): Promise<string> {
  await s.halaman.goto("/modul/berkas");
  await s.halaman.getByRole("button", { name: "Mulai pendaftaran" }).click();
  await expect(s.halaman.getByRole("region", { name: "Cek eligibilitas" })).toBeVisible();
  const saya = await (await api(s.konteks, "GET", "/api/pendaftaran/saya")).json();
  return saya.berkas_id as string;
}

/** Peninjau membuka berkas dari nama di Inbox (jalur yang dipakai pengguna sungguhan). */
export async function bukaDariInbox(s: Sesi, nama: string): Promise<string> {
  await s.halaman.goto("/");
  await s.halaman.getByRole("link", { name: nama }).click();
  await expect(s.halaman.getByRole("region", { name: "Cek eligibilitas" })).toBeVisible();
  return idDariUrl(s.halaman.url());
}

/** Menjalankan satu aksi lewat tombol di kartu Tindakan lalu dialog konfirmasinya. */
export async function lakukan(halaman: Page, tombol: string, alasan?: string) {
  await halaman.getByRole("region", { name: "Tindakan" }).getByRole("button", { name: tombol }).click();
  const dialog = halaman.getByRole("dialog");
  if (alasan) await dialog.getByLabel("Alasan").fill(alasan);
  await dialog.getByRole("button", { name: tombol }).click();
  await expect(dialog).toBeHidden();
}

/** Status berkas pada kepala halaman (badge status). */
export function badgeStatus(halaman: Page, teks: string) {
  return halaman.getByRole("main").getByText(teks, { exact: true }).first();
}

/**
 * Mahasiswa mendaftar sampai berstatus Eligible, semuanya lewat antarmuka: isi formulir, unggah dokumen, ajukan;
 * Staf Biro memverifikasi; Kaprodi prodinya menyetujui. Mengembalikan nomor berkas.
 */
export async function daftarSampaiEligible(browser: Browser, email: string, nama: string): Promise<string> {
  const mhs = await masuk(browser, email);
  const h = mhs.halaman;
  const id = await mulaiPendaftaran(mhs);
  await h.getByLabel("Minat").fill("analisis data");
  await h.getByLabel("Motivasi").fill("Ingin menerapkan ilmu pada proyek nyata di industri.");
  await expect(h.getByText("Draf tersimpan otomatis.")).toBeVisible();
  await h.getByLabel("Berkas untuk CV").setInputFiles({ name: "cv.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("cv.pdf")).toBeVisible();
  await h.getByLabel("Berkas untuk Portofolio").setInputFiles({ name: "portofolio.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("portofolio.pdf")).toBeVisible();
  await lakukan(h, "Ajukan");
  await expect(badgeStatus(h, "Diajukan")).toBeVisible();

  const staf = await masuk(browser, AKUN.staf);
  await bukaDariInbox(staf, nama);
  await lakukan(staf.halaman, "Verifikasi");
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  await bukaDariInbox(kaprodi, nama);
  await lakukan(kaprodi.halaman, "Setujui eligibilitas");
  await expect(badgeStatus(kaprodi.halaman, "Eligible")).toBeVisible();
  const detail = await (await api(mhs.konteks, "GET", `/api/berkas/${id}`)).json();
  expect(detail.status).toBe("eligible");
  for (const s of [mhs, staf, kaprodi]) await s.konteks.close();
  return id;
}

/**
 * Menjalankan SQL pada database e2e sebagai pemilik skema, lewat kontainer PostgreSQL (seperti siapkan.mjs). HANYA untuk
 * menyiapkan keadaan yang belum punya antarmuka (mis. berkas `dinilai`, karena Gate Completion belum ada); perilaku yang
 * diuji tetap lewat antarmuka.
 */
export function sql(perintah: string): string {
  const env: Record<string, string> = {};
  for (const baris of readFileSync(fileURLToPath(new URL("../../backend/.env", import.meta.url)), "utf8").split(/\r?\n/)) {
    const m = baris.match(/^([A-Z0-9_]+)=(.*)$/);
    if (m?.[1] && m[2] !== undefined) env[m[1]] = m[2].trim();
  }
  const url = new URL(process.env.MIGRATOR_DATABASE_URL ?? env.MIGRATOR_DATABASE_URL ?? "");
  const wadah = process.env.E2E_POSTGRES_CONTAINER ?? "immersion-dev-postgres-1";
  const db = process.env.E2E_DB ?? "immersion_e2e";
  return execFileSync(
    "docker",
    ["exec", "-i", "-e", `PGPASSWORD=${decodeURIComponent(url.password)}`, wadah, "psql", "-h", "127.0.0.1", "-U", decodeURIComponent(url.username), "-d", db, "-v", "ON_ERROR_STOP=1", "-At"],
    { input: perintah, encoding: "utf8" },
  );
}
