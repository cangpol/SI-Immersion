const BULAN = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];

/** Bagian tanggal dan jam dalam WIB (UTC+7), dihitung dari ISO 8601 milik server. */
function bagianWib(iso: string) {
  const tanggal = new Date(iso);
  if (Number.isNaN(tanggal.getTime())) return null;
  const wib = new Date(tanggal.getTime() + 7 * 3600_000);
  return {
    tahun: wib.getUTCFullYear(),
    bulan: wib.getUTCMonth(),
    hari: wib.getUTCDate(),
    jam: wib.getUTCHours(),
    menit: wib.getUTCMinutes(),
  };
}

/** `17 Nov 2026`. */
export function formatTanggal(iso: string): string {
  const b = bagianWib(iso);
  return b ? `${b.hari} ${BULAN[b.bulan]} ${b.tahun}` : "-";
}

/** `17 Nov 2026, 14.05 WIB` (24 jam). */
export function formatTanggalJam(iso: string): string {
  const b = bagianWib(iso);
  if (!b) return "-";
  const dua = (n: number) => String(n).padStart(2, "0");
  return `${b.hari} ${BULAN[b.bulan]} ${b.tahun}, ${dua(b.jam)}.${dua(b.menit)} WIB`;
}

/** "hari ini", "3 hari" ... sejak `iso` sampai `sekarang` (parameter agar mudah diuji). */
export function lamaMenunggu(iso: string, sekarang: Date = new Date()): string {
  const mulai = new Date(iso).getTime();
  if (Number.isNaN(mulai)) return "-";
  const hari = Math.floor((sekarang.getTime() - mulai) / 86_400_000);
  if (hari <= 0) return "hari ini";
  return `${hari} hari`;
}

/** Desimal koma: 3.75 menjadi `3,75`. */
export function formatDesimal(n: number, digit = 2): string {
  return n.toFixed(digit).replace(".", ",");
}

/** Rupiah utuh dengan titik ribuan: 2500000 menjadi `Rp2.500.000`. */
export function formatRupiah(n: number): string {
  return `Rp${String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ".")}`;
}

const JENIS_DOKUMEN: Record<string, string> = {
  cv: "CV",
  portofolio: "Portofolio",
  proposal_usaha: "Proposal usaha",
  proposal_riset: "Proposal riset",
  rencana_belajar: "Rencana belajar",
  transkrip: "Transkrip nilai",
};

/** `proposal_usaha` menjadi `Proposal usaha`. */
export function labelJenisDokumen(jenis: string): string {
  const dikenal = JENIS_DOKUMEN[jenis];
  if (dikenal) return dikenal;
  const teks = jenis.replaceAll("_", " ");
  return teks.charAt(0).toUpperCase() + teks.slice(1);
}

/** `1,2 MB`, `340 KB`. */
export function formatUkuran(byte: number): string {
  if (byte >= 1024 * 1024) return `${formatDesimal(byte / 1024 / 1024, 1)} MB`;
  return `${Math.max(1, Math.round(byte / 1024))} KB`;
}
