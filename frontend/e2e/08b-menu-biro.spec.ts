import { expect, test } from "@playwright/test";
import { AKUN, api, masuk } from "./bantu";

// Menu Biro Immersion (Berkas, Pelaksanaan, Presensi, Laporan) dan dashboard Mitra serta Keuangan membuka data sungguhan,
// bukan halaman sementara. Bergantung pada spek 04 sampai 08: Mahasiswa Contoh 6 sudah Berjalan, punya logbook dan absen.
const NAMA = "Mahasiswa Contoh 6";

test("Biro memantau berkas, logbook, kehadiran, dan laporan tanpa tombol persetujuan", async ({ browser }) => {
  const staf = await masuk(browser, AKUN.staf);
  const h = staf.halaman;

  await h.goto("/modul/berkas");
  await h.getByRole("searchbox").fill(NAMA);
  await h.getByRole("link", { name: `Buka berkas ${NAMA}` }).click();
  await expect(h.getByRole("main").getByText(NAMA).first()).toBeVisible();
  await h.getByRole("link", { name: "Kembali ke Berkas" }).click();
  await expect(h.getByRole("heading", { name: "Cari berkas mahasiswa" })).toBeVisible();

  await h.goto("/modul/pelaksanaan");
  await h.getByRole("link", { name: `Buka logbook ${NAMA}` }).click();
  await expect(h.getByRole("heading", { name: NAMA })).toBeVisible();
  await h.getByRole("link", { name: /^Baca logbook minggu ke-/ }).first().click();
  await expect(h.getByRole("heading", { name: /^Logbook minggu ke-/ })).toBeVisible();
  await expect(h.getByRole("button", { name: /Konfirmasi|Validasi|Kembalikan/ })).toHaveCount(0);

  await h.goto("/modul/presensi");
  await expect(h.getByRole("table", { name: "Persentase kehadiran per program" })).toBeVisible();
  await h.getByRole("link", { name: `Buka kehadiran ${NAMA}` }).click();
  await expect(h.getByRole("heading", { name: "Kehadiran mahasiswa" })).toBeVisible();
  await expect(h.getByRole("link", { name: "Kembali ke Presensi" })).toBeVisible();

  await h.goto("/modul/laporan");
  const unduhan = h.waitForEvent("download");
  await h.getByRole("link", { name: "Unduh Rekap periode (CSV)" }).click();
  expect(await (await unduhan).failure()).toBeNull();

  // Tidak ada satu pun menu Biro yang berujung "belum dibuka".
  for (const email of [AKUN.staf, AKUN.kepala]) {
    const s = await masuk(browser, email);
    const { menu } = (await (await api(s.konteks, "GET", "/api/saya")).json()) as { menu: string[] };
    for (const kode of menu) {
      await s.halaman.goto(`/modul/${kode}`);
      await expect(s.halaman.getByRole("heading", { level: 1 })).toBeVisible();
      await expect(s.halaman.getByText("belum dibuka"), `menu ${kode} untuk ${email}`).toHaveCount(0);
    }
    await s.konteks.close();
  }
  await staf.konteks.close();
});

test("Dashboard Mitra dan Keuangan memuat periode dan angkanya", async ({ browser }) => {
  for (const [email, tabel] of [
    [AKUN.pic, "Kandidat, peserta, dan kapasitas per mitra"],
    [AKUN.keuangan, "Persentase tagihan yang sudah lunas per program"],
  ] as const) {
    const s = await masuk(browser, email);
    await s.halaman.goto("/");
    await expect(s.halaman.getByLabel("Periode (dashboard)")).toBeVisible();
    await expect(s.halaman.getByRole("table", { name: tabel })).toBeVisible();
    await s.konteks.close();
  }
  // PIC Mitra melihat jumlahnya, bukan isinya.
  const pic = await masuk(browser, AKUN.pic);
  await pic.halaman.goto("/modul/pelaksanaan");
  await expect(pic.halaman.getByText(NAMA)).toBeVisible();
  await expect(pic.halaman.getByText("Ringkasan saja").first()).toBeVisible();
  await pic.konteks.close();
});
