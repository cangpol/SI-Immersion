// Membuat Berkas dummy di berbagai status LEWAT API (login pengembangan), supaya riwayat_status dan jejak_audit
// tercatat dan semua perpindahan status melalui workflow::jalankan_aksi. Hanya untuk pengembangan lokal.
//
// Prasyarat: backend berjalan dengan APP_ENV=development, database sudah diisi dev.sql + dev_dummy.sql, MinIO aktif.
// Jalankan:  node backend/seeds/buat_berkas_dummy.mjs        (opsional: API=http://127.0.0.1:8080)
// Aman diulang: mahasiswa yang sudah punya Berkas dilewati (satu Berkas per periode, 409 dari server).

import { PDF, AKUN, mhs, panggil, pastikan, aksi } from "./klien_dev.mjs";

const STAF = AKUN.staf;
const KAPRODI_TI = AKUN.kaprodiTI;

// Target akhir tiap mahasiswa. Kaprodi MJ tidak ada di seed dev, jadi mahasiswa MJ berhenti paling jauh di "terverifikasi".
const RENCANA = [
  [1, "eligible"], [2, "eligible"], [8, "eligible"],
  [4, "terverifikasi"], [7, "terverifikasi"],
  [5, "diajukan"], [9, "diajukan"], [12, "diajukan"],
  [10, "dikembalikan"],
  [3, "draf"], [11, "draf"], [14, "draf"],
];

async function proses(n, target) {
  const email = `mhs${n}@contoh.upitra.test`;
  const saya = await pastikan(await panggil(email, "GET", "/api/pendaftaran/saya"), "pendaftaran/saya");
  if (saya.berkas_id) return console.log(`mhs${n}: sudah punya Berkas, dilewati`);

  // Program Internship/Co-op (dokumen wajib: cv + portofolio)
  const program = saya.program_tersedia.find((p) => p.skema.startsWith("Internship")) ?? saya.program_tersedia[0];
  if (!program) throw new Error("Tidak ada program yang membuka pendaftaran. Jalankan dev_dummy.sql dulu.");

  const dibuat = await pastikan(await panggil(email, "POST", "/api/pendaftaran", { json: { program_id: program.id } }), "daftar");
  const id = dibuat.id ?? dibuat.berkas_id;
  await pastikan(await panggil(email, "PUT", `/api/berkas/${id}/isian`, {
    json: { minat: ["Analisis data", "Pengembangan web", "Pemasaran digital", "Riset terapan"][n % 4], motivasi: "Ingin menerapkan ilmu kuliah pada pekerjaan nyata dan membangun jejaring profesional." },
  }), "isian");
  if (target === "draf") return console.log(`mhs${n}: draf`);

  for (const jenis of program.dokumen_wajib) {
    await pastikan(await panggil(email, "POST", `/api/berkas/${id}/dokumen?jenis=${jenis}&nama=${jenis}.pdf`, { bytes: PDF }), `unggah ${jenis}`);
  }
  await aksi(email, id, "ajukan");
  if (target === "diajukan") return console.log(`mhs${n}: diajukan`);

  if (target === "dikembalikan") {
    await aksi(STAF, id, "kembalikan", "Portofolio belum memuat contoh pekerjaan. Lengkapi lalu ajukan ulang.");
    return console.log(`mhs${n}: dikembalikan ke mahasiswa`);
  }

  await aksi(STAF, id, "verifikasi");
  if (target === "terverifikasi") return console.log(`mhs${n}: terverifikasi`);

  await aksi(KAPRODI_TI, id, "setujui_eligibilitas");
  console.log(`mhs${n}: eligible`);
}

for (const [n, target] of RENCANA) {
  try { await proses(n, target); }
  catch (e) { console.error(`mhs${n} (target ${target}) GAGAL: ${e.message}`); }
}
