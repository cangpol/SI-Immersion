import { expect, test } from "@playwright/test";
import { AKUN, PDF, PNG, api, masuk } from "./bantu";

// Kriteria selesai Prompt 11, lewat antarmuka sungguhan: mahasiswa mengisi logbook (kegiatan, CPL, refleksi, bukti),
// Mentor mengembalikan lalu mengonfirmasi, Dosen memvalidasi, dan logbook terkunci; lalu satu laporan berkala melewati
// unggah, periksa Mentor, kembalikan Dosen, unggah ulang, periksa, dan terima. Bergantung pada spek 04 sampai 06:
// Mahasiswa Contoh 6 sudah Berjalan. Staf Biro lebih dulu menunjuk Dosen Pembimbing lewat layar (dipakai juga oleh spek
// 08 sampai 10). Seed e2e_m6.sql hanya memundurkan mulai penempatan 14 hari (lihat komentar di seed itu).
const NAMA = "Mahasiswa Contoh 6";

test("Logbook dan laporan: mahasiswa, Mentor, dan Dosen menjalankan rantai penuh; pagar peran dijaga server", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs6, { width: 390, height: 844 }); // mahasiswa memakai HP
  const mentor = await masuk(browser, AKUN.mentor);
  const dosen = await masuk(browser, AKUN.dosen);
  const staf = await masuk(browser, AKUN.staf);
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  const pic = await masuk(browser, AKUN.pic);
  const m = mhs.halaman;
  const idBerkas = (await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json()).berkas_id as string;
  expect((await (await api(mhs.konteks, "GET", `/api/berkas/${idBerkas}`)).json()).status).toBe("berjalan");

  // --- Belum ada pembimbing: Dosen belum berwenang. Staf Biro melihat peringatan di Inbox lalu menunjuk lewat layar
  expect((await api(dosen.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).status()).toBe(403);
  const sb = staf.halaman;
  expect((await api(kaprodi.konteks, "GET", "/api/pembimbing")).status()).toBe(403);
  await sb.goto("/");
  await expect(sb.getByText(/berkas berjalan belum punya Dosen Pembimbing/)).toBeVisible();
  await sb.getByRole("link", { name: "Tunjuk pembimbing" }).click();
  await expect(sb.getByRole("heading", { name: "Penunjukan Pembimbing", level: 1 })).toBeVisible();
  await sb.getByRole("checkbox", { name: `Pilih ${NAMA}` }).check();
  await sb.getByLabel("Dosen Pembimbing", { exact: true }).selectOption({ label: "Dosen Pembimbing Contoh (0 bimbingan aktif)" });
  await sb.getByRole("button", { name: "Tunjuk pembimbing" }).click();
  await expect(sb.getByText("Pembimbing ditunjuk").first()).toBeVisible();
  await expect(sb.getByRole("checkbox", { name: `Pilih ${NAMA}` })).toHaveCount(0);
  await expect(sb.getByRole("list", { name: "Beban bimbingan dosen" })).toContainText("1 bimbingan aktif");
  await sb.getByLabel("Tampilkan").selectOption("ada");
  await expect(sb.getByText("Pembimbing: Dosen Pembimbing Contoh")).toBeVisible();
  await sb.goto("/");
  await expect(sb.getByRole("heading", { name: "Selesaikan tugas yang menunggu Anda" })).toBeVisible();
  await expect(sb.getByText(/berkas berjalan belum punya Dosen Pembimbing/)).toHaveCount(0);
  expect((await api(dosen.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).status()).toBe(200);

  // --- Mahasiswa melihat kalender minggu: tiga minggu sejak penempatan, terbaru di atas
  await m.goto("/modul/pelaksanaan");
  await expect(m.getByRole("heading", { name: "Pelaksanaan", level: 1 })).toBeVisible();
  const daftar = await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).json();
  expect(daftar.minggu.map((x: { nomor: number }) => x.nomor)).toEqual([3, 2, 1]);
  const mingguIni = daftar.minggu[0].minggu_mulai as string;
  const mingguLalu = daftar.minggu[1].minggu_mulai as string;

  // --- Pagar: tidak ada yang bisa membuat logbook atas nama mahasiswa (403), baca pun dibatasi
  const isian = { versi: null, kegiatan: [], cpl_id: [], kendala: "", refleksi: "x" };
  for (const [nama, sesi] of [["staf biro", staf], ["kaprodi", kaprodi], ["dosen", dosen], ["mentor", mentor], ["pic", pic]] as const) {
    expect((await api(sesi.konteks, "PUT", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${mingguIni}`, isian)).status(), `${nama} tidak boleh membuat logbook`).toBe(403);
  }
  expect((await api(pic.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).status()).toBe(403);

  // --- Mahasiswa mengisi minggu ke-3: kegiatan, CPL, refleksi, bukti, lalu mengajukan
  await m.getByRole("link", { name: "Isi logbook minggu ke-3" }).click();
  await expect(m.getByRole("heading", { name: "Logbook minggu ke-3" })).toBeVisible();
  await m.getByLabel(/^Senin,/).fill("Membersihkan data penjualan dan menyiapkan dasbor.");
  await m.getByRole("checkbox", { name: /CPL-1/ }).check();
  await m.getByLabel("Refleksi", { exact: true }).fill("Belajar menulis kueri SQL yang efisien.");
  await m.getByLabel("Pilih berkas bukti").setInputFiles({ name: "foto-kerja.png", mimeType: "image/png", buffer: PNG });
  await expect(m.getByText("Bukti diunggah").first()).toBeVisible();
  await expect(m.getByText("foto-kerja.png")).toBeVisible();
  await expect(m.getByText(/Jam kegiatan: belum tersedia/)).toBeVisible();
  await m.getByRole("button", { name: "Ajukan ke Mentor" }).click();
  await m.getByRole("dialog").getByRole("button", { name: "Ajukan", exact: true }).click();
  await expect(m.getByText("Logbook diajukan").first()).toBeVisible();
  await expect(m.getByLabel("Refleksi", { exact: true })).toHaveAttribute("readonly", "");
  await expect(m.getByRole("button", { name: "Ajukan ke Mentor" })).toHaveCount(0);
  const idLogbook = (await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${mingguIni}`)).json()).logbook_id as string;

  // --- Urutan dan peran dijaga server: Dosen belum giliran, bukan pemeriksa tidak boleh
  const aksiLog = (sesi: typeof mhs, aksi: string, alasan?: string) =>
    api(sesi.konteks, "POST", `/api/pelaksanaan/logbook/${idLogbook}/aksi`, { aksi, alasan });
  expect((await aksiLog(dosen, "validasi")).status()).toBe(409);
  for (const sesi of [staf, kaprodi, pic, mhs]) expect((await aksiLog(sesi, "konfirmasi")).status()).toBe(403);
  expect((await aksiLog(mhs, "ajukan")).status()).toBe(409); // sudah diajukan

  // --- Minggu ke-2 dengan draf perangkat saat luring: tersimpan di perangkat lalu dikirim saat daring
  await m.goto("/modul/pelaksanaan");
  await m.getByRole("link", { name: "Isi logbook minggu ke-2" }).click();
  await expect(m.getByRole("heading", { name: "Logbook minggu ke-2" })).toBeVisible();
  await m.getByLabel("Refleksi", { exact: true }).fill("Ditulis saat sinyal hilang.");
  await mhs.konteks.setOffline(true);
  await expect(m.getByText(/Anda sedang luring/)).toBeVisible();
  await expect(m.getByRole("button", { name: /Simpan draf/ })).toBeDisabled();
  expect(await m.evaluate(() => Object.values(window.localStorage).some((v) => v.includes("Ditulis saat sinyal hilang.")))).toBe(true);
  await mhs.konteks.setOffline(false);
  await expect(m.getByText(/Anda sedang luring/)).toBeHidden();
  await m.reload();
  await expect(m.getByText(/Draf di perangkat ini belum tersimpan ke server/)).toBeVisible();
  await expect(m.getByLabel("Refleksi", { exact: true })).toHaveValue("Ditulis saat sinyal hilang.");
  await m.getByLabel(/^Selasa,/).fill("Menghadiri rapat mingguan tim data.");
  await m.getByRole("button", { name: "Simpan draf ke server" }).click();
  await expect(m.getByText("Draf tersimpan").first()).toBeVisible();
  await expect(m.getByText(/Draf di perangkat ini belum tersimpan ke server/)).toBeHidden();
  expect(await m.evaluate(() => Object.keys(window.localStorage).filter((k) => k.startsWith("pelaksanaan:draf:")).length)).toBe(0);
  expect(mingguLalu).toBeTruthy();

  // --- Mentor: antrean, tinjau, kembalikan dengan alasan (wajib)
  const mt = mentor.halaman;
  await mt.goto("/modul/pelaksanaan");
  const antreanMentor = mt.getByRole("list", { name: "Antrean pemeriksaan" });
  await expect(antreanMentor).toContainText(NAMA);
  await mt.getByRole("link", { name: `Tinjau Logbook ${NAMA}` }).click();
  await expect(mt.getByRole("heading", { name: "Logbook minggu ke-3" })).toBeVisible();
  await expect(mt.getByText("Membersihkan data penjualan dan menyiapkan dasbor.")).toBeVisible();
  await expect(mt.getByText("Belajar menulis kueri SQL yang efisien.")).toBeVisible();
  await expect(mt.getByRole("button", { name: "Unduh foto-kerja.png" })).toBeVisible();
  await mt.getByRole("button", { name: "Kembalikan ke mahasiswa" }).click();
  let dialog = mt.getByRole("dialog");
  await dialog.getByRole("button", { name: "Kembalikan", exact: true }).click(); // tanpa alasan ditahan
  await expect(dialog).toContainText("Tulis alasan pengembalian");
  await dialog.getByRole("textbox", { name: "Alasan pengembalian" }).fill("Uraian hari Senin terlalu singkat; jelaskan hasilnya.");
  await dialog.getByRole("button", { name: "Kembalikan", exact: true }).click();
  await expect(mt.getByText("Logbook dikembalikan").first()).toBeVisible();
  // Antrean bisa masih berisi tugas lain (progress report bulan lalu muncul sesudah bulan berganti).
  await expect(antreanMentor.or(mt.getByText("Tidak ada yang menunggu Anda"))).toBeVisible();
  await expect(mt.getByRole("link", { name: `Tinjau Logbook ${NAMA}` })).toHaveCount(0);

  // --- Mahasiswa melihat alasan, merevisi, dan mengajukan ulang (mulai lagi dari Mentor)
  await m.goto(`/modul/pelaksanaan/logbook/${mingguIni}`);
  const kartuAlasan = m.getByRole("region", { name: "Alasan pengembalian" });
  await expect(kartuAlasan).toContainText("Dikembalikan oleh Mentor Mitra");
  await expect(kartuAlasan).toContainText("Uraian hari Senin terlalu singkat");
  await m.getByLabel(/^Senin,/).fill("Membersihkan 12 ribu baris data penjualan, lalu membuat dasbor penjualan bulanan.");
  await m.getByRole("button", { name: "Ajukan ke Mentor" }).click();
  await m.getByRole("dialog").getByRole("button", { name: "Ajukan", exact: true }).click();
  await expect(m.getByText("Logbook diajukan").first()).toBeVisible();
  expect((await aksiLog(dosen, "validasi")).status()).toBe(409); // belum dikonfirmasi Mentor lagi

  // --- Mentor mengonfirmasi
  await mt.goto("/modul/pelaksanaan");
  await mt.getByRole("link", { name: `Tinjau Logbook ${NAMA}` }).click();
  await expect(mt.getByText(/12 ribu baris data penjualan/)).toBeVisible();
  await mt.getByRole("button", { name: "Konfirmasi logbook" }).click();
  await mt.getByRole("dialog").getByRole("button", { name: "Konfirmasi logbook" }).click();
  await expect(mt.getByText("Logbook dikonfirmasi").first()).toBeVisible();
  expect((await aksiLog(mentor, "validasi")).status()).toBe(403); // Mentor bukan Dosen

  // --- Dosen memvalidasi; logbook terkunci
  const d = dosen.halaman;
  await d.goto("/modul/pelaksanaan");
  await expect(d.getByRole("list", { name: "Antrean pemeriksaan" })).toContainText(NAMA);
  await d.getByRole("link", { name: `Tinjau Logbook ${NAMA}` }).click();
  await expect(d.getByRole("button", { name: "Konfirmasi logbook" })).toHaveCount(0);
  await d.getByRole("button", { name: "Validasi logbook" }).click();
  await d.getByRole("dialog").getByRole("button", { name: "Validasi logbook" }).click();
  await expect(d.getByText("Logbook divalidasi").first()).toBeVisible();

  await m.goto(`/modul/pelaksanaan/logbook/${mingguIni}`);
  await expect(m.getByText("Divalidasi", { exact: true }).first()).toBeVisible();
  await expect(m.getByLabel("Refleksi", { exact: true })).toHaveAttribute("readonly", "");
  await expect(m.getByRole("button", { name: /Ajukan ke Mentor|Simpan draf/ })).toHaveCount(0);
  const ubah = await api(mhs.konteks, "PUT", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${mingguIni}`, { ...isian, versi: 99 });
  expect(ubah.status()).toBe(409);
  expect((await aksiLog(dosen, "kembalikan", "Terlambat")).status()).toBe(409);

  // --- Laporan berkala: unggah, periksa Mentor, kembalikan Dosen, unggah ulang, periksa, terima
  await m.goto("/modul/pelaksanaan");
  await m.getByRole("tab", { name: "Laporan" }).click();
  await expect(m.getByRole("heading", { name: "Laporan Progres #1" })).toBeVisible();
  await expect(m.getByRole("heading", { name: "Laporan Progres #2" })).toBeVisible();
  await m.getByLabel("Berkas untuk Laporan Progres nomor 1").setInputFiles({ name: "progres-1.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(m.getByText("Laporan diunggah").first()).toBeVisible();
  const slot = async () =>
    ((await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/laporan`)).json()).slot as Array<{ nomor: number; laporan_id: string; status: string; dokumen: { versi: number } }>).find((s) => s.nomor === 1)!;
  const idLaporan = (await slot()).laporan_id;
  const aksiLap = (sesi: typeof mhs, aksi: string, alasan?: string) =>
    api(sesi.konteks, "POST", `/api/pelaksanaan/laporan/${idLaporan}/aksi`, { aksi, alasan });
  expect((await aksiLap(dosen, "terima")).status()).toBe(409); // belum diperiksa Mentor
  expect((await aksiLap(staf, "periksa")).status()).toBe(403);

  await mt.goto("/modul/pelaksanaan");
  await mt.getByRole("link", { name: `Tinjau Laporan Progres #1 ${NAMA}` }).click();
  await expect(mt.getByText(/progres-1\.pdf/)).toBeVisible();
  await mt.getByRole("button", { name: "Periksa laporan" }).click();
  await mt.getByRole("dialog").getByRole("button", { name: "Periksa laporan" }).click();
  await expect(mt.getByText("Laporan diperiksa").first()).toBeVisible();

  await d.goto("/modul/pelaksanaan");
  await d.getByRole("link", { name: `Tinjau Laporan Progres #1 ${NAMA}` }).click();
  await d.getByRole("button", { name: "Kembalikan ke mahasiswa" }).click();
  dialog = d.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Alasan pengembalian" }).fill("Tambahkan analisis hasil pada bab 2.");
  await dialog.getByRole("button", { name: "Kembalikan", exact: true }).click();
  await expect(d.getByText("Laporan dikembalikan").first()).toBeVisible();

  await m.goto("/modul/pelaksanaan");
  await m.getByRole("tab", { name: "Laporan" }).click();
  await expect(m.getByText(/Dikembalikan oleh Dosen Pembimbing/)).toBeVisible();
  await expect(m.getByText(/Tambahkan analisis hasil pada bab 2/)).toBeVisible();
  await m.getByLabel("Berkas untuk Laporan Progres nomor 1").setInputFiles({ name: "progres-1-revisi.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(m.getByText("Laporan diunggah").first()).toBeVisible();
  await expect(m.getByText(/progres-1-revisi\.pdf/)).toBeVisible();
  await expect(m.getByText(/versi 2/)).toBeVisible();
  expect((await slot()).dokumen.versi).toBe(2);
  expect((await aksiLap(dosen, "terima")).status()).toBe(409); // unggah ulang mulai lagi dari Mentor

  await mt.goto("/modul/pelaksanaan");
  await mt.getByRole("link", { name: `Tinjau Laporan Progres #1 ${NAMA}` }).click();
  await mt.getByRole("button", { name: "Periksa laporan" }).click();
  await mt.getByRole("dialog").getByRole("button", { name: "Periksa laporan" }).click();
  await expect(mt.getByText("Laporan diperiksa").first()).toBeVisible();

  await d.goto("/modul/pelaksanaan");
  await d.getByRole("link", { name: `Tinjau Laporan Progres #1 ${NAMA}` }).click();
  await d.getByRole("button", { name: "Terima laporan" }).click();
  await d.getByRole("dialog").getByRole("button", { name: "Terima laporan" }).click();
  await expect(d.getByText("Laporan diterima").first()).toBeVisible();

  await m.goto("/modul/pelaksanaan");
  await m.getByRole("tab", { name: "Laporan" }).click();
  const kartu = m.getByRole("listitem").filter({ hasText: "Laporan Progres #1" });
  await expect(kartu).toContainText("Diterima");
  await expect(kartu.getByRole("button", { name: /Unggah/ })).toHaveCount(0);
  expect((await slot()).status).toBe("diterima_pembimbing");
  expect((await api(mhs.konteks, "POST", `/api/pelaksanaan/berkas/${idBerkas}/laporan?jenis=Laporan%20Progres&nomor=1`, undefined)).status()).not.toBe(201);

  for (const x of [mhs, mentor, dosen, staf, kaprodi, pic]) await x.konteks.close();
});
