// Mengisi tahap Pelaksanaan untuk mhs1 (Berjalan) lewat API: logbook mingguan di berbagai status dan satu laporan progres.
// Prasyarat: lanjut_matching_dummy.mjs dan dev_dummy_pelaksanaan.sql sudah dijalankan.
// Jalankan:  node backend/seeds/lanjut_pelaksanaan_dummy.mjs
// Hasil: Kaprodi menunjuk Dosen Pembimbing (lewat API) untuk berkas Berjalan di prodinya yang belum punya; semua
// minggu logbook sejak penempatan tervalidasi, kecuali tiga terakhir (dikonfirmasi Mentor, diajukan, draf);
// laporan berkala diterima Dosen kecuali dua slot terakhir.
// Aman diulang: minggu yang sudah punya isian dan slot laporan yang sudah terisi dilewati.
import { AKUN, PDF, mhs, panggil, pastikan } from "./klien_dev.mjs";

const MENTOR = "mentor@mitra-a.contoh.test";
const DOSEN = "dosen@contoh.upitra.test";
const jalan = async (email, metode, path, opsi) => pastikan(await panggil(email, metode, path, opsi), `${metode} ${path}`);

const saya = await jalan(mhs(1), "GET", "/api/pendaftaran/saya");
const b = saya.berkas_id;
const status = (await jalan(mhs(1), "GET", `/api/berkas/${b}`)).status;
if (status !== "berjalan") throw new Error(`mhs1 berstatus ${status}, bukan berjalan. Jalankan lanjut_matching_dummy.mjs dulu.`);

// Dosen Pembimbing ditunjuk Kaprodi lewat satu-satunya jalurnya; tanpa ini logbook tidak bisa divalidasi.
const penunjukan = await jalan(AKUN.kaprodiTI, "GET", "/api/pembimbing?daftar=tanpa&ukuran=50");
const sasaran = penunjukan.berkas.filter((x) => x.status === "berjalan").map((x) => x.id);
if (sasaran.length > 0) {
  const dosen = penunjukan.dosen.find((x) => x.nama === "Dosen Pembimbing Contoh");
  if (!dosen) throw new Error("Dosen Pembimbing Contoh tidak ada di daftar pilihan Kaprodi TI. Periksa seed dev.sql.");
  await jalan(AKUN.kaprodiTI, "POST", "/api/pembimbing", {
    json: { aksi: "tunjuk_pembimbing", berkas_ids: sasaran, dosen_id: dosen.id },
  });
  console.log(`Pembimbing ditunjuk untuk ${sasaran.length} berkas`);
}

const URAIAN = [
  "Menyiapkan lingkungan kerja dan mempelajari alur data penjualan.",
  "Membersihkan data penjualan dan menulis kueri SQL untuk ringkasan bulanan.",
  "Membuat dasbor awal dan mendiskusikan metrik dengan mentor.",
  "Menyusun laporan temuan dan presentasi singkat kepada tim.",
];
const REFLEKSI = [
  "Belajar membaca skema data yang belum familier.",
  "Kueri awal lambat; belajar memakai indeks dan agregasi yang lebih efisien.",
  "Komunikasi dengan mentor membantu menyempitkan pertanyaan bisnis.",
  "Perlu latihan menyampaikan hasil analisis secara ringkas.",
];
const tambahHari = (iso, n) => { const d = new Date(`${iso}T00:00:00Z`); d.setUTCDate(d.getUTCDate() + n); return d.toISOString().slice(0, 10); };

const daftar = await jalan(mhs(1), "GET", `/api/pelaksanaan/berkas/${b}/logbook`);
// Terlama dulu. Dari belakang: minggu terakhir draf, sebelumnya diajukan, sebelumnya dikonfirmasi Mentor, sisanya (semua minggu lebih awal) tervalidasi.
const minggu = [...daftar.minggu].sort((x, y) => x.nomor - y.nomor);
const URUTAN = ["draf", "diajukan", "dikonfirmasi_mentor", "divalidasi_pembimbing"];
for (const [i, m] of minggu.entries()) {
  const dariBelakang = minggu.length - 1 - i; // 0 = terbaru
  const target = URUTAN[Math.min(dariBelakang === 0 ? 0 : dariBelakang, 3)];
  let d = await jalan(mhs(1), "GET", `/api/pelaksanaan/berkas/${b}/logbook/${m.minggu_mulai}`);
  if (!d.logbook_id) {
    const isian = {
      versi: null,
      kegiatan: [0, 1, 2].map((k) => ({ tanggal: tambahHari(m.minggu_mulai, k), uraian: URAIAN[(i + k) % URAIAN.length] })),
      cpl_id: d.pilihan_cpl.slice(0, 1).map((c) => c.id),
      kendala: i % 2 ? "Akses ke basis data produksi baru diberikan di tengah minggu." : "",
      refleksi: REFLEKSI[i % REFLEKSI.length],
    };
    await jalan(mhs(1), "PUT", `/api/pelaksanaan/berkas/${b}/logbook/${m.minggu_mulai}`, { json: isian });
    d = await jalan(mhs(1), "GET", `/api/pelaksanaan/berkas/${b}/logbook/${m.minggu_mulai}`);
  }
  // Lanjutkan dari status sekarang sampai target (aman bila skrip pernah berhenti di tengah).
  const langkah = [["ajukan", mhs(1)], ["konfirmasi", MENTOR], ["validasi", DOSEN]];
  for (let r = URUTAN.indexOf(d.status); r >= 0 && r < URUTAN.indexOf(target); r++) {
    await jalan(langkah[r][1], "POST", `/api/pelaksanaan/logbook/${d.logbook_id}/aksi`, { json: { aksi: langkah[r][0] } });
  }
  console.log(`Minggu ${m.nomor}: ${target}`);
}

// Laporan berkala: semua slot kecuali dua terakhir diunggah, diperiksa Mentor, dan diterima Dosen
const slotAwal = (await jalan(mhs(1), "GET", `/api/pelaksanaan/berkas/${b}/laporan`)).slot;
if (slotAwal.length === 0) console.log("Tidak ada slot laporan (jenis_laporan belum diisi atau belum ada periode laporan).");
for (const sl of slotAwal.slice(0, Math.max(0, slotAwal.length - 2))) {
  if (sl.laporan_id) { console.log(`${sl.jenis} #${sl.nomor}: sudah ada (${sl.status}), dilewati`); continue; }
  await jalan(mhs(1), "POST", `/api/pelaksanaan/berkas/${b}/laporan?jenis=${encodeURIComponent(sl.jenis)}&nomor=${sl.nomor}`, { bytes: PDF });
  const id = (await jalan(mhs(1), "GET", `/api/pelaksanaan/berkas/${b}/laporan`)).slot.find((x) => x.nomor === sl.nomor).laporan_id;
  await jalan(MENTOR, "POST", `/api/pelaksanaan/laporan/${id}/aksi`, { json: { aksi: "periksa" } });
  await jalan(DOSEN, "POST", `/api/pelaksanaan/laporan/${id}/aksi`, { json: { aksi: "terima" } });
  console.log(`${sl.jenis} #${sl.nomor}: diterima Dosen`);
}
