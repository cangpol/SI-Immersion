import { expect, test } from "@playwright/test";
import { AKUN, PDF, api, masuk, masukDenganPerangkat } from "./bantu";

// Kriteria Prompt 12, lewat antarmuka sungguhan: mahasiswa absen dengan foto dari kamera (palsu) dan lokasi (palsu),
// absen di luar titik masuk antrean Mentor, Mentor melihat foto dan mengonfirmasi, jam logbook terisi dari presensi
// tervalidasi, serta izin diajukan mahasiswa dan diputuskan Mentor. Bergantung pada spek 04 sampai 07: Mahasiswa Contoh 6
// sudah Berjalan dengan LA berlaku. Seed e2e_m6.sql memberi lowongan jadwal kerja sepanjang pekan dan satu titik absen
// terverifikasi di Monas. Kamera dan lokasi adalah buatan Playwright, bukan perangkat nyata.
const NAMA = "Mahasiswa Contoh 6";
const DI_TITIK = { latitude: -6.175392, longitude: 106.827153, accuracy: 12 };
const DI_LUAR = { latitude: -6.165392, longitude: 106.827153, accuracy: 12 }; // sekitar 1,1 km dari titik

test("Presensi foto berlokasi: absen, antrean dan foto Mentor, jam logbook, serta izin", async ({ browser }) => {
  const mhs = await masukDenganPerangkat(browser, AKUN.mhs6, { width: 390, height: 844 }, DI_TITIK);
  const mentor = await masuk(browser, AKUN.mentor);
  const dosen = await masuk(browser, AKUN.dosen);
  const kaprodi = await masuk(browser, AKUN.kaprodiTI);
  const pic = await masuk(browser, AKUN.pic);
  const m = mhs.halaman;
  const idBerkas = (await (await api(mhs.konteks, "GET", "/api/pendaftaran/saya")).json()).berkas_id as string;
  const kalender = async (sesi = mhs, bulan = "") =>
    (await (await api(sesi.konteks, "GET", `/api/presensi/berkas/${idBerkas}${bulan}`)).json()) as {
      bulan: string;
      hari_ini: { tanggal: string; bisa_masuk: boolean; bisa_pulang: boolean } | null;
      titik: unknown[];
      presensi: { id: string; jenis: string; hasil: string; konfirmasi: string; foto_tersedia: boolean }[];
      izin: { id: string; jenis: string; tanggal: string; status: string; alasan: string | null; ada_bukti: boolean }[];
    };

  // --- Keadaan awal dari server: hanya Absen masuk yang aktif; titik absen terverifikasi ada
  let k = await kalender();
  expect(k.hari_ini?.bisa_masuk).toBe(true);
  expect(k.hari_ini?.bisa_pulang).toBe(false);
  expect(k.titik).toHaveLength(1);
  const hariIni = k.hari_ini!.tanggal;
  const [y, mo, d] = hariIni.split("-").map(Number);
  const geser = (n: number) => new Date(Date.UTC(y!, mo! - 1, d! + n)).toISOString().slice(0, 10);

  // --- Mahasiswa absen masuk di titik: kamera depan palsu, foto dan lokasi diambil bersamaan, tanpa unggah galeri
  // Mentor menampilkan kode yang berganti di layar; QR-nya membuka alamat dengan kode itu di HP mahasiswa.
  const layar = mentor.halaman;
  await layar.goto("/modul/pelaksanaan");
  await layar.getByRole("link", { name: "Tampilkan kode absen" }).click();
  await expect(layar.getByRole("img", { name: "QR kode absen" })).toBeVisible();
  const kodeLayar = (await layar.getByTestId("kode-absen").innerText()).replace(" ", "");
  expect((await api(mhs.konteks, "GET", "/api/presensi/kode")).status()).toBe(403);
  await m.goto(`/modul/presensi?kode=${kodeLayar}`);
  await expect(m.getByRole("heading", { name: "Absen hari ini" })).toBeVisible();
  await expect(m.getByRole("button", { name: "Absen pulang" })).toBeDisabled();
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true); // tanpa gulir horizontal di HP
  await m.getByRole("button", { name: "Absen masuk" }).click();
  const dialog = m.getByRole("dialog", { name: "Absen masuk" });
  await expect(dialog.getByRole("button", { name: "Ambil foto" })).toBeEnabled();
  expect(await m.locator("input[type=file]").count()).toBe(0);
  await dialog.getByRole("button", { name: "Ambil foto" }).click();
  await expect(dialog.getByRole("img", { name: "Foto absen Anda" })).toBeVisible();
  await expect(dialog.getByText(/Akurasi GPS sekitar 12 m/)).toBeVisible();
  await dialog.getByLabel("Kode di layar tempat magang").fill("AAAAAA");
  await dialog.getByRole("button", { name: "Kirim absen masuk" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Kode absen salah"); // tidak tercatat, bisa dicoba lagi
  await dialog.getByLabel("Kode di layar tempat magang").fill(kodeLayar);
  await dialog.getByRole("button", { name: "Kirim absen masuk" }).click();
  await expect(dialog.getByText("Sesuai titik")).toBeVisible();
  await dialog.getByRole("button", { name: "Selesai" }).click();
  await expect(m.getByRole("button", { name: "Absen masuk" })).toBeDisabled(); // sudah absen: server menonaktifkannya
  await expect(m.getByRole("button", { name: "Absen pulang" })).toBeEnabled();

  // --- Absen pulang di luar titik: tetap tercatat, menunggu Mentor, dengan sebab yang jelas
  await mhs.konteks.setGeolocation(DI_LUAR);
  await m.getByRole("button", { name: "Absen pulang" }).click();
  const dialogPulang = m.getByRole("dialog", { name: "Absen pulang" });
  await expect(dialogPulang.getByRole("button", { name: "Ambil foto" })).toBeEnabled();
  await dialogPulang.getByRole("button", { name: "Ambil foto" }).click();
  await expect(dialogPulang.getByRole("img", { name: "Foto absen Anda" })).toBeVisible();
  await dialogPulang.getByRole("button", { name: "Kirim absen pulang" }).click();
  await expect(dialogPulang.getByText("Di luar titik, menunggu Mentor")).toBeVisible();
  await expect(dialogPulang.getByText(/di luar radiusnya/)).toBeVisible();
  await dialogPulang.getByRole("button", { name: "Selesai" }).click();
  k = await kalender();
  expect(k.presensi.map((p) => [p.jenis, p.hasil, p.konfirmasi])).toEqual([
    ["masuk", "sesuai_titik", "tidak_perlu"],
    ["pulang", "di_luar_titik", "menunggu"],
  ]);
  expect(k.hari_ini?.bisa_pulang).toBe(false); // satu kali per jenis per hari
  await expect(m.getByRole("list", { name: /^Kehadiran / })).toContainText("Di luar titik, menunggu Mentor");

  // --- Pagar: hanya mahasiswa pemilik yang bisa absen, dan foto hanya untuk Mentor, Dosen, dan Biro
  const query = "jenis=masuk&latitude=-6.1&longitude=106.8&akurasi_m=5";
  for (const [nama, sesi] of [["mentor", mentor], ["dosen", dosen], ["kaprodi", kaprodi], ["pic", pic]] as const) {
    expect((await api(sesi.konteks, "POST", `/api/presensi/berkas/${idBerkas}/absen?${query}`)).status(), `${nama} tidak boleh absen`).toBe(403);
  }
  const idFoto = k.presensi[1]!.id;
  for (const [nama, sesi, status] of [["mentor", mentor, 200], ["dosen", dosen, 200], ["kaprodi", kaprodi, 403], ["pic", pic, 403], ["mahasiswa pemilik", mhs, 403]] as const) {
    expect((await api(sesi.konteks, "GET", `/api/presensi/${idFoto}/foto`)).status(), `foto untuk ${nama}`).toBe(status);
  }
  expect((await api(kaprodi.konteks, "GET", `/api/presensi/berkas/${idBerkas}`)).status()).toBe(200); // kalender boleh dibaca Kaprodi
  expect((await api(pic.konteks, "GET", `/api/presensi/berkas/${idBerkas}`)).status()).toBe(403);

  // --- Mentor: tugas muncul di antrean, foto dibuka lewat tautan bertanda tangan, lalu dikonfirmasi
  const mt = mentor.halaman;
  await mt.goto("/modul/pelaksanaan");
  await expect(mt.getByRole("list", { name: "Antrean pemeriksaan" })).toContainText("Absen pulang di luar titik");
  await mt.getByRole("link", { name: `Tinjau Absen pulang di luar titik ${NAMA}` }).click();
  await expect(mt.getByRole("heading", { name: "Kehadiran mahasiswa" })).toBeVisible();
  await mt.getByRole("button", { name: "Lihat foto" }).nth(1).click(); // foto absen pulang
  const foto = mt.getByRole("dialog", { name: "Foto absen" }).getByRole("img");
  await expect(foto).toBeVisible();
  await expect.poll(() => foto.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0)).toBe(true);
  await mt.keyboard.press("Escape");
  await mt.getByRole("button", { name: `Konfirmasi absen absen pulang ${hariIni}` }).click();
  await expect(mt.getByText("Absen dikonfirmasi").first()).toBeVisible();
  await expect(mt.getByRole("button", { name: /^Konfirmasi absen/ })).toHaveCount(0);
  expect((await kalender()).presensi[1]).toMatchObject({ konfirmasi: "dikonfirmasi" });
  // Keputusan final: tidak bisa diputuskan lagi, dan Dosen tidak punya aksinya.
  expect((await api(mentor.konteks, "POST", `/api/presensi/${idFoto}/aksi`, { aksi: "tolak", alasan: "x" })).status()).toBe(409);
  expect((await api(dosen.konteks, "POST", `/api/presensi/${idFoto}/aksi`, { aksi: "konfirmasi" })).status()).toBe(403);

  // --- Dosen hanya membaca: foto bisa dilihat, tidak ada tombol keputusan
  const ds = dosen.halaman;
  await ds.goto(`/modul/pelaksanaan/kehadiran/${idBerkas}`);
  await expect(ds.getByRole("heading", { name: "Kehadiran mahasiswa" })).toBeVisible();
  await expect(ds.getByRole("button", { name: "Lihat foto" }).first()).toBeVisible();
  await expect(ds.getByRole("button", { name: /^(Konfirmasi|Tolak|Setujui)/ })).toHaveCount(0);

  // --- Jam logbook terisi dari presensi tervalidasi (masuk di titik dan pulang yang dikonfirmasi)
  const daftar = await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook`)).json();
  const mingguIni = daftar.minggu[0].minggu_mulai as string;
  const logbook = await (await api(mhs.konteks, "GET", `/api/pelaksanaan/berkas/${idBerkas}/logbook/${mingguIni}`)).json();
  expect(logbook.jam_tersedia).toBe(true);
  expect(typeof logbook.jam).toBe("number");
  await m.goto(`/modul/pelaksanaan/logbook/${mingguIni}`);
  await expect(m.getByText(/Jam hadir tervalidasi minggu ini: \d+,\d jam/)).toBeVisible();

  // --- Izin: Lokasi Lain (besok) dan Sakit (kemarin, dengan bukti) diajukan mahasiswa lewat antarmuka
  const besok = geser(1);
  const kemarin = geser(-1);
  await m.goto("/modul/pelaksanaan");
  await m.getByRole("tab", { name: "Presensi" }).click();
  await m.getByRole("button", { name: "Ajukan izin" }).click();
  let izin = m.getByRole("dialog", { name: "Ajukan izin" });
  await izin.getByLabel("Tanggal").fill(besok);
  await izin.getByLabel("Keterangan").fill("Kunjungan ke kantor klien");
  await izin.getByLabel("Nama tempat kerja").fill("Kantor klien");
  await izin.getByLabel("Garis lintang").fill("-6,2");
  await izin.getByLabel("Garis bujur").fill("106,8");
  await izin.getByRole("button", { name: "Ajukan izin" }).click();
  await expect(m.getByText("Izin diajukan").first()).toBeVisible();
  await expect(m.getByRole("dialog")).toBeHidden();

  await m.getByRole("button", { name: "Ajukan izin" }).click();
  izin = m.getByRole("dialog", { name: "Ajukan izin" });
  await izin.getByLabel("Jenis izin").selectOption("sakit");
  await izin.getByLabel("Tanggal").fill(kemarin);
  await izin.getByLabel("Keterangan").fill("Demam tinggi");
  await izin.getByLabel("Bukti").setInputFiles({ name: "surat-dokter.pdf", mimeType: "application/pdf", buffer: PDF });
  await izin.getByRole("button", { name: "Ajukan izin" }).click();
  await expect(m.getByRole("dialog")).toBeHidden();
  // Aturan tanggal ditegakkan server: Izin Lokasi Lain untuk hari ini ditolak 422 dengan pesan yang jelas.
  const tolak = await api(mhs.konteks, "POST", `/api/presensi/berkas/${idBerkas}/izin-lokasi`, {
    tanggal: hariIni, keterangan: "x", lokasi_nama: "x", latitude: -6.2, longitude: 106.8, radius_m: 100,
  });
  expect(tolak.status()).toBe(422);

  // --- Mentor memutuskan: Lokasi Lain disetujui, Sakit ditolak dengan alasan; bukti sakit hanya untuk yang berhak
  const bulanBesok = `?bulan=${besok.slice(0, 7)}`;
  const bulanKemarin = `?bulan=${kemarin.slice(0, 7)}`;
  await mt.goto("/modul/pelaksanaan");
  await expect(mt.getByRole("list", { name: "Antrean pemeriksaan" })).toContainText("Izin lokasi lain");
  await expect(mt.getByRole("list", { name: "Antrean pemeriksaan" })).toContainText("Izin sakit");
  await mt.getByRole("link", { name: `Tinjau Izin sakit ${NAMA}` }).click();
  await expect(mt.getByRole("heading", { name: "Kehadiran mahasiswa" })).toBeVisible();
  if (besok.slice(0, 7) !== hariIni.slice(0, 7) || kemarin.slice(0, 7) !== hariIni.slice(0, 7)) {
    // Awal atau akhir bulan: izin ada di bulan lain, jadi keputusan lewat API (antarmuka yang sama mengirim aksi yang sama).
    const izinSemua = [...(await kalender(mentor, bulanBesok)).izin, ...(await kalender(mentor, bulanKemarin)).izin];
    const lokasi = izinSemua.find((i) => i.jenis === "lokasi_lain")!;
    const sakit = izinSemua.find((i) => i.jenis === "sakit")!;
    expect((await api(mentor.konteks, "POST", `/api/presensi/izin/${lokasi.id}/aksi`, { aksi: "setujui" })).status()).toBe(200);
    expect((await api(mentor.konteks, "POST", `/api/presensi/izin/${sakit.id}/aksi`, { aksi: "tolak", alasan: "Bukti tidak terbaca" })).status()).toBe(200);
  } else {
    await mt.getByRole("button", { name: `Setujui izin izin ${besok}` }).click();
    await expect(mt.getByText("Izin disetujui").first()).toBeVisible();
    await mt.getByRole("button", { name: `Tolak izin izin ${kemarin}` }).click();
    const dialogTolak = mt.getByRole("dialog", { name: "Tolak izin?" });
    await dialogTolak.getByRole("button", { name: "Tolak izin" }).click();
    await expect(dialogTolak.getByRole("alert")).toContainText("Tulis alasan penolakan"); // alasan wajib
    await dialogTolak.getByLabel("Alasan penolakan").fill("Bukti tidak terbaca");
    await dialogTolak.getByRole("button", { name: "Tolak izin" }).click();
    await expect(mt.getByText("Izin ditolak").first()).toBeVisible();
  }
  const semuaIzin = [...(await kalender(mhs, bulanBesok)).izin, ...(await kalender(mhs, bulanKemarin)).izin];
  const lokasi = semuaIzin.find((i) => i.jenis === "lokasi_lain")!;
  const sakit = semuaIzin.find((i) => i.jenis === "sakit")!;
  expect(lokasi.status).toBe("disetujui");
  expect(sakit).toMatchObject({ status: "ditolak", alasan: "Bukti tidak terbaca", ada_bukti: true });
  for (const [nama, sesi, status] of [["mentor", mentor, 200], ["dosen", dosen, 200], ["kaprodi", kaprodi, 403], ["pic", pic, 403], ["mahasiswa pemilik", mhs, 403]] as const) {
    expect((await api(sesi.konteks, "GET", `/api/presensi/izin/${sakit.id}/bukti`)).status(), `bukti izin untuk ${nama}`).toBe(status);
  }
  // Keputusan izin final, dan antrean Mentor kosong dari absen dan izin.
  expect((await api(mentor.konteks, "POST", `/api/presensi/izin/${sakit.id}/aksi`, { aksi: "setujui" })).status()).toBe(409);
  const antrean = await (await api(mentor.konteks, "GET", "/api/pelaksanaan/antrean")).json();
  expect(antrean.tugas.filter((t: { jenis: string }) => t.jenis === "presensi" || t.jenis === "izin")).toHaveLength(0);

  // --- Mahasiswa melihat alasan penolakan di kalendernya (bila bulan yang tampil memuatnya)
  await m.goto("/modul/pelaksanaan");
  await m.getByRole("tab", { name: "Presensi" }).click();
  await expect(m.getByRole("list", { name: /^Kehadiran / })).toContainText("Dikonfirmasi Mentor");
  if (kemarin.slice(0, 7) === hariIni.slice(0, 7)) {
    await expect(m.getByRole("list", { name: /^Kehadiran / })).toContainText("Alasan Mentor: Bukti tidak terbaca");
  }
  expect(await m.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  for (const s of [mhs, mentor, dosen, kaprodi, pic]) await s.konteks.close();
});
