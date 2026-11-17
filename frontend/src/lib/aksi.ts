import type { components } from "../api/schema";

export type Aksi = components["schemas"]["Aksi"];

const LABEL: Record<Aksi, string> = {
  ajukan: "Ajukan",
  verifikasi: "Verifikasi",
  kembalikan: "Kembalikan untuk revisi",
  setujui_eligibilitas: "Setujui eligibilitas",
  tolak: "Tolak",
  tetapkan_gate: "Tetapkan gate",
  coret_gate: "Coret dari gate",
  terima_kandidat: "Terima kandidat",
  tetapkan_penempatan: "Tetapkan penempatan",
  tandatangani_la: "Tandatangani LA",
  buka_intervensi: "Buka intervensi",
  tutup_intervensi: "Tutup intervensi",
  selesaikan: "Selesaikan pelaksanaan",
  rekognisi: "Rekognisi",
  tutup: "Tutup berkas",
  pindah_tempat: "Pindah tempat",
  mundur: "Mundur",
  batalkan: "Batalkan",
  kedaluwarsa: "Tandai kedaluwarsa",
};

/** Aksi yang tidak mudah dibalik: tombol konfirmasinya merah. */
const BAHAYA = new Set<string>(["tolak", "batalkan", "mundur", "coret_gate"]);

export function labelAksi(aksi: string): string {
  return (LABEL as Record<string, string>)[aksi] ?? aksi.replaceAll("_", " ");
}

export function aksiBerbahaya(aksi: string): boolean {
  return BAHAYA.has(aksi);
}

/** Aksi yang menjadi "tugas" (mundur, batalkan, kedaluwarsa adalah jalan keluar, bukan langkah berikutnya). */
export const BUKAN_TUGAS = new Set<string>(["mundur", "batalkan", "kedaluwarsa"]);

/** Aksi yang mengembalikan atau menolak: tidak pernah menjadi tombol utama (langkah maju yang menjadi utama). */
export function aksiUtama(aksi: string): boolean {
  return !BAHAYA.has(aksi) && aksi !== "kembalikan";
}
