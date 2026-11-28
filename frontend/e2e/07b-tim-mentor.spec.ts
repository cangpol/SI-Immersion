import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { AKUN, WEB, api, masuk } from "./bantu";
import { LOG_API } from "./konstanta";

// Kriteria selesai Prompt R2 dan A1, lewat antarmuka sungguhan: PIC mengundang Mentor; Mentor itu masuk dengan kata
// sandi sementara dan OTP, dipaksa menggantinya, lalu memakai aplikasi; ia juga mereset kata sandinya lewat "Lupa kata
// sandi?"; PIC mengganti Mentor mahasiswa; logbook yang diajukan masuk ke Mentor baru dan dikonfirmasinya.
// Bergantung pada spek 05 sampai 07 (Mahasiswa Contoh 6 Berjalan; minggu ke-1 belum diisi). Di akhir, Mentor
// dikembalikan ke akun contoh supaya spek 08 sampai 10 tidak terpengaruh, lalu Mentor baru dinonaktifkan.
const NAMA = "Mahasiswa Contoh 6";
const EMAIL = "mentor.baru@mitra-a.contoh.test";
const NAMA_MENTOR = "Mentor Baru E2E";

const SANDI_SENDIRI = "kopi pagi di teras kantor";
const SANDI_RESET = "hujan sore di halte kampus";
const KODE_MASUK = "email OTP tidak dikirim";
const KODE_RESET = "email reset kata sandi tidak dikirim";

/** Semua kode untuk `email` di log pengirim email pengembangan, urut dari yang terlama. */
function kodeDariLog(penanda: string, email: string): string[] {
  const warna = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");
  return readFileSync(LOG_API, "utf8")
    .replace(warna, "")
    .split("\n")
    .filter((b) => b.includes(penanda) && b.includes(email))
    .map((b) => b.match(/kode=(\d{6})/)?.[1] ?? "");
}

/** Menunggu kode yang lebih baru daripada `sebelum` buah yang sudah ada. */
async function kodeBaru(penanda: string, email: string, sebelum: number): Promise<string> {
  await expect.poll(() => kodeDariLog(penanda, email).length).toBeGreaterThan(sebelum);
  return kodeDariLog(penanda, email).at(-1)!;
}

/** Login akun mitra lewat halaman login: kata sandi, lalu OTP dari "email". */
async function masukMitra(b: Page, sandi: string) {
  await b.goto("/login?cara=mitra");
  await b.getByLabel("Email", { exact: true }).fill(EMAIL);
  await b.getByLabel("Kata sandi", { exact: true }).fill(sandi);
  const sebelum = kodeDariLog(KODE_MASUK, EMAIL).length;
  await b.getByRole("button", { name: "Lanjut" }).click();
  await b.getByLabel("Kode dari email").fill(await kodeBaru(KODE_MASUK, EMAIL, sebelum));
  await b.getByRole("button", { name: "Verifikasi dan masuk" }).click();
}

