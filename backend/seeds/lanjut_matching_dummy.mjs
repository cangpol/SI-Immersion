// Melanjutkan Berkas dummy dari Eligible sampai Gate Eligibility, Matching, Learning Agreement, dan Gate Placement,
// semuanya lewat API sehingga aturan peran, urutan, riwayat_status, dan jejak_audit berlaku seperti pemakaian nyata.
//
// Prasyarat: buat_berkas_dummy.mjs sudah dijalankan; dev_dummy_matching.sql sudah dimuat (templat LA, CPL, pemetaan SKS).
// Jalankan:  node backend/seeds/lanjut_matching_dummy.mjs
// Hasil: mhs1 -> Berjalan (LA lengkap, lolos Gate Placement); mhs2 -> Diterima Mitra; mhs8 -> Tidak Lolos (dicoret).
// Aman diulang: tahap yang sudah lewat dilewati.
import { AKUN, mhs, panggil, pastikan } from "./klien_dev.mjs";

const jalan = async (email, metode, path, json) => pastikan(await panggil(email, metode, path, json === undefined ? {} : { json }), `${metode} ${path}`);
const saya = (n) => jalan(mhs(n), "GET", "/api/pendaftaran/saya");
const statusBerkas = async (n) => (await jalan(mhs(n), "GET", `/api/berkas/${(await saya(n)).berkas_id}`)).status;
const idBerkas = async (n) => (await saya(n)).berkas_id;

async function gate(jenis, periodeId, { coret = [], rekomendasi = true } = {}) {
  const dibuat = await jalan(AKUN.staf, "POST", "/api/gate/paket", { jenis, periode_id: periodeId });
  const id = dibuat.id ?? dibuat.paket?.id ?? dibuat.ringkasan?.id;
  if (!id) throw new Error(`Id paket tidak ditemukan: ${JSON.stringify(dibuat)}`);
  await jalan(AKUN.staf, "POST", `/api/gate/paket/${id}/aksi`, { aksi: "ajukan" });
  if (jenis === "eligibility") {
    await jalan(AKUN.dekan, "POST", `/api/gate/paket/${id}/catatan`, { isi: "Fakultas menyatakan daftar sudah sesuai." });
  }
  if (rekomendasi) await jalan(AKUN.wr, "POST", `/api/gate/paket/${id}/aksi`, { aksi: "rekomendasikan" });
  await jalan(AKUN.rektor, "POST", `/api/gate/paket/${id}/aksi`, { aksi: "tetapkan", ...(coret.length ? { coret } : {}) });
  console.log(`Gate ${jenis}: paket ${id} ditetapkan`);
}

const periode = (await jalan(AKUN.staf, "GET", "/api/periode"))[0].id;

// --- Gate Eligibility: mhs1 dan mhs2 lolos ke Matching, mhs8 dicoret.
if ((await statusBerkas(1)) === "eligible") {
  await gate("eligibility", periode, { coret: [{ berkas_id: await idBerkas(8), alasan: "Data pendukung perlu dilengkapi" }] });
} else console.log("Gate Eligibility: dilewati (mhs1 tidak lagi Eligible)");

// --- Matching
async function pilihLowongan(n, judul) {
  const b = await idBerkas(n);
  const pref = await jalan(mhs(n), "GET", `/api/berkas/${b}/preferensi`);
  const l = pref.tersedia.find((x) => x.judul === judul) ?? pref.dipilih.find((x) => x.judul === judul);
  if (!l) throw new Error(`Lowongan "${judul}" tidak tersedia untuk mhs${n}`);
  await jalan(mhs(n), "PUT", `/api/berkas/${b}/preferensi`, { lowongan_ids: [l.id] });
  await jalan(AKUN.staf, "POST", `/api/matching/berkas/${b}/kandidat`, { lowongan_ids: [l.id] });
  const k = (await jalan(AKUN.pic, "GET", "/api/matching/kandidat")).kandidat.find((x) => x.lowongan_id === l.id && x.mahasiswa === `Mahasiswa Contoh ${n}`);
  if (!k) throw new Error(`Kandidat mhs${n} tidak muncul di PIC`);
  await jalan(AKUN.pic, "POST", `/api/kandidat/${k.id}/aksi`, { aksi: "terima" });
  console.log(`mhs${n}: diterima mitra di ${judul}`);
}

if ((await statusBerkas(1)) === "matching") await pilihLowongan(1, "Analis Data Junior");
if ((await statusBerkas(2)) === "matching") await pilihLowongan(2, "Pengembang Web");

// --- mhs1: CPL, penetapan penempatan, tiga tanda tangan LA
if ((await statusBerkas(1)) === "diterima_mitra") {
  const b = await idBerkas(1);
  await jalan(AKUN.kaprodiTI, "PUT", `/api/matching/berkas/${b}/catatan-cpl`, { sesuai: true });
  await jalan(AKUN.kepala, "POST", `/api/matching/berkas/${b}/penempatan`);
  const la = (await jalan(mhs(1), "GET", `/api/berkas/${b}/la`)).terbaru.id;
  await jalan(mhs(1), "POST", `/api/la/${la}/tandatangani`, { setuju_data_pribadi: true, setuju_lokasi: true });
  await jalan(AKUN.pic, "POST", `/api/la/${la}/tandatangani`, {});
  await jalan(AKUN.kaprodiTI, "POST", `/api/la/${la}/tandatangani`, {});
  console.log(`mhs1: LA lengkap (${await statusBerkas(1)})`);
}

// --- Gate Placement: berkas LA Lengkap menjadi Berjalan
if ((await statusBerkas(1)) === "la_lengkap") await gate("placement", periode);

console.log("Status akhir:", { mhs1: await statusBerkas(1), mhs2: await statusBerkas(2), mhs8: await statusBerkas(8) });
