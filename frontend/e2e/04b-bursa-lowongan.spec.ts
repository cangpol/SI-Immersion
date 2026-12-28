import { devices, expect, test } from "@playwright/test";
import { api, masuk } from "./bantu";

// Mencari lowongan sampai menjadikannya preferensi, di laptop dan di HP. Memakai Mahasiswa Contoh 6 yang menjadi Matching
// di spek 04; preferensinya dikosongkan lagi di akhir karena spek 05 mulai dari daftar kosong.
const MHS6 = "mhs6@contoh.upitra.test";

test("Bursa lowongan: cari, bandingkan, jadikan preferensi, lalu hapus dari HP", async ({ browser }) => {
  const { halaman: m, konteks } = await masuk(browser, MHS6);

  // --- Laptop: dari Beranda, saring, buka rincian di sebelah daftar
  await m.goto("/");
  await m.getByRole("region", { name: "Lowongan yang cocok untuk Anda" }).getByRole("link", { name: "Cari magang" }).click();
  await expect(m.getByRole("heading", { name: "2 lowongan" })).toBeVisible();
  await m.getByLabel("Cari posisi, mitra, atau keahlian").fill("react web");
  await expect(m.getByRole("heading", { name: "1 lowongan" })).toBeVisible();
  await m.getByRole("button", { name: /Pengembang Web/ }).click();
  const rincian = m.getByRole("region", { name: "Pengembang Web" });
  await rincian.getByRole("button", { name: "Jadikan preferensi (1 dari 3)" }).click();
  await expect(rincian.getByText("Preferensi ke-1 Anda")).toBeVisible();
  await expect(m.getByRole("heading", { name: "1 lowongan" })).toBeVisible();

  // Tersimpan di satu tempat yang sama: preferensi berkas.
  const saya = await (await api(konteks, "GET", "/api/pendaftaran/saya")).json();
  const url = `/api/berkas/${saya.berkas_id}/preferensi`;
  const tersimpan = await (await api(konteks, "GET", url)).json();
  expect(tersimpan.dipilih.map((l: { judul: string }) => l.judul)).toEqual(["Pengembang Web"]);

  // --- HP: satu kolom, daftar dan rincian bergantian, tanpa gulir ke samping
  await m.setViewportSize(devices["Pixel 7"].viewport);
  await m.goto("/modul/lowongan");
  await expect(m.getByRole("region", { name: "Pengembang Web" })).toBeHidden();
  // Saringan dilipat agar daftar langsung terlihat.
  await expect(m.getByLabel("Lokasi")).toBeHidden();
  await m.getByRole("button", { name: "Saringan dan urutan" }).click();
  await m.getByLabel("Lokasi").selectOption("Bandung");
  await expect(m.getByRole("heading", { name: "1 lowongan" })).toBeVisible();
  await m.getByLabel("Lokasi").selectOption("");
  await m.getByRole("region", { name: "2 lowongan" }).getByRole("button", { name: /Pengembang Web/ }).click();
  await expect(rincian).toBeVisible();
  await expect(m.getByRole("heading", { name: "2 lowongan" })).toBeHidden();
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await rincian.getByRole("button", { name: "Hapus dari preferensi" }).click();
  await expect(rincian.getByRole("button", { name: "Jadikan preferensi (1 dari 3)" })).toBeVisible();
  await m.goBack();
  await expect(m.getByRole("heading", { name: "2 lowongan" })).toBeVisible();

  // Mahasiswa hanya membaca di sini: Staf Biro memakai modul Mitra dan Matching.
  expect((await (await api(konteks, "GET", url)).json()).dipilih).toEqual([]);
  await konteks.close();
});
