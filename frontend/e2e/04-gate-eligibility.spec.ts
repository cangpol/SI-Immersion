import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { AKUN, NAMA, api, badgeStatus, daftarSampaiEligible, masuk } from "./bantu";

// Kriteria selesai Prompt 10 (Gate Eligibility): Biro menyusun paket otomatis, Dekan memberi catatan, WR Akademik
// merekomendasikan, Rektor menetapkan; status semua berkas berpindah sekaligus, nama yang dicoret menjadi Tidak Lolos,
// dan SK terbit sebagai PDF. Prasyarat data (spek 01 sampai 03 berjalan lebih dulu di database yang sama): Mahasiswa
// Contoh 1 sudah Eligible; Mahasiswa Contoh 2 sampai 5 masih di bawah Eligible (diajukan atau draf).
const NAMA_6 = "Mahasiswa Contoh 6";

test("Gate Eligibility: paket otomatis, catatan Dekan, rekomendasi WR, penetapan Rektor, dan SK PDF", async ({ browser }) => {
  // Mahasiswa Contoh 6 mendaftar sampai Eligible lewat UI; ia akan menjadi berkas yang lolos ke Matching.
  const idBerkas6 = await daftarSampaiEligible(browser, AKUN.mhs6, NAMA_6);

  // --- Biro: susun paket. Berkas yang belum Eligible tidak ikut dan dijelaskan alasannya.
  const staf = await masuk(browser, AKUN.staf);
  const s = staf.halaman;
  await s.goto("/modul/gate");
  await expect(s.getByRole("heading", { name: "Gate", level: 1 })).toBeVisible();
  await expect(s.getByText("Belum ada paket gate")).toBeVisible();
  await s.getByRole("button", { name: "Susun paket" }).click();
  const dialog = s.getByRole("dialog", { name: "Susun paket gate" });
  await dialog.getByRole("option", { name: "Immersion Contoh 1" }).waitFor({ state: "attached" });
  await dialog.getByRole("button", { name: "Susun paket" }).click(); // tanpa periode ditahan di klien
  await expect(dialog.getByRole("alert")).toContainText("Pilih periode");
  await dialog.getByLabel("Periode").selectOption({ label: "Immersion Contoh 1" });
  await dialog.getByRole("button", { name: "Susun paket" }).click();
  const hasil = s.getByRole("region", { name: "Paket disusun" });
  await expect(hasil).toContainText("2 berkas masuk paket");
  const belum = hasil.getByRole("list", { name: "Berkas belum masuk paket" });
  for (const nama of [NAMA.mhs2, NAMA.mhs3, "Mahasiswa Contoh 4", "Mahasiswa Contoh 5"]) await expect(belum).toContainText(nama);
  await expect(belum).not.toContainText(NAMA.mhs1);
  await expect(belum).not.toContainText(NAMA_6);
  await expect(belum).toContainText("harus Eligible");
  await hasil.getByRole("link", { name: "Buka paket", exact: true }).click();
  await expect(s.getByRole("heading", { name: /Gate Eligibility/ })).toBeVisible();
  const idPaket = s.url().split("/").pop()!;
  const tabel = s.getByRole("table");
  await expect(tabel).toContainText(NAMA.mhs1);
  await expect(tabel).toContainText(NAMA_6);
  await expect(tabel.getByRole("row")).toHaveCount(3); // judul + dua berkas

  // Pagar: paket utama kedua 409; peran bukan Biro tidak bisa menyusun (403).
  const periode = (await (await api(staf.konteks, "GET", "/api/periode")).json())[0].id as string;
  const kedua = await api(staf.konteks, "POST", "/api/gate/paket", { jenis: "eligibility", periode_id: periode });
  expect(kedua.status()).toBe(409);
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  expect((await api(kaprodi.konteks, "POST", "/api/gate/paket", { jenis: "eligibility", periode_id: periode })).status()).toBe(403);

  // --- Biro mengajukan
  await s.getByRole("button", { name: "Ajukan paket" }).click();
  await s.getByRole("dialog").getByRole("button", { name: "Ajukan paket" }).click();
  await expect(s.getByText("Paket diajukan").first()).toBeVisible();
  await expect(s.getByRole("button", { name: "Ajukan paket" })).toHaveCount(0);

  // --- Dekan memberi catatan (bukan persetujuan); SK belum bisa diunduh
  const dekan = await masuk(browser, AKUN.dekan);
  const d = dekan.halaman;
  await d.goto(`/modul/gate/paket/${idPaket}`);
  await expect(d.getByRole("button", { name: "Setujui" })).toHaveCount(0);
  await expect(d.getByRole("button", { name: /^Tetapkan|^Rekomendasikan/ })).toHaveCount(0);
  await d.getByRole("button", { name: "Beri catatan" }).click();
  await d.getByRole("dialog").getByRole("button", { name: "Kirim catatan" }).click();
  await expect(d.getByRole("dialog").getByRole("alert")).toBeVisible(); // catatan kosong ditahan
  await d.getByRole("dialog").getByRole("textbox", { name: "Catatan" }).fill("Fakultas Sains dan Teknologi menyatakan daftar sudah sesuai.");
  await d.getByRole("dialog").getByRole("button", { name: "Kirim catatan" }).click();
  await expect(d.getByText("Catatan terkirim").first()).toBeVisible();
  await expect(d.getByRole("heading", { name: "Catatan Dekan" })).toBeVisible();
  expect((await api(staf.konteks, "GET", `/api/gate/paket/${idPaket}/sk.pdf`)).status()).toBe(409); // SK baru ada setelah ditetapkan

  // --- Urutan dan peran dijaga server
  const rektor = await masuk(browser, AKUN.rektor);
  const wr = await masuk(browser, AKUN.wr);
  expect((await api(rektor.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "tetapkan" })).status()).toBe(409); // belum direkomendasikan
  expect((await api(staf.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "rekomendasikan" })).status()).toBe(403);
  expect((await api(wr.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "tetapkan" })).status()).toBe(409); // WR bukan penetap gate ini

  // --- WR Akademik: ditandai "Menunggu Anda", lalu merekomendasikan
  const w = wr.halaman;
  await w.goto("/modul/gate");
  await expect(w.getByText("Menunggu Anda")).toBeVisible();
  await w.getByRole("link", { name: /Buka paket Gate Eligibility/ }).click();
  await expect(w.getByRole("button", { name: "Tetapkan paket" })).toHaveCount(0); // penetapnya Rektor
  await w.getByRole("button", { name: "Rekomendasikan" }).click();
  await w.getByRole("dialog").getByRole("button", { name: "Rekomendasikan" }).click();
  await expect(w.getByText("Paket direkomendasikan").first()).toBeVisible();
  expect((await api(wr.konteks, "POST", `/api/gate/paket/${idPaket}/aksi`, { aksi: "tetapkan" })).status()).toBe(403); // bukan penetap

  // --- Rektor: tetapkan dengan Mahasiswa Contoh 1 dicoret (alasan wajib)
  const r = rektor.halaman;
  await r.goto(`/modul/gate/paket/${idPaket}`);
  await r.getByRole("button", { name: "Tetapkan paket" }).click();
  const tetapkan = r.getByRole("dialog", { name: "Tetapkan paket gate" });
  await tetapkan.getByRole("checkbox", { name: /Coret Mahasiswa Contoh 1/ }).check();
  await tetapkan.getByRole("button", { name: "Tetapkan paket" }).click();
  await expect(tetapkan.getByRole("alert")).toContainText("Tulis alasan pencoretan untuk Mahasiswa Contoh 1");
  await tetapkan.getByRole("textbox", { name: "Alasan pencoretan Mahasiswa Contoh 1" }).fill("Data pendukung perlu dilengkapi");
  await tetapkan.getByRole("button", { name: "Tetapkan paket" }).click();
  await expect(r.getByText("Paket ditetapkan").first()).toBeVisible();
  await expect(r.getByRole("region", { name: /Gate Eligibility/ })).toContainText(/SK\/GATE-ELIG\/\d{4}\/0001/);
  const baris = r.getByRole("table").getByRole("row");
  await expect(baris.filter({ hasText: NAMA_6 })).toContainText("Lolos");
  await expect(baris.filter({ hasText: NAMA.mhs1 })).toContainText("Dicoret");
  await expect(baris.filter({ hasText: NAMA.mhs1 })).toContainText("Data pendukung perlu dilengkapi");
  await expect(r.getByRole("button", { name: /Tetapkan|Kembalikan/ })).toHaveCount(0); // keputusan final

  // Status semua berkas berpindah sekaligus: lolos ke Matching, dicoret ke Tidak Lolos.
  const mhs6 = await masuk(browser, AKUN.mhs6);
  await mhs6.halaman.goto(`/modul/berkas/${idBerkas6}`);
  await expect(badgeStatus(mhs6.halaman, "Matching")).toBeVisible();
  const mhs1 = await masuk(browser, AKUN.mhs1);
  const saya1 = await (await api(mhs1.konteks, "GET", "/api/pendaftaran/saya")).json();
  const detail1 = await (await api(mhs1.konteks, "GET", `/api/berkas/${saya1.berkas_id}`)).json();
  expect(detail1.status).toBe("tidak_lolos");
  // Berkas yang tidak masuk paket tidak berubah.
  const mhs2 = await masuk(browser, AKUN.mhs2);
  const saya2 = await (await api(mhs2.konteks, "GET", "/api/pendaftaran/saya")).json();
  expect((await (await api(mhs2.konteks, "GET", `/api/berkas/${saya2.berkas_id}`)).json()).status).toBe("diajukan");
  // Aksi per berkas tetap tidak tersedia lewat pintu berkas.
  expect((await api(rektor.konteks, "POST", `/api/berkas/${idBerkas6}/aksi`, { aksi: "tetapkan_gate" })).status()).toBe(409);

  // --- SK PDF: diunduh lewat tombol, isinya sesuai keputusan; Dekan tidak boleh mengunduh
  const [unduhan] = await Promise.all([r.waitForEvent("download"), r.getByRole("link", { name: "Unduh SK (PDF)" }).click()]);
  expect(unduhan.suggestedFilename()).toMatch(/^SK-GATE-ELIG-\d{4}-0001\.pdf$/);
  const pdf = readFileSync(await unduhan.path()).toString("latin1");
  expect(pdf.startsWith("%PDF-")).toBe(true);
  for (const harus of ["SURAT KEPUTUSAN REKTOR", "GATE ELIGIBILITY", NAMA_6, NAMA.mhs1, "Alasan: Data pendukung perlu dilengkapi", "Catatan Dekan", "(Dekan Contoh)"]) {
    expect(pdf, `SK memuat ${harus}`).toContain(harus);
  }
  expect((await api(dekan.konteks, "GET", `/api/gate/paket/${idPaket}/sk.pdf`)).status()).toBe(403);
  await d.reload();
  await expect(d.getByRole("heading", { name: "Catatan Dekan" })).toBeVisible();
  await expect(d.getByRole("link", { name: "Unduh SK (PDF)" })).toHaveCount(0);

  for (const x of [staf, kaprodi, dekan, rektor, wr, mhs6, mhs1, mhs2]) await x.konteks.close();
});
