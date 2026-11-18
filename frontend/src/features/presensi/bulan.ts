/** Perhitungan tanggal kalender kehadiran. Murni: tanggal "hari ini" selalu diberikan pemanggil (dari server). */

const NAMA_BULAN = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
export const NAMA_HARI = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
const NAMA_HARI_PENDEK = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];

const dua = (n: number) => String(n).padStart(2, "0");

/** `2026-11` digeser `n` bulan. */
export function geserBulan(bulan: string, n: number): string {
  const [t, b] = bulan.split("-").map(Number);
  const indeks = t! * 12 + (b! - 1) + n;
  return `${Math.floor(indeks / 12)}-${dua((indeks % 12) + 1)}`;
}

/** `November 2026`. */
export function namaBulan(bulan: string): string {
  const [t, b] = bulan.split("-").map(Number);
  return `${NAMA_BULAN[(b ?? 1) - 1] ?? "-"} ${t}`;
}

/** Semua tanggal (`TTTT-BB-HH`) dalam bulan itu. */
export function tanggalDalamBulan(bulan: string): string[] {
  const [t, b] = bulan.split("-").map(Number);
  const jumlah = new Date(Date.UTC(t!, b!, 0)).getUTCDate();
  return Array.from({ length: jumlah }, (_, i) => `${bulan}-${dua(i + 1)}`);
}

/** 1 = Senin sampai 7 = Minggu. */
export function nomorHariIso(tanggal: string): number {
  const [t, b, h] = tanggal.split("-").map(Number);
  const hari = new Date(Date.UTC(t!, b! - 1, h!)).getUTCDay();
  return hari === 0 ? 7 : hari;
}

/** `Sen, 17 Nov`. */
export function labelHari(tanggal: string): string {
  const [, b, h] = tanggal.split("-").map(Number);
  const bulanPendek = (NAMA_BULAN[(b ?? 1) - 1] ?? "").slice(0, 3);
  return `${NAMA_HARI_PENDEK[nomorHariIso(tanggal) - 1]}, ${h} ${bulanPendek}`;
}

/** Jam server `HH:MM` ditampilkan `HH.MM`. */
export function formatJam(jam: string): string {
  return jam.replace(":", ".");
}
