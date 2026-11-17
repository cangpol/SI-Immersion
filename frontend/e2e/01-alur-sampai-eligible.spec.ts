import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { AKUN, NAMA, PDF, api, badgeStatus, bukaDariInbox, lakukan, masuk } from "./bantu";

// Kriteria selesai Prompt 8: mahasiswa mendaftar sampai berstatus Eligible lewat UI sungguhan, tiap langkah oleh
// peran pemiliknya dan lewat satu pintu aksi.
test("mahasiswa mendaftar, Staf Biro memverifikasi, Kaprodi menyetujui: berstatus Eligible", async ({ browser }) => {
  // --- Mahasiswa: data akademik terkunci, isi formulir, unggah dokumen, ajukan
  const mhs = await masuk(browser, AKUN.mhs1);
  const h = mhs.halaman;
  await h.goto("/modul/berkas");
  await expect(h.getByRole("heading", { level: 1, name: "Daftar Immersion" })).toBeVisible();
  const akademik = h.getByRole("region", { name: "Data akademik" });
  await expect(akademik).toContainText("3,75");
  await expect(akademik).toContainText("Terkunci");
  await expect(akademik.locator("input, textarea, select")).toHaveCount(0);

  await h.getByRole("button", { name: "Mulai pendaftaran" }).click();
  await expect(h.getByRole("region", { name: "Cek eligibilitas" })).toContainText("Semua syarat akademik terpenuhi.");
  await expect(h.getByRole("button", { name: "Ajukan" })).toBeDisabled(); // dokumen belum diunggah

  await h.getByLabel("Minat").fill("Analitik data");
  await h.getByLabel("Motivasi").fill("Ingin menerapkan ilmu di industri.");
  await expect(h.getByText("Draf tersimpan otomatis.")).toBeVisible();

  await h.getByLabel("Berkas untuk CV").setInputFiles({ name: "cv.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("cv.pdf")).toBeVisible();
  await expect(h.getByRole("button", { name: "Ajukan" })).toBeDisabled(); // masih kurang portofolio
  await h.getByLabel("Berkas untuk Portofolio").setInputFiles({ name: "portofolio.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(h.getByText("portofolio.pdf")).toBeVisible();

  await expect(h.getByRole("button", { name: "Ajukan" })).toBeEnabled();
  await lakukan(h, "Ajukan");
  await expect(badgeStatus(h, "Diajukan")).toBeVisible();
  await expect(h.getByRole("button", { name: /Unggah|Ganti/ })).toHaveCount(0); // terkunci setelah diajukan
  await expect(h.getByLabel("Minat")).toHaveCount(0);

  // --- Staf Biro: melihat berkas dari Inbox, mengunduh dokumen lewat tautan bertanda tangan, memverifikasi
  const staf = await masuk(browser, AKUN.staf);
  const idBerkas = await bukaDariInbox(staf, NAMA.mhs1);
  const s = staf.halaman;
  await expect(s.getByRole("region", { name: "Cek eligibilitas" })).toContainText("Semua syarat akademik terpenuhi.");
  await expect(s.getByRole("region", { name: "Cek eligibilitas" })).toContainText("Hasil pemeriksaan tersimpan");
  await expect(s.locator("textarea, input[type=text], input[type=number]")).toHaveCount(0); // peninjau tidak mengisi atas nama
  const [unduhan] = await Promise.all([s.waitForEvent("download"), s.getByRole("button", { name: "Unduh CV" }).click()]);
  expect(readFileSync(await unduhan.path()).equals(PDF)).toBe(true); // isi persis sama dengan yang diunggah

  // Tombol milik peran lain tidak ada; dipaksa lewat API: urutan salah (belum diverifikasi) ditolak 409.
  await expect(s.getByRole("region", { name: "Tindakan" }).getByRole("button", { name: "Setujui eligibilitas" })).toHaveCount(0);
  const terlalu_dini = await api(staf.konteks, "POST", `/api/berkas/${idBerkas}/aksi`, { aksi: "setujui_eligibilitas" });
  expect(terlalu_dini.status()).toBe(409);
  await lakukan(s, "Verifikasi");
  await expect(badgeStatus(s, "Terverifikasi")).toBeVisible();
  // Setelah terverifikasi, aksinya sah dari status ini tetapi bukan milik Staf Biro: peran salah ditolak 403.
  const salah_peran = await api(staf.konteks, "POST", `/api/berkas/${idBerkas}/aksi`, { aksi: "setujui_eligibilitas" });
  expect(salah_peran.status()).toBe(403);

  // --- Kaprodi prodinya: validasi akademik
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  await bukaDariInbox(kaprodi, NAMA.mhs1);
  const k = kaprodi.halaman;
  await expect(k.getByRole("region", { name: "Tindakan" }).getByRole("button", { name: "Verifikasi" })).toHaveCount(0);
  await lakukan(k, "Setujui eligibilitas");
  await expect(badgeStatus(k, "Eligible")).toBeVisible();

  // --- Hasil: status Eligible di server, hasil per syarat tersimpan dan lolos semua, mahasiswa melihatnya terkunci
  const detail = await (await api(mhs.konteks, "GET", `/api/berkas/${idBerkas}`)).json();
  expect(detail.status).toBe("eligible");
  expect(detail.pendaftaran.eligibilitas_langsung).toBe(false);
  expect(detail.pendaftaran.eligibilitas).toHaveLength(4);
  expect(detail.pendaftaran.eligibilitas.every((e: { lolos: boolean }) => e.lolos)).toBe(true);

  await h.reload();
  await expect(badgeStatus(h, "Eligible")).toBeVisible();
  await expect(h.getByRole("button", { name: /Unggah|Ganti|Ajukan/ })).toHaveCount(0);

  // Antrean peninjau kosong untuk berkas ini: tugas hilang sendiri begitu status berpindah.
  await staf.halaman.goto("/");
  await expect(staf.halaman.getByRole("link", { name: NAMA.mhs1 })).toHaveCount(0);

  for (const s2 of [mhs, staf, kaprodi]) await s2.konteks.close();
});
