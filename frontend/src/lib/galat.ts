/** Pesan galat API berbentuk `{ kode, pesan }`; dipakai sebagai teks yang ditampilkan ke pengguna. */
export type GalatApi = { kode?: string; pesan?: string };

export class GalatPermintaan extends Error {
  readonly status: number;
  readonly kode?: string;
  constructor(status: number, galat?: GalatApi) {
    super(galat?.pesan ?? "Terjadi kesalahan. Muat ulang halaman, lalu coba lagi.");
    this.status = status;
    this.kode = galat?.kode;
  }
}

export function pesanGalat(e: unknown): string {
  if (e instanceof Error && e.message) return e.message;
  return "Terjadi kesalahan. Muat ulang halaman, lalu coba lagi.";
}
