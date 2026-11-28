import { expect, test } from "@playwright/test";
import { AKUN, api, masuk } from "./bantu";

// Prompt R3 di layar sungguhan: Biro IT mendaftarkan dosen lewat impor CSV, memberi lalu mencabut peran; BAA mengunggah
// CSV SIAKAD. Login SSO pertama tidak diuji di sini (tidak ada IdP di e2e); aturannya diuji di backend/tests/pengguna.rs.
// Dijalankan paling akhir supaya pengguna dan mahasiswa tambahannya tidak memengaruhi spek lain.
const IT = "it@contoh.upitra.test";
const EMAIL = "dosen.impor@contoh.upitra.test";
const NAMA = "Dosen Hasil Impor";
const csv = (isi: string, nama: string) => ({ name: nama, mimeType: "text/csv", buffer: Buffer.from(isi, "utf8") });

test("Biro IT: impor dosen dari CSV, beri dan cabut peran, tidak bisa mengubah peran sendiri", async ({ browser }) => {
  const it = await masuk(browser, IT);
  const h = it.halaman;

  await h.goto("/");
  await h.getByRole("navigation", { name: "Menu" }).getByRole("link", { name: "Pengguna" }).click();
  await h.getByRole("link", { name: "Impor dosen dan pejabat" }).click();
  await h.getByLabel("Berkas CSV").setInputFiles(
    csv(`nama,email,peran,kode_prodi,nidn\n${NAMA},${EMAIL},dosen_pembimbing,TI,0000009999\nSaya,${IT},rektor,,\n`, "dosen.csv"),
  );
  await h.getByRole("button", { name: "Pratinjau" }).click();
  await expect(h.getByRole("list", { name: "Baris ditolak" })).toContainText("diri sendiri");
  // Pratinjau tidak menyimpan.
  expect((await (await api(it.konteks, "GET", `/api/pengguna?cari=${EMAIL}`)).json()).total).toBe(0);
  await h.getByRole("button", { name: "Terapkan 1 baris" }).click();
  await expect(h.getByText("Sudah diterapkan.")).toBeVisible();

  await h.getByRole("link", { name: "Kembali ke daftar pengguna" }).click();
  await h.getByPlaceholder("Cari nama atau email").fill(EMAIL);
  await h.getByRole("link", { name: `Kelola peran ${NAMA}` }).click();
  const daftarPeran = h.getByRole("list", { name: "Peran pengguna" });
  await expect(daftarPeran).toContainText("Dosen Pembimbing (Teknik Informatika)");

  await h.getByLabel("Peran", { exact: true }).selectOption("lpm");
  await h.getByRole("button", { name: "Beri peran" }).click();
  await expect(daftarPeran).toContainText("LPM");
  await h.getByRole("button", { name: "Cabut peran LPM" }).click();
  await h.getByRole("dialog").getByLabel("Alasan pencabutan").fill("Salah memilih peran.");
  await h.getByRole("dialog").getByRole("button", { name: "Cabut peran" }).click();
  await expect(daftarPeran).toContainText("Berakhir");

  // Pengguna yang diimpor langsung punya akses dosen, dan bukan akses Biro IT.
  const dosen = await masuk(browser, EMAIL);
  const saya = await (await api(dosen.konteks, "GET", "/api/saya")).json();
  expect(saya.peran.map((p: { peran: string }) => p.peran)).toEqual(["dosen_pembimbing"]);
  expect((await api(dosen.konteks, "GET", "/api/pengguna")).status()).toBe(403);

  // Akun sendiri: tidak ada tombol, dan server menolak bila dipaksa.
  const idSaya = (await (await api(it.konteks, "GET", "/api/saya")).json()).id as string;
  await h.goto(`/modul/pengguna/${idSaya}`);
  await expect(h.getByText(/Peran Anda sendiri tidak dapat diubah/)).toBeVisible();
  await expect(h.getByRole("button", { name: "Beri peran" })).toHaveCount(0);
  expect((await api(it.konteks, "POST", `/api/pengguna/${idSaya}/peran`, { peran: "rektor" })).status()).toBe(403);

  for (const s of [it, dosen]) await s.konteks.close();
});

test("BAA: pratinjau lalu terapkan CSV SIAKAD dari layar Sinkron SIAKAD", async ({ browser }) => {
  const baa = await masuk(browser, AKUN.baa, { width: 390, height: 844 });
  const h = baa.halaman;
  await h.goto("/modul/siakad");
  const status = await (await api(baa.konteks, "GET", "/api/siakad/sinkron")).json();
  await h.getByLabel("Berkas CSV").setInputFiles(
    csv(
      "nim,nama,kode_prodi,semester,ipk,sks_lulus,status_aktif,email\nE2E-0001,Mahasiswa Unggahan,TI,5,\"3,20\",84,aktif,unggahan@contoh.upitra.test\nE2E-0002,Prodi Salah,ZZ,5,3.0,84,aktif,\n",
      "siakad-e2e.csv",
    ),
  );
  await h.getByRole("button", { name: "Pratinjau" }).click();
  await expect(h.getByRole("list", { name: "Mahasiswa yang berubah" })).toContainText("E2E-0001");
  await expect(h.getByRole("list", { name: "Baris ditolak" })).toContainText("ZZ");
  expect((await (await api(baa.konteks, "GET", "/api/siakad/sinkron")).json()).jumlah_mahasiswa).toBe(status.jumlah_mahasiswa);

  await h.getByRole("button", { name: "Terapkan 1 baris" }).click();
  await expect(h.getByText("Sudah diterapkan.")).toBeVisible();
  await expect(h.getByRole("region", { name: "Periksa data terakhir" })).toContainText("unggahan: siakad-e2e.csv");
  const sesudah = await (await api(baa.konteks, "GET", "/api/siakad/sinkron")).json();
  expect(sesudah.jumlah_mahasiswa).toBe(status.jumlah_mahasiswa + 1);
  await baa.konteks.close();
});
