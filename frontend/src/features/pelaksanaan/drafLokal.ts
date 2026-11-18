/**
 * Draf logbook yang belum tersimpan ke server disimpan di perangkat ini (localStorage) supaya tidak hilang saat luring.
 * Isinya hanya teks isian dan versi dasar; tidak ada token, identitas, atau waktu dari klien. Semua akses dibungkus
 * try/catch: bila penyimpanan diblokir (jendela privat, data situs dibersihkan) halaman tetap berfungsi tanpanya.
 */
export type DrafLokal = {
  /** Versi server saat draf ini mulai disunting; kosong untuk minggu yang belum pernah disimpan. */
  versiDasar: number | null;
  /** Uraian per tanggal (TTTT-BB-HH). */
  kegiatan: Record<string, string>;
  cplId: string[];
  kendala: string;
  refleksi: string;
};

const awalan = "pelaksanaan:draf:";
const kunci = (berkasId: string, minggu: string) => `${awalan}${berkasId}:${minggu}`;

export function bacaDraf(berkasId: string, minggu: string): DrafLokal | null {
  try {
    const mentah = window.localStorage.getItem(kunci(berkasId, minggu));
    if (!mentah) return null;
    const d = JSON.parse(mentah) as Partial<DrafLokal>;
    if (typeof d !== "object" || d === null || typeof d.kegiatan !== "object" || !Array.isArray(d.cplId)) return null;
    return {
      versiDasar: typeof d.versiDasar === "number" ? d.versiDasar : null,
      kegiatan: d.kegiatan as Record<string, string>,
      cplId: d.cplId.filter((x): x is string => typeof x === "string"),
      kendala: typeof d.kendala === "string" ? d.kendala : "",
      refleksi: typeof d.refleksi === "string" ? d.refleksi : "",
    };
  } catch {
    return null;
  }
}

export function simpanDraf(berkasId: string, minggu: string, draf: DrafLokal): void {
  try {
    window.localStorage.setItem(kunci(berkasId, minggu), JSON.stringify(draf));
  } catch {
    /* penyimpanan penuh atau diblokir: abaikan, server tetap sumber kebenaran */
  }
}

export function hapusDraf(berkasId: string, minggu: string): void {
  try {
    window.localStorage.removeItem(kunci(berkasId, minggu));
  } catch {
    /* abaikan */
  }
}
