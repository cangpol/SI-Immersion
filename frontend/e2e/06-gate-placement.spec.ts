import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { AKUN, api, badgeStatus, masuk } from "./bantu";

// Gate Placement, dilanjutkan dari spek 05 (Mahasiswa Contoh 6 sudah LA Lengkap). Sekaligus menguji delegasi penetap
// lewat antarmuka: Rektor mendelegasikan Placement kepada WR Akademik, sehingga paket langsung dari diajukan ke WR
// (tanpa rekomendasi) dan Rektor tidak lagi berwenang atasnya.
const NAMA_6 = "Mahasiswa Contoh 6";

test("Gate Placement: penetap didelegasikan ke WR Akademik, berkas LA Lengkap menjadi Berjalan, SK atas nama WR", async ({ browser }) => {
  const rektor = await masuk(browser, AKUN.rektor);
  const staf = await masuk(browser, AKUN.staf);
  const wr = await masuk(browser, AKUN.wr);
  const mhs6 = await masuk(browser, AKUN.mhs6);
  const idBerkas = (await (await api(mhs6.konteks, "GET", "/api/pendaftaran/saya")).json()).berkas_id as string;
  expect((await (await api(mhs6.konteks, "GET", `/api/berkas/${idBerkas}`)).json()).status).toBe("la_lengkap");

  // --- Rektor mendelegasikan Gate Placement kepada WR Akademik (hanya Rektor yang melihat pilihan)
  const r = rektor.halaman;
  await r.goto("/modul/gate");
  await r.getByRole("tab", { name: "Penetap gate" }).click();
  await r.getByLabel("Penetap Gate Placement").selectOption("wr_akademik");
  await r.getByRole("button", { name: "Simpan penetap" }).click();
  await expect(r.getByText("Penetap gate disimpan").first()).toBeVisible();
  await wr.halaman.goto("/modul/gate");
  await wr.halaman.getByRole("tab", { name: "Penetap gate" }).click();
  await expect(wr.halaman.getByRole("combobox")).toHaveCount(0); // WR hanya membaca
  expect((await api(wr.konteks, "PUT", "/api/gate/konfigurasi/placement", { peran_penetap: "wr_akademik" })).status()).toBe(403);

  // --- Biro menyusun paket Placement: hanya berkas LA Lengkap yang layak; KRS dan biaya ditampilkan sebagai belum tersedia
  const s = staf.halaman;
  await s.goto("/modul/gate");
  await s.getByRole("button", { name: "Susun paket" }).click();
  const dialog = s.getByRole("dialog", { name: "Susun paket gate" });
  await dialog.getByRole("option", { name: "Immersion Contoh 1" }).waitFor({ state: "attached" });
  await dialog.getByLabel("Jenis gate").selectOption("placement");
  await dialog.getByLabel("Periode").selectOption({ label: "Immersion Contoh 1" });
  await dialog.getByRole("button", { name: "Susun paket" }).click();
  const hasil = s.getByRole("region", { name: "Paket disusun" });
  await expect(hasil).toContainText("Gate Placement");
  await expect(hasil).toContainText("1 berkas masuk paket");
  await hasil.getByRole("link", { name: "Buka paket", exact: true }).click();
  await expect(s.getByRole("heading", { name: /Gate Placement/ })).toBeVisible();
  const idPaket = s.url().split("/").pop()!;
  await expect(s.getByRole("table")).toContainText(NAMA_6);
  const belum = s.getByRole("list", { name: "Belum tersedia" });
  await expect(belum).toContainText("KRS");
  await expect(belum).toContainText("biaya");
  await s.getByRole("button", { name: "Ajukan paket" }).click();
  await s.getByRole("dialog").getByRole("button", { name: "Ajukan paket" }).click();
  await expect(s.getByText("Paket diajukan").first()).toBeVisible();

  // --- Penetapnya WR Akademik: tanpa langkah rekomendasi; Rektor tidak berwenang
  const w = wr.halaman;
  await w.goto("/modul/gate");
  await expect(w.getByText("Menunggu Anda")).toBeVisible();
  await w.getByRole("link", { name: /Buka paket Gate Placement/ }).click();
  await expect(w.getByRole("button", { name: "Rekomendasikan" })).toHaveCount(0);
  expect((await api(wr.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "rekomendasikan" })).status()).toBe(409);
  expect((await api(rektor.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "tetapkan" })).status()).toBe(403);
  await w.getByRole("button", { name: "Tetapkan paket" }).click();
  await w.getByRole("dialog").getByRole("button", { name: "Tetapkan paket" }).click();
  await expect(w.getByText("Paket ditetapkan").first()).toBeVisible();
  await expect(w.getByRole("region", { name: /Gate Placement/ })).toContainText(/SK\/GATE-PLCM\/\d{4}\/0001/);
  await expect(w.getByRole("table").getByRole("row").filter({ hasText: NAMA_6 })).toContainText("Lolos");

  // --- Berkas berpindah ke Berjalan (Tahap 5)
  await mhs6.halaman.goto(`/modul/berkas/${idBerkas}`);
  await expect(badgeStatus(mhs6.halaman, "Berjalan")).toBeVisible();
  expect((await (await api(mhs6.konteks, "GET", `/api/berkas/${idBerkas}`)).json()).status).toBe("berjalan");

  // --- SK atas nama WR Akademik
  const [unduhan] = await Promise.all([w.waitForEvent("download"), w.getByRole("link", { name: "Unduh SK (PDF)" }).click()]);
  expect(unduhan.suggestedFilename()).toMatch(/^SK-GATE-PLCM-\d{4}-0001\.pdf$/);
  const pdf = readFileSync(await unduhan.path()).toString("latin1");
  for (const harus of ["SURAT KEPUTUSAN WAKIL REKTOR AKADEMIK", "GATE PLACEMENT", NAMA_6, "Pelaksanaan (Tahap 5)"]) {
    expect(pdf, `SK memuat ${harus}`).toContain(harus);
  }

  // --- Rektor mengembalikan konfigurasi supaya tidak menyisakan keadaan yang aneh
  await r.getByLabel("Penetap Gate Placement").selectOption("rektor");
  await r.getByRole("button", { name: "Simpan penetap" }).click();
  await expect(r.getByText("Penetap gate disimpan").first()).toBeVisible();

  for (const x of [rektor, staf, wr, mhs6]) await x.konteks.close();
});
