import { expect, test } from "@playwright/test";
import { api, daftarSampaiEligible, masuk, mulaiPendaftaran } from "./bantu";

// Kriteria Prompt 8a di layar sungguhan: 79 SKS tertahan (tombol nonaktif dan server menolak 409), 80 SKS lolos sampai
// Eligible. Akun mhs22 (79) dan mhs23 (80) dari seeds/dev.sql. Dijalankan paling akhir supaya berkas barunya tidak ikut
// terhitung di paket gate spek sebelumnya.
const PESAN = "SKS lulus Anda 79 dari minimal 80. Anda bisa mendaftar setelah nilai semester ini masuk SIAKAD.";

test("79 SKS: draf bisa disimpan, tombol Ajukan nonaktif, dan server menolak SKS_BELUM_CUKUP", async ({ browser }) => {
  const mhs = await masuk(browser, "mhs22@contoh.upitra.test", { width: 390, height: 844 });
  const h = mhs.halaman;
  const id = await mulaiPendaftaran(mhs);

  await expect(h.getByRole("region", { name: "Cek eligibilitas" })).toContainText(PESAN);
  await h.getByLabel("Minat").fill("Menunggu nilai semester ini.");
  await expect(h.getByText("Draf tersimpan otomatis.")).toBeVisible();
  await expect(h.getByRole("region", { name: "Tindakan" })).toContainText(PESAN);
  await expect(h.getByRole("button", { name: "Ajukan" })).toBeDisabled();

  const paksa = await api(mhs.konteks, "POST", `/api/berkas/${id}/aksi`, { aksi: "ajukan" });
  expect(paksa.status()).toBe(409);
  expect(await paksa.json()).toEqual({ kode: "SKS_BELUM_CUKUP", pesan: PESAN });
  expect((await (await api(mhs.konteks, "GET", `/api/berkas/${id}`)).json()).status).toBe("draf");
  await mhs.konteks.close();
});

test("80 SKS: lolos cek otomatis, lalu Staf Biro dan Kaprodi sampai Eligible", async ({ browser }) => {
  await daftarSampaiEligible(browser, "mhs23@contoh.upitra.test", "Mahasiswa Contoh 23");
});
