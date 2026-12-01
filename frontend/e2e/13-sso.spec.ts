import { expect, test, type Browser, type Page } from "@playwright/test";
import { WEB } from "./bantu";
import { OIDC_ISSUER } from "./konstanta";

// Prompt A7: SSO lewat alur OIDC sungguhan (halaman masuk → IdP → callback). Hanya IdP-nya yang tiruan: halaman login
// tiruan meminta subjek dan klaim tambahan, lalu menerbitkan ID token bertanda tangan. Data: seeds/e2e_sso.sql.

// Server mengarahkan galat ke /masuk?galat=…, lalu router meneruskannya ke /login dengan parameter yang sama.

type Identitas = { subjek: string; klaim: Record<string, string | boolean> };

const BARU: Identitas = {
  subjek: "sso-e2e-baru",
  klaim: { email: "sso.baru@contoh.upitra.test", email_verified: true, nim: "MHS-SSO-0001" },
};
const BELUM = { email: "sso.belum@contoh.upitra.test", nim: "MHS-SSO-0002" };

async function halamanBaru(browser: Browser) {
  const konteks = await browser.newContext({ baseURL: WEB });
  return { konteks, halaman: await konteks.newPage() };
}

const saya = (h: Page) => h.context().request.get("/api/saya");

/** Dari tombol SSO sampai kembali ke portal. Mengembalikan alamat callback yang dikunjungi browser. */
async function masukSso(h: Page, identitas: Identitas): Promise<string> {
  await h.goto("/masuk");
  await h.getByRole("link", { name: "Masuk dengan SSO Kampus" }).click();
  await expect(h).toHaveURL(new RegExp(`^${OIDC_ISSUER}/authorize`));
  await h.locator('input[name="username"]').fill(identitas.subjek);
  await h.locator('textarea[name="claims"]').fill(JSON.stringify(identitas.klaim));
  const callback = h.waitForRequest((r) => r.url().startsWith(`${WEB}/api/auth/oidc/callback`));
  await h.locator('[type="submit"]').click();
  const url = (await callback).url();
  await h.waitForURL((u) => u.origin === WEB && !u.pathname.startsWith("/api/"));
  return url;
}

test("mahasiswa masuk lewat SSO pertama kali: akun dibuat dari cermin SIAKAD, login berikutnya memakai akun yang sama", async ({ browser }) => {
  const pertama = await halamanBaru(browser);
  await masukSso(pertama.halaman, BARU);
  await expect(pertama.halaman.getByRole("button", { name: "Keluar" })).toBeVisible();
  const r = await saya(pertama.halaman);
  expect(r.status()).toBe(200);
  const akun = (await r.json()) as { id: string; nama: string; email: string; tipe: string; peran: Array<{ peran: string }> };
  // Nama berasal dari SIAKAD: IdP tidak mengirim nama.
  expect(akun).toMatchObject({ nama: "Mahasiswa SSO Baru", email: BARU.klaim.email, tipe: "kampus" });
  expect(akun.peran.map((p) => p.peran)).toEqual(["mahasiswa"]);

  const kedua = await halamanBaru(browser);
  await masukSso(kedua.halaman, BARU);
  expect(((await (await saya(kedua.halaman)).json()) as { id: string }).id).toBe(akun.id);
  await pertama.konteks.close();
  await kedua.konteks.close();
});

test("email yang belum diverifikasi IdP ditolak; identitas yang sama diterima setelah terverifikasi", async ({ browser }) => {
  const ditolak = await halamanBaru(browser);
  await masukSso(ditolak.halaman, { subjek: "sso-e2e-belum", klaim: { ...BELUM, email_verified: false } });
  await expect(ditolak.halaman).toHaveURL(/\/login\?galat=akun_belum_terdaftar$/);
  await expect(ditolak.halaman.getByRole("alert")).toContainText("akun_belum_terdaftar");
  expect((await saya(ditolak.halaman)).status()).toBe(401);
  await ditolak.konteks.close();

  // Pembanding: satu-satunya yang berbeda adalah email_verified, jadi itulah sebab penolakan di atas.
  const diterima = await halamanBaru(browser);
  await masukSso(diterima.halaman, { subjek: "sso-e2e-belum", klaim: { ...BELUM, email_verified: true } });
  await expect(diterima.halaman.getByRole("button", { name: "Keluar" })).toBeVisible();
  expect((await saya(diterima.halaman)).status()).toBe(200);
  await diterima.konteks.close();
});

test("state yang dipakai ulang ditolak dan tidak membuat sesi", async ({ browser }) => {
  const asli = await halamanBaru(browser);
  const callback = await masukSso(asli.halaman, BARU);
  expect((await saya(asli.halaman)).status()).toBe(200);

  const ulang = await halamanBaru(browser);
  await ulang.halaman.goto(callback);
  await expect(ulang.halaman).toHaveURL(/\/login\?galat=sso_state_tidak_valid$/);
  expect((await saya(ulang.halaman)).status()).toBe(401);
  await asli.konteks.close();
  await ulang.konteks.close();
});
