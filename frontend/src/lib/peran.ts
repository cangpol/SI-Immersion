import type { components } from "../api/schema";

export type Peran = components["schemas"]["Peran"];

/** Teks tampilan 16 peran (spesifikasi "Peran dan hak akses"). */
export const LABEL_PERAN: Record<Peran, string> = {
  mahasiswa: "Mahasiswa",
  dosen_pembimbing: "Dosen Pembimbing",
  kaprodi: "Kaprodi",
  dekan: "Dekan",
  pic_mitra: "PIC Mitra",
  mentor_mitra: "Mentor Mitra",
  staf_biro_immersion: "Staf Biro Layanan Immersion",
  kepala_biro_immersion: "Kepala Biro Layanan Immersion",
  biro_kerja_sama: "Biro Kerja Sama",
  wr_akademik: "WR Akademik",
  rektor: "Rektor",
  baa: "BAA",
  biro_keuangan: "Biro Keuangan",
  biro_kemahasiswaan: "Biro Kemahasiswaan",
  lpm: "LPM",
  biro_it: "Biro IT",
};

/** Nama dashboard per peran (spesifikasi "Dashboard dan laporan"); peran tanpa dashboard khusus tidak tercantum. */
export const DASHBOARD_PERAN: Partial<Record<Peran, string>> = {
  mahasiswa: "Berkas Saya",
  dosen_pembimbing: "Bimbingan",
  mentor_mitra: "Bimbingan",
  kaprodi: "Prodi",
  staf_biro_immersion: "Operasional",
  kepala_biro_immersion: "Operasional",
  pic_mitra: "Mitra",
  biro_kerja_sama: "Mitra",
  rektor: "Pimpinan",
  wr_akademik: "Pimpinan",
  dekan: "Pimpinan",
  lpm: "Mutu",
  biro_keuangan: "Keuangan",
};
