import { expect, test } from "@playwright/test";
import { AKUN, PDF, api, masuk } from "./bantu";

// Kriteria Prompt 13, lewat antarmuka sungguhan: mahasiswa melaporkan masalah, Staf Biro melakukan triase (penanggung jawab
// Kaprodi menurut RACI, berkas masuk Intervensi), Kaprodi menangani, Staf mencatat selesai, Kaprodi menutup dan berkas kembali
// ke Berjalan. Mentor mengisi progress report sehingga peringatan nilai formatif rendah muncul untuk Dosen dan Staf; Staf
// menjadwalkan kunjungan dengan Dosen sebagai petugas, Dosen mengisi berita acara dengan lampiran, dan pihak lain hanya melihat
// jadwal. Kepala Biro mengubah ambang periode sehingga peringatan hilang. Bergantung pada spek 04 sampai 08: Mahasiswa Contoh 6
// sudah Berjalan dengan penempatan, LA, dan Dosen Pembimbing.
const NAMA = "Mahasiswa Contoh 6";

test("Monitoring: kasus sampai ditutup, progress report, peringatan dini, kunjungan, ambang, dan nomor WhatsApp", async ({ browser }) => {
  const mhs = await masuk(browser, AKUN.mhs6, { width: 390, height: 844 });
  const staf = await masuk(browser, AKUN.staf);
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  const mentor = await masuk(browser, AKUN.mentor);
  const dosen = await masuk(browser, AKUN.dosen);
  const kepala = await masuk(browser, AKUN.kepala);
  const pic = await masuk(browser, AKUN.pic);
  const m = mhs.halaman;
  const saya = (await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json()) as { berkas_id: string };
  const idBerkas = saya.berkas_id;
  const statusBerkas = async () => (await (await api(staf.konteks, "GET", `/api/berkas/${idBerkas}`)).json()).status as string;
  const hariIni = ((await (await api(mhs.konteks, "GET", `/api/presensi/berkas/${idBerkas}`)).json()) as { hari_ini: { tanggal: string } }).hari_ini.tanggal;
  expect(await statusBerkas()).toBe("berjalan");

  // --- Mahasiswa melaporkan masalah dari HP: menu Monitoring ada, formulir tervalidasi, tanpa gulir horizontal
  await m.goto("/modul/monitoring");
  await expect(m.getByRole("heading", { name: "Monitoring" })).toBeVisible();
  await expect(m.getByRole("navigation", { name: "Monitoring" }).getByRole("link", { name: "Peringatan dini" })).toHaveCount(0); // bukan untuk mahasiswa
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await m.getByRole("button", { name: "Laporkan masalah" }).first().click();
  const lapor = m.getByRole("dialog", { name: "Laporkan masalah" });
  await lapor.getByRole("button", { name: "Laporkan" }).click();
  await expect(lapor.getByText(/Tulis judul singkat masalahnya/)).toBeVisible();
  await lapor.getByLabel("Judul").fill("Mentor sulit dihubungi");
  await lapor.getByLabel("Uraian").fill("Tiga hari berturut-turut mentor tidak membalas pesan dan saya tidak tahu tugas berikutnya.");
  await lapor.getByLabel("Jenis masalah (usulan)").selectOption("akademik");
  await lapor.getByRole("button", { name: "Laporkan" }).click();
  await expect(m).toHaveURL(/\/modul\/monitoring\/kasus\/[0-9a-f-]{36}$/);
  const idKasus = m.url().split("/kasus/")[1]!;
  await expect(m.getByText("Dibuka, menunggu triase").first()).toBeVisible();
  await expect(m.getByText("Tidak ada aksi untuk Anda pada kasus ini sekarang.")).toBeVisible();
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // --- Pagar: Mentor yang bukan pembuka, PIC, dan Kaprodi (belum penanggung jawab) tidak melihat kasusnya; Staf dan Dosen melihat
  for (const [nama, sesi, status] of [["mentor", mentor, 403], ["pic", pic, 403], ["kaprodi", kaprodi, 403], ["dosen", dosen, 200], ["staf", staf, 200], ["kepala", kepala, 200]] as const) {
    expect((await api(sesi.konteks, "GET", `/api/monitoring/kasus/${idKasus}`)).status(), `kasus untuk ${nama}`).toBe(status);
  }
  expect((await api(kaprodi.konteks, "POST", `/api/monitoring/kasus/${idKasus}/aksi`, { aksi: "tangani" })).status()).toBe(403);
  expect((await api(mhs.konteks, "POST", `/api/monitoring/kasus/${idKasus}/aksi`, { aksi: "triase", penanggung_jawab_id: "00000000-0000-0000-0000-000000000001" })).status()).toBe(403);

  // --- Staf: triase, penanggung jawab Kaprodi dari daftar calon, berkas dipindahkan ke Intervensi
  const s = staf.halaman;
  await s.goto(`/modul/monitoring/kasus/${idKasus}`);
  await s.getByRole("button", { name: "Lakukan triase" }).click();
  const triase = s.getByRole("dialog", { name: "Triase kasus" });
  await triase.getByRole("button", { name: "Tetapkan" }).click();
  await expect(triase.getByText("Pilih penanggung jawab dari daftar calon.")).toBeVisible();
  const calon = triase.getByLabel("Penanggung jawab");
  await expect(calon.locator("option")).toHaveCount(2); // pilihan kosong + satu Kaprodi TI
  await calon.selectOption({ index: 1 });
  await triase.getByLabel(/Pindahkan berkas ke Intervensi/).check();
  await triase.getByRole("button", { name: "Tetapkan" }).click();
  await expect(s.getByText("Ditriase, menunggu respons").first()).toBeVisible();
  expect(await statusBerkas()).toBe("intervensi");
  // Urutan salah ditolak server walau tombolnya sudah hilang.
  expect((await api(staf.konteks, "POST", `/api/monitoring/kasus/${idKasus}/aksi`, { aksi: "triase", penanggung_jawab_id: "00000000-0000-0000-0000-000000000001" })).status()).toBe(409);

  // --- Kaprodi (penanggung jawab) menangani; Staf tidak bisa memutuskan atas namanya
  const k = kaprodi.halaman;
  await k.goto("/modul/monitoring");
  await k.getByRole("link", { name: "Buka kasus Mentor sulit dihubungi" }).click();
  expect((await api(staf.konteks, "POST", `/api/monitoring/kasus/${idKasus}/aksi`, { aksi: "tangani" })).status()).toBe(403);
  await k.getByRole("button", { name: "Mulai tangani" }).click();
  await k.getByRole("dialog").getByRole("button", { name: "Mulai tangani" }).click();
  await expect(k.getByText("Sedang ditangani", { exact: true }).first()).toBeVisible();

  // --- Staf mencatat tindakan (R), Kaprodi menutup (A); berkas kembali ke Berjalan
  await s.reload();
  await s.getByRole("button", { name: "Catat selesai" }).click();
  const selesai = s.getByRole("dialog", { name: "Catat tindakan" });
  await selesai.getByRole("button", { name: "Catat selesai" }).click();
  await expect(selesai.getByText("Tindakan yang dilakukan wajib diisi.")).toBeVisible();
  await selesai.getByLabel("Tindakan yang dilakukan").fill("Mentor dihubungi Biro dan jadwal bimbingan mingguan disepakati.");
  await selesai.getByRole("button", { name: "Catat selesai" }).click();
  await expect(s.getByText("Selesai, menunggu penutupan").first()).toBeVisible();
  expect(await statusBerkas()).toBe("intervensi"); // berkas tetap Intervensi sampai penanggung jawab menutup
  await k.reload();
  await k.getByRole("button", { name: "Tutup kasus" }).click();
  await k.getByRole("dialog").getByRole("button", { name: "Tutup kasus" }).click();
  await expect(k.getByText("Ditutup", { exact: true }).first()).toBeVisible();
  expect(await statusBerkas()).toBe("berjalan");
  await expect(k.getByRole("list", { name: "Riwayat kasus" })).toContainText("Kasus dibuka");
  await expect(k.getByRole("list", { name: "Riwayat kasus" })).toContainText("Ditutup");

  // --- Mentor mengisi progress report bulan berjalan dengan nilai formatif rendah
  const mt = mentor.halaman;
  await mt.goto(`/modul/monitoring/progress-report/${idBerkas}`);
  await expect(mt.getByRole("heading", { name: "Progress report", level: 1 })).toBeVisible();
  await mt.getByLabel("Nilai formatif (0 sampai 100)").fill("101");
  await mt.getByRole("button", { name: "Simpan progress report" }).click();
  await expect(mt.getByText("Nilai formatif berupa angka bulat 0 sampai 100.")).toBeVisible();
  await mt.getByLabel("Nilai formatif (0 sampai 100)").fill("50");
  await mt.getByLabel("Ringkasan kinerja").fill("Kehadiran baik, tetapi hasil kerja sering terlambat.");
  await mt.getByLabel("Catatan perbaikan (opsional)").fill("Perlu lebih disiplin pada tenggat.");
  await mt.getByRole("button", { name: "Simpan progress report" }).click();
  await expect(mt.getByText("Nilai formatif 50")).toBeVisible();
  // Hanya Mentor yang mengisi: Dosen membaca tanpa formulir, mahasiswa dan PIC ditolak.
  await dosen.halaman.goto(`/modul/monitoring/progress-report/${idBerkas}`);
  await expect(dosen.halaman.getByText("Nilai formatif 50")).toBeVisible();
  await expect(dosen.halaman.getByRole("button", { name: "Simpan progress report" })).toHaveCount(0);
  expect((await api(mhs.konteks, "GET", `/api/monitoring/berkas/${idBerkas}/progress-report`)).status()).toBe(403);
  expect((await api(pic.konteks, "GET", `/api/monitoring/berkas/${idBerkas}/progress-report`)).status()).toBe(403);
  expect((await api(dosen.konteks, "POST", `/api/monitoring/berkas/${idBerkas}/progress-report`, { bulan: "2026-01", nilai_formatif: 90, ringkasan: "x" })).status()).toBe(403);

  // --- Peringatan dini muncul untuk Dosen dan Staf, dihitung server dari nilai formatif terbaru
  const ds = dosen.halaman;
  await ds.goto("/modul/monitoring/peringatan");
  const kartuNilai = ds.getByRole("listitem").filter({ hasText: "Nilai formatif rendah" }).filter({ hasText: NAMA });
  await expect(kartuNilai).toBeVisible();
  await expect(kartuNilai.getByText("50 (ambang 60)")).toBeVisible();
  await expect(kartuNilai.getByRole("button", { name: "Jadwalkan kunjungan" })).toHaveCount(0); // hanya Staf
  expect((await api(mhs.konteks, "GET", "/api/monitoring/peringatan")).status()).toBe(403);
  expect((await api(mentor.konteks, "GET", "/api/monitoring/peringatan")).status()).toBe(403);

  // --- Staf menjadwalkan kunjungan dari peringatan itu, Dosen sebagai petugas
  await s.goto("/modul/monitoring/peringatan");
  await s.getByRole("listitem").filter({ hasText: "Nilai formatif rendah" }).filter({ hasText: NAMA }).getByRole("button", { name: "Jadwalkan kunjungan" }).click();
  const jadwal = s.getByRole("dialog", { name: "Jadwalkan kunjungan" });
  await jadwal.getByRole("button", { name: "Jadwalkan" }).click();
  await expect(jadwal.getByText("Pilih petugas yang akan melakukan kunjungan.")).toBeVisible();
  await jadwal.getByLabel("Tanggal").fill(hariIni);
  const petugas = jadwal.getByLabel("Petugas");
  await expect(petugas.locator("option")).toHaveCount(3); // kosong, Staf Biro, Dosen Pembimbing berkas
  await petugas.selectOption({ index: 2 });
  await jadwal.getByLabel("Tujuan").fill("Membahas nilai formatif dan rencana perbaikan di lokasi.");
  await jadwal.getByRole("button", { name: "Jadwalkan" }).click();
  await expect(s).toHaveURL(/\/modul\/monitoring\/kunjungan\/[0-9a-f-]{36}$/);
  const idKunjungan = s.url().split("/kunjungan/")[1]!;
  await expect(s.getByText("Dijadwalkan", { exact: true }).first()).toBeVisible();
  await expect(s.getByRole("button", { name: "Isi berita acara" })).toHaveCount(0); // bukan petugas

  // --- Dosen (petugas) mengunggah lampiran dan mengisi berita acara; jenis lampiran dinilai server dari isinya
  await ds.goto(`/modul/monitoring/kunjungan/${idKunjungan}`);
  await ds.getByLabel(/Unggah lampiran/).setInputFiles({ name: "berita-acara.pdf", mimeType: "application/pdf", buffer: PDF });
  await expect(ds.getByText("berita-acara.pdf").first()).toBeVisible();
  await ds.getByRole("button", { name: "Isi berita acara" }).click();
  const ba = ds.getByRole("dialog", { name: "Isi berita acara" });
  await ba.getByRole("button", { name: "Simpan dan selesaikan" }).click();
  await expect(ba.getByText("Tulis ringkasan hasil kunjungan.")).toBeVisible();
  await ba.getByLabel("Ringkasan hasil kunjungan").fill("Mahasiswa menyepakati rencana perbaikan dua mingguan.");
  await ba.getByLabel("Temuan yang perlu ditindaklanjuti (opsional)").fill("Tenggat tugas tidak tercatat jelas di mitra.");
  await ba.getByRole("button", { name: "Simpan dan selesaikan" }).click();
  await expect(ds.getByText("Selesai", { exact: true }).first()).toBeVisible();
  await expect(ds.getByText("Mahasiswa menyepakati rencana perbaikan dua mingguan.")).toBeVisible();

  // --- Staf membaca berita acara dan mengunduh lampiran; Mentor, mahasiswa, dan PIC hanya melihat jadwal
  await s.reload();
  await expect(s.getByText("Mahasiswa menyepakati rencana perbaikan dua mingguan.")).toBeVisible();
  await expect(s.getByRole("button", { name: "Unduh lampiran" })).toBeVisible();
  const unduh = await api(staf.konteks, "GET", `/api/monitoring/kunjungan/${idKunjungan}/lampiran`);
  expect(unduh.status()).toBe(200);
  expect((await unduh.json()).berlaku_detik).toBe(300);
  for (const [nama, sesi] of [["mentor", mentor], ["mahasiswa", mhs], ["pic", pic]] as const) {
    const detail = await (await api(sesi.konteks, "GET", `/api/monitoring/kunjungan/${idKunjungan}`)).json();
    expect(detail.boleh_lihat_berita_acara, `${nama} hanya jadwal`).toBe(false);
    expect(detail.ringkasan, `${nama} tanpa ringkasan`).toBeNull();
    expect((await api(sesi.konteks, "GET", `/api/monitoring/kunjungan/${idKunjungan}/lampiran`)).status(), `${nama} tanpa lampiran`).toBe(403);
  }
  await mentor.halaman.goto(`/modul/monitoring/kunjungan/${idKunjungan}`);
  await expect(mentor.halaman.getByText(/Anda hanya dapat melihat jadwal kunjungan ini/)).toBeVisible();
  // Selesai tidak bisa diulang atau dibatalkan.
  expect((await api(dosen.konteks, "POST", `/api/monitoring/kunjungan/${idKunjungan}/aksi`, { aksi: "selesaikan", ringkasan: "x" })).status()).toBe(409);
  expect((await api(staf.konteks, "POST", `/api/monitoring/kunjungan/${idKunjungan}/aksi`, { aksi: "batalkan", alasan: "x" })).status()).toBe(409);

  // --- Kepala Biro mengubah ambang periode: peringatan nilai formatif hilang dengan sendirinya; Staf hanya membaca
  const kp = kepala.halaman;
  await kp.goto("/modul/monitoring/pengaturan");
  await expect(kp.getByRole("heading", { name: "Ambang peringatan dini" })).toBeVisible();
  const nilaiMin = kp.getByLabel("Nilai formatif minimal");
  await expect(nilaiMin).toHaveValue("60");
  await nilaiMin.fill("101");
  await kp.getByRole("button", { name: "Simpan ambang" }).click();
  await expect(kp.getByText("Nilai formatif minimal harus berupa angka bulat 1 sampai 100.")).toBeVisible();
  await nilaiMin.fill("40");
  await kp.getByRole("button", { name: "Simpan ambang" }).click();
  await expect(kp.getByText("Ambang tersimpan").first()).toBeVisible();
  await staf.halaman.goto("/modul/monitoring/pengaturan");
  await expect(staf.halaman.getByLabel("Nilai formatif minimal")).toBeDisabled();
  await expect(staf.halaman.getByRole("button", { name: "Simpan ambang" })).toHaveCount(0);
  const periode = (await (await api(staf.konteks, "GET", "/api/periode")).json())[0].id as string;
  expect((await api(staf.konteks, "PUT", `/api/monitoring/periode/${periode}/ambang`, { logbook_telat_maks: 2, nilai_formatif_min: 10, kehadiran_min_persen: 50 })).status()).toBe(403);
  await ds.goto("/modul/monitoring/peringatan");
  await expect(ds.getByRole("listitem").filter({ hasText: "Nilai formatif rendah" }).filter({ hasText: NAMA })).toHaveCount(0);

  // --- Nomor WhatsApp: hanya dengan persetujuan, ditampilkan tersamar, dan dapat dihapus
  await m.goto("/");
  await m.getByRole("link", { name: "Pengaturan", exact: true }).click();
  await expect(m.getByRole("heading", { name: "Pengaturan" })).toBeVisible();
  await m.getByLabel("Nomor WhatsApp").fill("+6281234567890");
  await m.getByRole("button", { name: "Simpan nomor" }).click();
  await expect(m.getByText("Centang persetujuan agar nomor dapat disimpan.")).toBeVisible();
  await m.getByRole("checkbox").check();
  await m.getByRole("button", { name: "Simpan nomor" }).click();
  await expect(m.getByText("+62*******7890")).toBeVisible();
  await expect(m.getByText("+6281234567890", { exact: true })).toHaveCount(0);
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await m.getByRole("button", { name: "Hapus nomor" }).click();
  await expect(m.getByText("Belum ada nomor tersimpan.")).toBeVisible();
});
