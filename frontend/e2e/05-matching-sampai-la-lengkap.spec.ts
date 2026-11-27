import { expect, test } from "@playwright/test";
import { AKUN, api, badgeStatus, masuk } from "./bantu";

// Kriteria selesai Prompt 9: dari berkas Matching sampai LA Lengkap lewat antarmuka sungguhan, tiap langkah oleh peran
// pemiliknya. Berkas Mahasiswa Contoh 6 menjadi Matching lewat Gate Eligibility di spek 04 (spek ini bergantung padanya;
// semua spek berbagi satu database dan berjalan berurutan).
const MHS = "Mahasiswa Contoh 6";
const AKUN_M5 = { mhs6: "mhs6@contoh.upitra.test", kaprodiMJ: "kaprodi.mj@contoh.upitra.test", kepala: "kepala.biro@contoh.upitra.test", pic: "pic@mitra-a.contoh.test" } as const;

test("Matching sampai LA Lengkap: preferensi, shortlist, mitra, CPL, penetapan, tiga tanda tangan, amandemen", async ({ browser }) => {
  // --- Mahasiswa: memilih preferensi (tersimpan; bukan jaminan penempatan)
  const mhs = await masuk(browser, AKUN_M5.mhs6);
  const m = mhs.halaman;
  const saya = await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json();
  const idBerkas = saya.berkas_id as string;
  await m.goto(`/modul/berkas/${idBerkas}`);
  await expect(badgeStatus(m, "Matching")).toBeVisible();
  await m.getByRole("button", { name: "Pilih Analis Data Junior" }).click();
  await m.getByRole("button", { name: /Simpan preferensi/ }).click();
  await expect(m.getByText("Preferensi tersimpan.").first()).toBeVisible();

  // --- Urutan salah: Kepala belum bisa menetapkan penempatan sebelum mitra menerima (409)
  const kepala = await masuk(browser, AKUN_M5.kepala);
  expect((await api(kepala.konteks, "POST", `/api/matching/berkas/${idBerkas}/penempatan`)).status()).toBe(409);

  // --- Staf Biro: antrean shortlist, pilih lowongan berskor, kirim ke mitra
  const staf = await masuk(browser, AKUN.staf);
  const s = staf.halaman;
  await s.goto("/modul/matching");
  await s.getByRole("tab", { name: "Menunggu shortlist" }).waitFor();
  await s.getByRole("link", { name: `Pilih lowongan untuk ${MHS}` }).click();
  await expect(s.getByRole("heading", { name: "Matching: rekomendasi dan shortlist" })).toBeVisible();
  await s.getByRole("checkbox", { name: /Shortlist Analis Data Junior/ }).check();
  await s.getByRole("button", { name: /Kirim shortlist/ }).click();
  await expect(s.getByText("Shortlist terkirim").first()).toBeVisible();

  // --- PIC Mitra: tidak melihat IPK/SKS/NIM; menolak tanpa alasan ditahan dialog; lalu menerima
  const pic = await masuk(browser, AKUN_M5.pic);
  const p = pic.halaman;
  await p.goto("/modul/matching");
  await p.getByRole("tab", { name: "Kandidat" }).waitFor();
  const kartu = p.getByRole("region", { name: new RegExp(`Kandidat ${MHS}`) });
  await expect(kartu).toBeVisible();
  await expect(kartu).not.toContainText(/IPK|SKS|MHS-C-0006|3,55/);
  const mentah = JSON.stringify(await (await api(pic.konteks, "GET", "/api/matching/kandidat")).json());
  expect(mentah).not.toMatch(/ipk|sks_lulus|MHS-C-0006/i);
  await kartu.getByRole("button", { name: "Tolak" }).click();
  await p.getByRole("dialog").getByRole("button", { name: "Tolak kandidat" }).click();
  await expect(p.getByRole("dialog").getByRole("alert")).toBeVisible(); // tolak wajib beralasan
  await p.getByRole("dialog").getByRole("button", { name: "Batal" }).click();
  await p.getByRole("button", { name: `Terima ${MHS}` }).click();
  await p.getByRole("dialog").getByRole("button", { name: "Terima kandidat" }).click();
  await expect(p.getByText(`${MHS} diterima`).first()).toBeVisible();

  // --- Pagar: PIC bukan penetap (403); Kaprodi prodi lain dilarang mencatat CPL (403); CPL belum ada (422)
  expect((await api(pic.konteks, "POST", `/api/matching/berkas/${idBerkas}/penempatan`)).status()).toBe(403);
  const kaprodiLain = await masuk(browser, AKUN_M5.kaprodiMJ);
  expect((await api(kaprodiLain.konteks, "PUT", `/api/matching/berkas/${idBerkas}/catatan-cpl`, { sesuai: true })).status()).toBe(403);
  expect((await api(kepala.konteks, "POST", `/api/matching/berkas/${idBerkas}/penempatan`)).status()).toBe(422);

  // --- Kaprodi prodinya: Tidak sesuai tanpa catatan ditahan, lalu Sesuai
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  const k = kaprodi.halaman;
  await k.goto("/modul/matching");
  await k.getByRole("link", { name: `Catat CPL ${MHS}` }).click();
  await expect(k.getByRole("heading", { name: "Penempatan" })).toBeVisible();
  await k.getByRole("radio", { name: "Tidak sesuai" }).check();
  await k.getByRole("button", { name: "Simpan catatan" }).click();
  await expect(k.getByRole("alert").filter({ hasText: "Jelaskan apa yang tidak sesuai" })).toBeVisible();
  await k.getByRole("radio", { name: "Sesuai", exact: true }).check();
  await k.getByRole("button", { name: "Simpan catatan" }).click();
  await expect(k.getByText("Catatan tersimpan.").first()).toBeVisible();

  // --- Lowongan belum punya Mentor: penetapan ditolak 409 dengan petunjuk. PIC menautkan Mentor lewat layar
  const tanpaMentor = await api(kepala.konteks, "POST", `/api/matching/berkas/${idBerkas}/penempatan`);
  expect(tanpaMentor.status()).toBe(409);
  expect((await tanpaMentor.json()).pesan).toContain("belum punya Mentor aktif");
  await p.goto("/modul/mitra/lowongan");
  await p.getByRole("link", { name: "Analis Data Junior" }).click();
  const kartuMentor = p.getByRole("region", { name: "Mentor lowongan" });
  await expect(kartuMentor).toContainText("Belum ada Mentor");
  await kartuMentor.getByLabel("Pilih Mentor").selectOption({ label: "Mentor Mitra Contoh" });
  await kartuMentor.getByRole("button", { name: "Tautkan Mentor" }).click();
  await expect(p.getByText("Mentor ditautkan").first()).toBeVisible();
  await expect(kartuMentor).toContainText("Mentor Mitra Contoh");

  // --- Kepala Biro: menetapkan penempatan; LA Draf versi 1 dibuat
  const kp = kepala.halaman;
  await kp.goto(`/modul/berkas/${idBerkas}`);
  await kp.getByRole("button", { name: "Tetapkan penempatan" }).click();
  await kp.getByRole("dialog").getByRole("button", { name: "Tetapkan penempatan" }).click();
  await expect(kp.getByText("Penempatan ditetapkan").first()).toBeVisible();
  await expect(kp.getByRole("heading", { name: "Learning Agreement" })).toBeVisible();
  await expect(badgeStatus(kp, "Ditempatkan")).toBeVisible();

  // --- Tanda tangan berurutan. Di luar giliran ditolak server (409); persetujuan data pribadi wajib bagi mahasiswa.
  const la = (await (await api(mhs.konteks, "GET", `/api/berkas/${idBerkas}/la`)).json()).terbaru.id as string;
  expect((await api(pic.konteks, "POST", `/api/la/${la}/tandatangani`, {})).status()).toBe(409);
  expect((await api(kaprodi.konteks, "POST", `/api/la/${la}/tandatangani`, {})).status()).toBe(409);

  await m.goto(`/modul/berkas/${idBerkas}`);
  await expect(m.getByRole("region", { name: "Isi Learning Agreement" })).toContainText(MHS);
  await m.getByRole("button", { name: "Tanda tangani" }).click();
  await m.getByRole("dialog").getByRole("button", { name: "Tanda tangani" }).click();
  await expect(m.getByRole("dialog").getByRole("alert")).toContainText("persetujuan pemrosesan data pribadi");
  await m.getByRole("dialog").getByRole("checkbox", { name: /pemrosesan data pribadi/ }).check();
  await m.getByRole("dialog").getByRole("button", { name: "Tanda tangani" }).click();
  await expect(m.getByRole("dialog").getByRole("alert")).toContainText("persetujuan lokasi");
  await m.getByRole("dialog").getByRole("checkbox", { name: /lokasi saya diambil/ }).check();
  await m.getByRole("dialog").getByRole("button", { name: "Tanda tangani" }).click();
  await expect(m.getByText("Learning Agreement ditandatangani").first()).toBeVisible();

  for (const [sesi, status] of [
    [pic, "Ditempatkan"],
    [kaprodi, "LA Lengkap"],
  ] as const) {
    const h = sesi.halaman;
    await h.goto("/modul/matching");
    await h.getByRole("tab", { name: "Learning Agreement" }).click();
    await h.getByRole("link", { name: `Tanda tangani LA ${MHS}` }).click();
    await h.getByRole("button", { name: "Tanda tangani" }).click();
    await h.getByRole("dialog").getByRole("button", { name: "Tanda tangani" }).click();
    await expect(h.getByText("Learning Agreement ditandatangani").first()).toBeVisible();
    if (status === "LA Lengkap") await expect(badgeStatus(h, "LA Lengkap")).toBeVisible();
  }
  const akhir = await (await api(mhs.konteks, "GET", `/api/berkas/${idBerkas}`)).json();
  expect(akhir.status).toBe("la_lengkap");

  // --- Amandemen oleh Staf: versi 2 berstatus draf, versi 1 tetap berlaku sampai versi 2 berlaku
  await s.goto(`/modul/berkas/${idBerkas}`);
  await s.getByRole("button", { name: "Buat amandemen" }).click();
  await s.getByRole("dialog").getByRole("textbox").fill("Ganti mentor dan jadwal kerja");
  await s.getByRole("dialog").getByRole("button", { name: "Buat amandemen" }).click();
  await expect(s.getByText(/Amandemen versi 2 dibuat/).first()).toBeVisible();
  const versi = (await (await api(staf.konteks, "GET", `/api/berkas/${idBerkas}/la`)).json()).versi as { versi: number; status: string }[];
  expect(versi.map((v) => `${v.versi}:${v.status}`).sort()).toEqual(["1:berlaku", "2:draf"]);

  for (const x of [mhs, kepala, staf, pic, kaprodiLain, kaprodi]) await x.konteks.close();
});
