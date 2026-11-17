import { expect, test } from "@playwright/test";
import { AKUN, NAMA, PDF, api, badgeStatus, bukaDariInbox, lakukan, masuk, mulaiPendaftaran } from "./bantu";

test("IPK di bawah syarat: tombol Ajukan nonaktif dan server juga menolak", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs3); // IPK 2,95 < 3,00
  const h = mhs.halaman;
  const id = await mulaiPendaftaran(mhs);

  const elig = h.getByRole("region", { name: "Cek eligibilitas" });
  await expect(elig).toContainText("Ada syarat yang belum terpenuhi.");
  await expect(elig).toContainText("Belum lolos");
  await expect(elig).toContainText("IPK 2,95 kurang dari minimum");
  await h.getByLabel("Berkas untuk CV").setInputFiles({ name: "cv.pdf", mimeType: "application/pdf", buffer: PDF });
  await h.getByLabel("Berkas untuk Portofolio").setInputFiles({ name: "p.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("p.pdf")).toBeVisible();
  const ajukan = h.getByRole("button", { name: "Ajukan" });
  await expect(ajukan).toBeDisabled(); // dokumen lengkap, tetapi IPK tidak memenuhi

  // Tombol bukan pengaman: dipaksa lewat API pun ditolak server dengan penjelasan.
  const paksa = await api(mhs.konteks, "POST", `/api/berkas/${id}/aksi`, { aksi: "ajukan" });
  expect(paksa.status()).toBe(422);
  expect((await paksa.json()).pesan).toContain("IPK 2,95");
  const detail = await (await api(mhs.konteks, "GET", `/api/berkas/${id}`)).json();
  expect(detail.status).toBe("draf");
  await mhs.konteks.close();
});

test("tidak ada isian IPK, SKS, atau semester yang bisa diketik mahasiswa", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs2); // IPK 3,40
  const h = mhs.halaman;
  const id = await mulaiPendaftaran(mhs);

  // Seluruh kontrol isian di halaman: hanya program, minat, motivasi, dan pemilih berkas dokumen.
  const label = await h.locator("main input, main textarea, main select").evaluateAll((el) =>
    el.map((e) => (e as HTMLInputElement).labels?.[0]?.textContent?.trim() ?? e.getAttribute("aria-label") ?? "(tanpa label)").sort(),
  );
  expect(label).toEqual(["Berkas untuk CV", "Berkas untuk Portofolio", "Minat", "Motivasi", "Program (skema)"].sort());
  await expect(h.locator("main input[type=number]")).toHaveCount(0);
  const akademik = h.getByRole("region", { name: "Data akademik" });
  await expect(akademik).toContainText("3,40");
  await expect(akademik.locator("input, textarea, select")).toHaveCount(0);

  // Server menolak field akademik (dan status) di semua pintu isian mahasiswa; data SIAKAD tidak berubah.
  for (const [metode, path] of [["PUT", `/api/berkas/${id}/isian`], ["POST", "/api/pendaftaran"]] as const) {
    for (const tambahan of [{ ipk: 4 }, { sks_lulus: 144 }, { semester: 8 }, { status: "eligible" }]) {
      const r = await api(mhs.konteks, metode, path, { ...(metode === "POST" ? { program_id: crypto.randomUUID() } : { minat: "x" }), ...tambahan });
      expect([400, 422], `${metode} ${path} ${JSON.stringify(tambahan)}`).toContain(r.status());
    }
  }
  const saya = await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json();
  expect(saya.mahasiswa.ipk).toBe(3.4);
  expect(saya.mahasiswa.sks_lulus).toBe(88);
  await mhs.konteks.close();
});

test("revisi selalu kembali ke pengaju: dikembalikan dengan alasan, diperbaiki, diajukan lagi", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs2);
  const h = mhs.halaman;
  await h.goto("/modul/berkas");
  await h.getByLabel("Berkas untuk CV").setInputFiles({ name: "cv.pdf", mimeType: "application/pdf", buffer: PDF });
  await h.getByLabel("Berkas untuk Portofolio").setInputFiles({ name: "portofolio.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("portofolio.pdf")).toBeVisible();
  await lakukan(h, "Ajukan");
  await expect(badgeStatus(h, "Diajukan")).toBeVisible();

  const staf = await masuk(browser, AKUN.staf);
  await bukaDariInbox(staf, NAMA.mhs2);
  // Alasan wajib: tanpa alasan dialog menjelaskan apa yang harus diisi dan berkas tidak berubah.
  await staf.halaman.getByRole("region", { name: "Tindakan" }).getByRole("button", { name: "Kembalikan untuk revisi" }).click();
  const dialog = staf.halaman.getByRole("dialog");
  await dialog.getByRole("button", { name: "Kembalikan untuk revisi" }).click();
  await expect(dialog).toContainText("Tulis alasan singkat");
  await dialog.getByLabel("Alasan").fill("Portofolio belum memuat tautan proyek.");
  await dialog.getByRole("button", { name: "Kembalikan untuk revisi" }).click();
  await expect(dialog).toBeHidden();
  await expect(badgeStatus(staf.halaman, "Draf")).toBeVisible();

  // Kembali ke mahasiswa pengaju: alasan terlihat, isian terbuka lagi.
  await h.reload();
  await expect(h.getByRole("alert").filter({ hasText: "Berkas dikembalikan untuk revisi" })).toContainText("Portofolio belum memuat tautan proyek.");
  await h.getByLabel("Minat").fill("Perbaikan setelah revisi");
  await expect(h.getByText("Draf tersimpan otomatis.")).toBeVisible();
  await h.getByLabel("Berkas untuk Portofolio").setInputFiles({ name: "portofolio-v2.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText(/portofolio-v2\.pdf.*versi 2/)).toBeVisible();
  await lakukan(h, "Ajukan");
  await expect(badgeStatus(h, "Diajukan")).toBeVisible();
  for (const s of [mhs, staf]) await s.konteks.close();
});

test("Kaprodi prodi lain tidak bisa melihat berkas di luar cakupannya", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs4); // prodi Manajemen
  const id = await mulaiPendaftaran(mhs);

  const kaprodi = await masuk(browser, AKUN.kaprodiTI); // Kaprodi Teknik Informatika
  await kaprodi.halaman.goto(`/modul/berkas/${id}`);
  await expect(kaprodi.halaman.getByRole("alert")).toContainText("di luar cakupan");
  await expect(kaprodi.halaman.getByRole("region", { name: "Data akademik" })).toHaveCount(0);
  expect((await api(kaprodi.konteks, "GET", `/api/berkas/${id}`)).status()).toBe(403);
  expect((await api(kaprodi.konteks, "POST", `/api/berkas/${id}/aksi`, { aksi: "setujui_eligibilitas" })).status()).toBe(403);
  for (const s of [mhs, kaprodi]) await s.konteks.close();
});
