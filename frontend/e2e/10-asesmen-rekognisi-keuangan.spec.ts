import { mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { AKUN, api, masuk, sql } from "./bantu";
import { EKSPOR_DIR } from "./konstanta";

// Kriteria Prompt 14, lewat antarmuka sungguhan: Staf menyusun rubrik (70% Mentor, 30% Dosen) lewat editor Aturan Skema;
// Dosen dan Mentor mengisi skor komponen masing-masing untuk dua semester; Kaprodi menetapkan nilai; Biro Keuangan
// menetapkan komponen biaya, menerbitkan tagihan, dan mengonfirmasi lunas; BAA memposting rekognisi 40 SKS ke SIAKAD
// (ekspor CSV); nilai terposting terkunci; Kaprodi mengajukan Koreksi Nilai dan BAA menyetujuinya sehingga rekognisi versi 2
// diposting ulang. Bergantung pada spek 04 sampai 09: Mahasiswa Contoh 6 sudah Berjalan dengan penempatan, LA (pemetaan
// seed berjumlah 40 SKS), Dosen Pembimbing, dan Mentor. Berkas dinaikkan ke Dinilai lewat SQL karena Gate Completion belum
// punya antarmuka; semua perilaku yang diuji tetap lewat antarmuka.
const NAMA = "Mahasiswa Contoh 6";

test("Asesmen, rekognisi 40 SKS, keuangan, dan Koreksi Nilai", async ({ browser }) => {
  rmSync(EKSPOR_DIR, { recursive: true, force: true });
  mkdirSync(EKSPOR_DIR, { recursive: true });
  const mhs = await masuk(browser, AKUN.mhs6, { width: 390, height: 844 });
  const staf = await masuk(browser, AKUN.staf);
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  const mentor = await masuk(browser, AKUN.mentor);
  const dosen = await masuk(browser, AKUN.dosen);
  const keuangan = await masuk(browser, AKUN.keuangan);
  const baa = await masuk(browser, AKUN.baa);
  const idBerkas = ((await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json()) as { berkas_id: string }).berkas_id;
  const statusBerkas = async () => (await (await api(staf.konteks, "GET", `/api/berkas/${idBerkas}`)).json()).status as string;
  expect(await statusBerkas()).toBe("berjalan");

  // --- Staf menyusun rubrik lewat editor Aturan Skema: komponen Mentor 70%, komponen Dosen 30%
  const programId = ((await (await api(staf.konteks, "GET", `/api/berkas/${idBerkas}`)).json()) as { program_id: string }).program_id;
  const program = ((await (await api(staf.konteks, "GET", "/api/program")).json()) as Array<{ id: string; aturan_skema_id: string }>).find((p) => p.id === programId)!;
  const s = staf.halaman;
  await s.goto(`/modul/program/aturan/${program.aturan_skema_id}`);
  const tambah = s.getByRole("button", { name: "Tambah komponen" });
  await expect(tambah).toBeEnabled();
  await tambah.click();
  await tambah.click();
  await s.getByLabel("Komponen 1", { exact: true }).fill("Nilai Mitra");
  await s.getByLabel("Komponen 2", { exact: true }).fill("Nilai Dosen");
  await s.getByLabel("Bobot (%)").nth(0).fill("70");
  await s.getByLabel("Bobot (%)").nth(1).fill("30");
  await s.getByLabel("Diisi oleh").nth(0).selectOption("mentor");
  await expect(s.getByLabel("Diisi oleh").nth(1)).toHaveValue("dosen");
  await s.getByRole("button", { name: "Simpan Aturan Skema" }).click();
  await expect(s.getByText("Aturan Skema disimpan").first()).toBeVisible();
  await expect(s.getByText("Jumlah bobot: 100 dari 100")).toBeVisible();
  const aturan = (await (await api(staf.konteks, "GET", `/api/aturan-skema/${program.aturan_skema_id}`)).json()) as { isi: { rubrik: Array<{ nama: string; penilai: string }> } };
  expect(aturan.isi.rubrik.map((r) => [r.nama, r.penilai])).toEqual([["Nilai Mitra", "mentor"], ["Nilai Dosen", "dosen"]]);

  // --- Dosen dan Mentor menemukan berkas di Beranda Asesmen dan hanya mengisi komponen miliknya
  const d = dosen.halaman;
  await d.goto("/modul/asesmen");
  await expect(d.getByRole("heading", { name: "Asesmen", level: 1 })).toBeVisible();
  await expect(d.getByRole("navigation", { name: "Asesmen" })).toHaveCount(0); // tab hanya untuk Kaprodi, BAA, Staf, dan Kepala
  await d.getByRole("listitem").filter({ hasText: NAMA }).getByRole("link", { name: "Buka penilaian" }).click();
  await expect(d.getByRole("heading", { name: new RegExp(NAMA) })).toBeVisible();
  const dosenSem = (no: number) => d.getByRole("region", { name: `Semester ${no}` });
  await expect(dosenSem(1).getByLabel("Skor Nilai Dosen")).toBeVisible();
  await expect(dosenSem(1).getByLabel("Skor Nilai Mitra")).toHaveCount(0); // komponen Mentor bukan miliknya
  await dosenSem(1).getByLabel("Skor Nilai Dosen").fill("120");
  await dosenSem(1).getByRole("button", { name: "Simpan skor" }).click();
  await expect(dosenSem(1).getByText(/Skor harus berupa angka 0 sampai 100/)).toBeVisible();
  await dosenSem(1).getByLabel("Skor Nilai Dosen").fill("70");
  await dosenSem(1).getByRole("button", { name: "Simpan skor" }).click();
  await expect(dosenSem(1).getByText("Skor 70", { exact: true })).toBeVisible();
  await dosenSem(2).getByLabel("Skor Nilai Dosen").fill("90");
  await dosenSem(2).getByRole("button", { name: "Simpan skor" }).click();
  await expect(dosenSem(2).getByText("Skor 90", { exact: true })).toBeVisible();
  // Server menolak Dosen mengisi komponen Mentor walau lewat API.
  expect((await api(dosen.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/penilaian/1/nilai`, { komponen: "Nilai Mitra", skor: 90 })).status()).toBe(403);

  const mt = mentor.halaman;
  await mt.goto(`/modul/asesmen/berkas/${idBerkas}`);
  const mentorSem = (no: number) => mt.getByRole("region", { name: `Semester ${no}` });
  await expect(mentorSem(1).getByLabel("Skor Nilai Mitra")).toBeVisible();
  await expect(mentorSem(1).getByLabel("Skor Nilai Dosen")).toHaveCount(0);
  await mentorSem(1).getByLabel("Skor Nilai Mitra").fill("90");
  await mentorSem(1).getByRole("button", { name: "Simpan skor" }).click();
  await expect(mentorSem(1).getByText("Menunggu penetapan Kaprodi").first()).toBeVisible();
  await mentorSem(2).getByLabel("Skor Nilai Mitra").fill("70");
  await mentorSem(2).getByRole("button", { name: "Simpan skor" }).click();
  await expect(mentorSem(2).getByText("Menunggu penetapan Kaprodi").first()).toBeVisible();
  // Mentor tidak melihat nilai berbobot maupun tombol penetapan.
  await expect(mt.getByRole("button", { name: /Tetapkan nilai/ })).toHaveCount(0);

  // --- Mahasiswa melihat tanpa rincian skor, dari HP tanpa gulir horizontal
  const m = mhs.halaman;
  await m.goto("/modul/asesmen");
  await m.getByRole("link", { name: "Buka penilaian" }).click();
  await expect(m.getByText(/Rincian skor komponen tidak ditampilkan/).first()).toBeVisible();
  await expect(m.getByLabel("Skor Nilai Mitra")).toHaveCount(0);
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // --- Kaprodi menetapkan kedua semester dari daftar "menunggu penetapan"
  const k = kaprodi.halaman;
  await k.goto("/modul/asesmen");
  await expect(k.getByRole("list", { name: "Penilaian menunggu penetapan" }).getByRole("listitem").filter({ hasText: NAMA })).toHaveCount(2);
  await k.getByRole("list", { name: "Penilaian menunggu penetapan" }).getByRole("link", { name: "Tinjau" }).first().click();
  await expect(k.getByText(/Pratinjau nilai semester: 84/)).toBeVisible(); // 90 x 70% + 70 x 30%
  await k.getByRole("button", { name: "Tetapkan nilai semester 1" }).click();
  await k.getByRole("dialog").getByRole("button", { name: "Tetapkan nilai" }).click();
  await expect(k.getByRole("region", { name: "Semester 1" }).getByText("Nilai ditetapkan", { exact: true })).toBeVisible();
  await k.getByRole("button", { name: "Tetapkan nilai semester 2" }).click();
  await k.getByRole("dialog").getByRole("button", { name: "Tetapkan nilai" }).click();
  await expect(k.getByRole("region", { name: "Semester 2" }).getByText("Nilai ditetapkan", { exact: true })).toBeVisible();
  await expect(k.getByRole("region", { name: "Semester 1" })).toContainText("huruf A-");
  await expect(k.getByRole("region", { name: "Semester 2" })).toContainText("huruf B+");
  // Skor terkunci setelah ditetapkan: API menolak 409, dan tidak ada isian lagi.
  expect((await api(dosen.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/penilaian/1/nilai`, { komponen: "Nilai Dosen", skor: 100 })).status()).toBe(409);
  await d.reload();
  await expect(dosenSem(1).getByLabel("Skor Nilai Dosen")).toHaveCount(0);
  // Mahasiswa kini melihat nilai semesternya.
  await m.reload();
  await expect(m.getByRole("region", { name: "Semester 1" })).toContainText("huruf A-");

  // --- Rekognisi belum bisa diposting: belum lunas dan belum Dinilai
  const b = baa.halaman;
  await b.goto(`/modul/asesmen/berkas/${idBerkas}`);
  await expect(b.getByRole("list", { name: "Syarat rekognisi" })).toContainText("Administrasi keuangan");
  await expect(b.getByRole("button", { name: "Posting ke SIAKAD" })).toHaveCount(0);

  // --- Biro Keuangan: komponen biaya, terbitkan tagihan, konfirmasi lunas; Staf hanya membaca
  const kg = keuangan.halaman;
  await kg.goto("/modul/keuangan");
  await expect(kg.getByRole("heading", { name: "Keuangan", level: 1 })).toBeVisible();
  const nilaiProgram = await kg.getByRole("option", { name: /Internship\/Co-op/ }).getAttribute("value");
  await kg.getByLabel("Program").selectOption(nilaiProgram!);
  await kg.getByRole("button", { name: "Tambah komponen" }).click();
  await expect(kg.getByText(/Tulis nama komponen/)).toBeVisible();
  await kg.getByLabel("Nama komponen").fill("Asuransi");
  await kg.getByLabel("Jumlah (rupiah)").fill("12,5");
  await kg.getByRole("button", { name: "Tambah komponen" }).click();
  await expect(kg.getByText(/rupiah penuh lebih dari 0/)).toBeVisible();
  await kg.getByLabel("Jumlah (rupiah)").fill("500000");
  await kg.getByRole("button", { name: "Tambah komponen" }).click();
  await expect(kg.getByRole("list", { name: "Komponen biaya" })).toContainText("Rp 500.000");
  await kg.getByRole("button", { name: "Terbitkan tagihan" }).click();
  await expect(kg.getByText("1 tagihan baru.", { exact: true })).toBeVisible();
  await expect(kg.getByRole("list", { name: "Daftar tagihan" })).toContainText("Belum lunas");
  // Staf membaca daftar yang sama tetapi tanpa tombol mengubah; server juga menolak.
  await s.goto("/modul/keuangan");
  await s.getByLabel("Program").selectOption(nilaiProgram!);
  await expect(s.getByRole("list", { name: "Daftar tagihan" })).toContainText(NAMA);
  await expect(s.getByRole("button", { name: /Terbitkan tagihan|Konfirmasi lunas/ })).toHaveCount(0);
  const idTagihan = ((await (await api(staf.konteks, "GET", `/api/keuangan/tagihan?program_id=${nilaiProgram}`)).json()) as Array<{ id: string }>)[0]!.id;
  expect((await api(staf.konteks, "POST", `/api/keuangan/tagihan/${idTagihan}/aksi`, { aksi: "konfirmasi_lunas" })).status()).toBe(403);
  // Mahasiswa melihat tagihannya (belum lunas), tetapi tidak dapat mengonfirmasi.
  await m.reload();
  await expect(m.getByRole("list", { name: "Tagihan berkas" })).toContainText("Belum lunas");
  expect((await api(mhs.konteks, "POST", `/api/keuangan/tagihan/${idTagihan}/aksi`, { aksi: "konfirmasi_lunas" })).status()).toBe(403);
  await kg.getByRole("button", { name: /Konfirmasi lunas Mahasiswa Contoh 6 Asuransi/ }).click();
  await kg.getByRole("dialog").getByRole("button", { name: "Konfirmasi lunas" }).click();
  await expect(kg.getByRole("list", { name: "Daftar tagihan" })).toContainText("Lunas");
  await expect(kg.getByRole("button", { name: /Konfirmasi lunas Mahasiswa/ })).toHaveCount(0);
  expect((await api(keuangan.konteks, "POST", `/api/keuangan/tagihan/${idTagihan}/aksi`, { aksi: "konfirmasi_lunas" })).status()).toBe(409);

  // --- Gate Completion belum punya antarmuka: berkas dinaikkan ke Dinilai lewat SQL (penyiapan, bukan yang diuji)
  // Langkah SQL ini diganti alur UI setelah Gate Completion dibangun (Prompt A11 irisan 1, PROMPTS-perbaikan-audit.md).
  sql(`UPDATE berkas_immersion SET status = 'selesai' WHERE id = '${idBerkas}'; UPDATE berkas_immersion SET status = 'dinilai' WHERE id = '${idBerkas}';`);
  expect(await statusBerkas()).toBe("dinilai");

  // --- BAA melihat berkas siap di daftar kerja, memposting ke SIAKAD; endpoint aksi umum tidak membuka jalan lain
  await b.goto("/modul/asesmen/rekognisi");
  const kartu = b.getByRole("list", { name: "Daftar rekognisi" }).getByRole("listitem").filter({ hasText: NAMA });
  await expect(kartu).toContainText("Semua syarat terpenuhi, siap diposting.");
  expect((await api(baa.konteks, "POST", `/api/berkas/${idBerkas}/aksi`, { aksi: "rekognisi" })).ok()).toBe(false);
  for (const sesi of [kaprodi, staf, keuangan, dosen, mhs]) {
    expect((await api(sesi.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/rekognisi/posting`)).status()).toBe(403);
  }
  await kartu.getByRole("link", { name: "Tinjau dan posting" }).click();
  await expect(b.getByRole("list", { name: "Syarat rekognisi" }).getByLabel("Belum terpenuhi")).toHaveCount(0);
  await expect(b.getByText(/Nilai akhir: 80/)).toBeVisible(); // (84 + 76) / 2
  await b.getByRole("button", { name: "Posting ke SIAKAD" }).click();
  await b.getByRole("dialog").getByRole("button", { name: "Posting" }).click();
  await expect(b.getByText(/Terposting ke SIAKAD: 40 SKS, nilai A-/)).toBeVisible();
  expect(await statusBerkas()).toBe("direkognisi");
  await expect(b.getByRole("button", { name: "Posting ke SIAKAD" })).toHaveCount(0);
  // Ekspor ke SIAKAD: satu berkas CSV, judul kolom tetap, dua mata kuliah (24 + 16 SKS) dengan huruf A-.
  const csvAsli = readdirSync(EKSPOR_DIR).filter((f) => f.endsWith(".csv") && !f.includes("koreksi"));
  expect(csvAsli).toHaveLength(1);
  const baris = readFileSync(join(EKSPOR_DIR, csvAsli[0]!), "utf8").trim().split("\n");
  expect(baris[0]).toBe("nim,kode_mk,nama_mk,sks,nilai_huruf,bobot_mutu");
  expect(baris).toHaveLength(3);
  expect(baris.slice(1).every((l) => l.includes(",A-,3,70"))).toBe(true);
  // Mahasiswa melihat SKS yang direkognisi; nilai terposting terkunci dari sisi API.
  await m.reload();
  await expect(m.getByText(/Terposting ke SIAKAD: 40 SKS, nilai A-/)).toBeVisible();
  expect((await api(dosen.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/penilaian/1/nilai`, { komponen: "Nilai Dosen", skor: 100 })).ok()).toBe(false);
  expect((await api(baa.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/rekognisi/posting`)).status()).toBe(409);

  // --- Koreksi Nilai: Kaprodi mengajukan dua perubahan skor; dampak dihitung server
  await k.goto(`/modul/asesmen/berkas/${idBerkas}`);
  await k.getByRole("button", { name: "Ajukan Koreksi Nilai" }).click();
  const dialog = k.getByRole("dialog", { name: "Ajukan Koreksi Nilai" });
  await dialog.getByRole("button", { name: "Ajukan koreksi" }).click();
  await expect(dialog.getByText(/Tulis alasan koreksi/)).toBeVisible();
  await dialog.getByLabel("Alasan koreksi").fill("Skor Nilai Dosen semester 1 salah input; yang benar 100.");
  await dialog.getByLabel("Komponen 1", { exact: true }).selectOption("1|Nilai Dosen");
  await dialog.getByLabel("Skor yang seharusnya, komponen 1", { exact: true }).fill("100");
  await dialog.getByRole("button", { name: "Tambah komponen" }).click();
  await dialog.getByLabel("Komponen 2", { exact: true }).selectOption("2|Nilai Mitra");
  await dialog.getByLabel("Skor yang seharusnya, komponen 2", { exact: true }).fill("80");
  await dialog.getByRole("button", { name: "Ajukan koreksi" }).click();
  await expect(k).toHaveURL(/\/modul\/asesmen\/koreksi\/[0-9a-f-]{36}$/);
  const idKoreksi = k.url().split("/koreksi/")[1]!;
  await expect(k.getByText("Menunggu keputusan BAA").first()).toBeVisible();
  await expect(k.getByText(/Nilai akhir: 80 \(A-\) menjadi/)).toContainText("88 (A)"); // semester 1: 93, semester 2: 83
  // Pengaju tidak dapat memutus (tombol tidak ada, server menolak); koreksi kedua ditahan selama satu masih terbuka.
  await expect(k.getByRole("button", { name: /Setujui|Tolak/ })).toHaveCount(0);
  expect((await api(kaprodi.konteks, "POST", `/api/asesmen/koreksi/${idKoreksi}/aksi`, { aksi: "setujui" })).status()).toBe(403);
  expect((await api(kaprodi.konteks, "POST", `/api/asesmen/berkas/${idBerkas}/koreksi`, { alasan: "lagi", perubahan: [{ semester: 1, komponen: "Nilai Dosen", skor: 95 }] })).status()).toBe(409);
  // Nilai belum berubah sebelum BAA memutus.
  expect(((await (await api(mhs.konteks, "GET", `/api/asesmen/berkas/${idBerkas}/rekognisi`)).json()) as { rekognisi: Array<{ nilai_huruf: string }> }).rekognisi[0]!.nilai_huruf).toBe("A-");

  // --- BAA menyetujui dari daftar koreksi; rekognisi versi 2 diposting ulang
  await b.goto("/modul/asesmen/koreksi");
  await b.getByRole("list", { name: "Daftar Koreksi Nilai" }).getByRole("listitem").filter({ hasText: NAMA }).getByRole("link", { name: "Buka koreksi" }).click();
  await b.getByRole("button", { name: "Setujui dan posting ulang" }).click();
  await b.getByRole("dialog").getByRole("button", { name: "Setujui dan posting ulang" }).click();
  await expect(b.getByText("Disetujui", { exact: true }).first()).toBeVisible();
  await expect(b.getByRole("button", { name: "Setujui dan posting ulang" })).toHaveCount(0);
  // Berkas ekspor koreksi terpisah (berkas versi 1 tidak tertimpa) dengan huruf baru.
  const csvKoreksi = readdirSync(EKSPOR_DIR).filter((f) => f.includes("koreksi2"));
  expect(csvKoreksi).toHaveLength(1);
  expect(readFileSync(join(EKSPOR_DIR, csvKoreksi[0]!), "utf8")).toContain(",A,4,00");
  expect(readFileSync(join(EKSPOR_DIR, csvAsli[0]!), "utf8")).toContain(",A-,3,70");
  // Skor lama tetap tersimpan sebagai versi 1; Dosen melihat skor versi 2.
  await d.goto(`/modul/asesmen/berkas/${idBerkas}`);
  await expect(dosenSem(1)).toContainText("Skor 100 (versi 2)");
  // Mahasiswa melihat rekognisi baru dari HP tanpa gulir horizontal.
  await m.reload();
  await expect(m.getByText(/Terposting ke SIAKAD: 40 SKS, nilai A \(versi 2, hasil Koreksi Nilai\)/)).toBeVisible();
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  // Putusan ulang ditolak.
  expect((await api(baa.konteks, "POST", `/api/asesmen/koreksi/${idKoreksi}/aksi`, { aksi: "setujui" })).status()).toBe(409);
});
