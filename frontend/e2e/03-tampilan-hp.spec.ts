import { expect, test, type Page } from "@playwright/test";
import { AKUN, masuk, mulaiPendaftaran } from "./bantu";

const HP = { width: 375, height: 800 };

async function tanpaOverflow(h: Page, nama: string) {
  const [lebarIsi, lebarLayar] = await h.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
  expect(lebarIsi, `${nama}: tidak boleh ada scroll horizontal`).toBeLessThanOrEqual(lebarLayar);
}

/** Target sentuh minimal 44 px untuk semua kontrol yang tampak (CLAUDE.md, halaman mahasiswa mobile-first). */
async function targetSentuhCukup(h: Page, nama: string) {
  const kecil = await h.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("button, a[href], select, textarea, input:not([type=file])")]
      .filter((e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== "hidden")
      .map((e) => ({ el: e, r: e.getBoundingClientRect() }))
      // Tautan "Lewati ke konten utama" tersembunyi secara visual (1x1) sampai mendapat fokus keyboard.
      .filter(({ r }) => r.width > 1 && r.height > 1 && (r.height < 43.5 || r.width < 43.5))
      // Tautan di dalam teks berjalan dikecualikan (WCAG 2.5.8: inline).
      .filter(({ el }) => !(el.tagName === "A" && el.closest("p, li") && getComputedStyle(el).display === "inline"))
      .map(({ el, r }) => `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 30)}" ${Math.round(r.width)}x${Math.round(r.height)}`),
  );
  expect(kecil, `${nama}: kontrol lebih kecil dari 44 px`).toEqual([]);
}

test("halaman Daftar Immersion nyaman di HP: tanpa scroll horizontal dan target sentuh 44 px", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs5, HP);
  const h = mhs.halaman;
  await h.goto("/modul/berkas");
  await expect(h.getByRole("button", { name: "Mulai pendaftaran" })).toBeVisible();
  await tanpaOverflow(h, "sebelum mendaftar");
  await targetSentuhCukup(h, "sebelum mendaftar");

  await mulaiPendaftaran(mhs);
  await h.getByLabel("Minat").fill("Pemasaran digital");
  await expect(h.getByText("Draf tersimpan otomatis.")).toBeVisible();
  await tanpaOverflow(h, "formulir draf");
  await targetSentuhCukup(h, "formulir draf");
  await mhs.konteks.close();
});
