/**
 * Draf logbook yang belum tersimpan ke server disimpan di perangkat ini (localStorage) supaya tidak hilang saat luring.
 * Isinya teks isian, versi dasar, dan waktu simpan; tidak ada token atau identitas. Semua akses dibungkus try/catch:
 * bila penyimpanan diblokir (jendela privat, data situs dibersihkan) halaman tetap berfungsi tanpanya.
 *
 * Draf kedaluwarsa 7 hari sejak suntingan terakhir. Waktunya dari jam perangkat, dan HANYA dipakai untuk membuang draf
 * lokal: tidak pernah dikirim ke server (tanggal dan tenggat yang berlaku tetap dari server).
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

export const MASA_DRAF_MS = 7 * 24 * 60 * 60 * 1000;

/** `disimpanPada` hanya ada di penyimpanan; draf lama tanpa penanda ini belum bisa dinilai umurnya. */
type Tersimpan = Partial<DrafLokal> & { disimpanPada?: unknown };

const kedaluwarsa = (d: Tersimpan, sekarang: number) => typeof d.disimpanPada === "number" && sekarang - d.disimpanPada > MASA_DRAF_MS;

export function bacaDraf(berkasId: string, minggu: string): DrafLokal | null {
  try {
    const mentah = window.localStorage.getItem(kunci(berkasId, minggu));
    if (!mentah) return null;
    const d = JSON.parse(mentah) as Tersimpan;
    if (typeof d !== "object" || d === null || typeof d.kegiatan !== "object" || !Array.isArray(d.cplId)) return null;
    if (kedaluwarsa(d, Date.now())) {
      window.localStorage.removeItem(kunci(berkasId, minggu));
      return null;
    }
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
    window.localStorage.setItem(kunci(berkasId, minggu), JSON.stringify({ ...draf, disimpanPada: Date.now() }));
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

function daftarKunciDraf(): string[] {
  const hasil: string[] = [];
  for (let i = 0; i < window.localStorage.length; i++) {
    const k = window.localStorage.key(i);
    if (k?.startsWith(awalan)) hasil.push(k);
  }
  return hasil;
}

/**
 * Dipanggil saat aplikasi dibuka: membuang draf yang lebih dari 7 hari (juga minggu yang tidak pernah dibuka lagi) dan
 * isi yang rusak. Draf lama tanpa waktu simpan, atau dengan waktu di masa depan (jam perangkat dimundurkan), diberi
 * waktu sekarang sehingga hidup 7 hari lagi, bukan langsung hilang.
 */
export function bersihkanDrafKedaluwarsa(sekarang: number = Date.now()): void {
  try {
    for (const k of daftarKunciDraf()) {
      let d: Tersimpan | null = null;
      try {
        d = JSON.parse(window.localStorage.getItem(k) ?? "") as Tersimpan;
      } catch {
        /* isi rusak: dibuang di bawah */
      }
      if (typeof d !== "object" || d === null || kedaluwarsa(d, sekarang)) window.localStorage.removeItem(k);
      else if (typeof d.disimpanPada !== "number" || d.disimpanPada > sekarang) {
        window.localStorage.setItem(k, JSON.stringify({ ...d, disimpanPada: sekarang }));
      }
    }
  } catch {
    /* penyimpanan diblokir: tidak ada yang perlu dibersihkan */
  }
}

/**
 * Menghapus semua draf logbook di perangkat ini. Dipanggil saat keluar: perangkat bisa dipakai bergantian, dan isi draf
 * (kendala, refleksi, uraian kegiatan) tidak boleh tersisa untuk pengguna berikutnya. Hanya kunci milik modul ini yang dihapus.
 */
export function hapusSemuaDraf(): void {
  try {
    daftarKunciDraf().forEach((k) => window.localStorage.removeItem(k));
  } catch {
    /* penyimpanan diblokir: tidak ada yang perlu dihapus */
  }
}