test("Tim Mentor: undangan, login kata sandi dan OTP, ganti Mentor, sampai konfirmasi logbook", async ({ browser }) => {
  const pic = await masuk(browser, AKUN.pic);
  const mhs = await masuk(browser, AKUN.mhs6, { width: 390, height: 844 });
  const mentorLama = await masuk(browser, AKUN.mentor);
  const dosen = await masuk(browser, AKUN.dosen);
  const p = pic.halaman;

  // --- PIC mengundang Mentor lewat layar Tim Mentor
  await p.goto("/modul/mitra");
  await p.getByRole("link", { name: "Tim Mentor" }).click();
  await expect(p.getByRole("heading", { name: "Tim Mentor", level: 1 })).toBeVisible();
  await p.getByRole("button", { name: "Undang Mentor" }).click();
  const undang = p.getByRole("dialog");
  await undang.getByLabel("Nama Mentor").fill(NAMA_MENTOR);
  await undang.getByLabel("Email Mentor").fill(EMAIL);
  await undang.getByLabel("Jabatan").fill("Analis Senior");
  await undang.getByRole("button", { name: "Undang Mentor" }).click();
  const sandi = (await p.getByLabel("Kata sandi sementara").innerText()).trim();
  expect(sandi).toHaveLength(16);
  await p.getByRole("button", { name: "Sudah saya catat" }).click();

  // --- Mentor baru masuk dengan kata sandi sementara dan dipaksa menggantinya sebelum bisa memakai apa pun
  const konteksBaru = await browser.newContext({ baseURL: WEB, viewport: { width: 390, height: 844 } });
  const b = await konteksBaru.newPage();
  await masukMitra(b, sandi);
  await expect(b).toHaveURL(/\/ganti-sandi$/);
  await expect(b.getByRole("heading", { name: "Ganti kata sandi" })).toBeVisible();
  const ditolak = await api(konteksBaru, "GET", "/api/pelaksanaan/antrean");
  expect(ditolak.status()).toBe(403);
  expect((await ditolak.json()).kode).toBe("wajib_ganti_sandi");
  await b.goto("/modul/pelaksanaan");
  await expect(b).toHaveURL(/\/ganti-sandi$/);
  expect(await b.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBeTruthy();
  await b.getByLabel("Kata sandi sementara").fill(sandi);
  await b.getByLabel("Kata sandi baru", { exact: true }).fill(SANDI_SENDIRI);
  await b.getByLabel("Ulangi kata sandi baru").fill(SANDI_SENDIRI);
  await b.getByRole("button", { name: "Simpan kata sandi baru" }).click();
  await expect(b.getByRole("heading", { name: `Halo, ${NAMA_MENTOR}` })).toBeVisible();

  // --- Lupa kata sandi dari perangkat lain: reset lewat kode email, sesi lama ikut dicabut, lalu masuk lagi
  const konteksLain = await browser.newContext({ baseURL: WEB, viewport: { width: 390, height: 844 } });
  const l = await konteksLain.newPage();
  await l.goto("/login?cara=mitra");
  await l.getByRole("link", { name: "Lupa kata sandi?" }).click();
  await l.getByLabel("Email akun mitra").fill(EMAIL);
  const kodeSebelum = kodeDariLog(KODE_RESET, EMAIL).length;
  await l.getByRole("button", { name: "Kirim kode" }).click();
  await l.getByLabel("Kode dari email").fill(await kodeBaru(KODE_RESET, EMAIL, kodeSebelum));
  await l.getByLabel("Kata sandi baru", { exact: true }).fill(SANDI_RESET);
  await l.getByLabel("Ulangi kata sandi baru").fill(SANDI_RESET);
  await l.getByRole("button", { name: "Simpan kata sandi baru" }).click();
  await expect(l.getByRole("link", { name: "Masuk dengan kata sandi baru" })).toBeVisible();
  await konteksLain.close();
  expect((await api(konteksBaru, "GET", "/api/saya")).status()).toBe(401);
  await masukMitra(b, SANDI_RESET);
  await expect(b.getByRole("heading", { name: `Halo, ${NAMA_MENTOR}` })).toBeVisible();

  // --- PIC mengganti Mentor mahasiswa (alasan wajib)
  await p.getByRole("checkbox", { name: `Pilih ${NAMA}` }).check();
  await p.getByLabel("Mentor untuk pilihan").selectOption({ label: `${NAMA_MENTOR} (0 mahasiswa)` });
  await p.getByRole("button", { name: "Ganti Mentor" }).click();
  const ganti = p.getByRole("dialog");
  await ganti.getByLabel("Alasan penggantian").fill("Rotasi tim di tempat magang.");
  await ganti.getByRole("button", { name: "Ganti Mentor" }).click();
  await expect(p.getByText("Mentor diganti").first()).toBeVisible();
  await expect(p.getByRole("list", { name: "Mentor tiap mahasiswa" })).toContainText(`Mentor: ${NAMA_MENTOR}`);

  // --- Mahasiswa mengisi logbook minggu ke-1 lalu mengajukan
  const idBerkas = (await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json()).berkas_id as string;
  const daftar = await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).json();
  const minggu = (daftar.minggu as Array<{ nomor: number; minggu_mulai: string }>).find((x) => x.nomor === 1)!.minggu_mulai;
  const detail = await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${minggu}`)).json();
  const tanggal = new Date(`${minggu}T00:00:00Z`);
  tanggal.setUTCDate(tanggal.getUTCDate() + 4); // Jumat: pasti sudah masuk masa penempatan
  const isian = {
    versi: null,
    kegiatan: [{ tanggal: tanggal.toISOString().slice(0, 10), uraian: "Orientasi tim dan mempelajari alur data." }],
    cpl_id: [detail.pilihan_cpl[0].id],
    kendala: "",
    refleksi: "Memahami cara kerja tim data.",
  };
  const simpan = await api(mhs.konteks, "PUT", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${minggu}`, isian);
  expect(simpan.ok(), await simpan.text()).toBeTruthy();
  await mhs.halaman.goto(`/modul/pelaksanaan/logbook/${minggu}`);
  await mhs.halaman.getByRole("button", { name: "Ajukan ke Mentor" }).click();
  await mhs.halaman.getByRole("dialog").getByRole("button", { name: "Ajukan", exact: true }).click();
  await expect(mhs.halaman.getByText("Logbook diajukan").first()).toBeVisible();
  const idLogbook = (await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${minggu}`)).json()).logbook_id as string;

  // --- Mentor lama tidak berwenang lagi; logbook ada di antrean Mentor baru, yang mengonfirmasinya
  expect((await api(mentorLama.konteks, "POST", `/api/pelaksanaan/logbook/${idLogbook}/aksi`, { aksi: "konfirmasi" })).status()).toBe(403);
  await b.goto("/modul/pelaksanaan");
  await expect(b.getByRole("list", { name: "Antrean pemeriksaan" })).toContainText(NAMA);
  await b.getByRole("link", { name: `Tinjau Logbook ${NAMA}` }).click();
  await expect(b.getByText("Orientasi tim dan mempelajari alur data.")).toBeVisible();
  await b.getByRole("button", { name: "Konfirmasi logbook" }).click();
  await b.getByRole("dialog").getByRole("button", { name: "Konfirmasi logbook" }).click();
  await expect(b.getByText("Logbook dikonfirmasi").first()).toBeVisible();
  expect((await api(dosen.konteks, "POST", `/api/pelaksanaan/logbook/${idLogbook}/aksi`, { aksi: "validasi" })).status()).toBe(200);

  // --- Mentor dikembalikan ke akun contoh
  await p.reload();
  await p.getByRole("checkbox", { name: `Pilih ${NAMA}` }).check();
  await p.getByLabel("Mentor untuk pilihan").selectOption({ label: "Mentor Mitra Contoh (0 mahasiswa)" });
  await p.getByRole("button", { name: "Ganti Mentor" }).click();
  await p.getByRole("dialog").getByLabel("Alasan penggantian").fill("Mentor semula kembali bertugas.");
  await p.getByRole("dialog").getByRole("button", { name: "Ganti Mentor" }).click();
  await expect(p.getByRole("list", { name: "Mentor tiap mahasiswa" })).toContainText("Mentor: Mentor Mitra Contoh");

  // --- Mentor baru dinonaktifkan: sesinya putus dan tidak bisa masuk lagi
  await p.getByRole("button", { name: `Nonaktifkan ${NAMA_MENTOR}` }).click();
  await p.getByRole("dialog").getByLabel("Alasan").fill("Selesai masa tugas.");
  await p.getByRole("dialog").getByRole("button", { name: "Nonaktifkan Mentor" }).click();
  await expect(p.getByRole("button", { name: `Aktifkan kembali ${NAMA_MENTOR}` })).toBeVisible();
  expect((await api(konteksBaru, "GET", "/api/saya")).status()).toBe(401);
  // Dipakai kata sandi yang sekarang berlaku, supaya penolakan ini benar-benar karena akunnya dinonaktifkan.
  await b.goto("/login?cara=mitra");
  await b.getByLabel("Email", { exact: true }).fill(EMAIL);
  await b.getByLabel("Kata sandi", { exact: true }).fill(SANDI_RESET);
  await b.getByRole("button", { name: "Lanjut" }).click();
  await expect(b.getByRole("alert")).toContainText("Email atau kata sandi salah");

  for (const s of [pic, mhs, mentorLama, dosen]) await s.konteks.close();
  await konteksBaru.close();
});
