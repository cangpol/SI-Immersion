/**
 * Akses kamera dan lokasi perangkat untuk absen. Kamera hanya dibuka saat dialog absen terbuka dan lokasi hanya
 * diminta sekali saat foto diambil (tidak dilacak terus-menerus; UU 27/2022). Tidak ada jalur unggah dari galeri.
 */

export const SISI_MAKS_PX = 1280;
export const KUALITAS_JPEG = 0.7;

/** Ukuran foto setelah sisi terpanjangnya dibatasi `maks`, dengan perbandingan tetap. Tidak pernah memperbesar. */
export function ukuranKompres(lebar: number, tinggi: number, maks: number = SISI_MAKS_PX): { lebar: number; tinggi: number } {
  const terpanjang = Math.max(lebar, tinggi);
  if (terpanjang <= maks || terpanjang <= 0) return { lebar: Math.max(1, Math.round(lebar)), tinggi: Math.max(1, Math.round(tinggi)) };
  const skala = maks / terpanjang;
  return { lebar: Math.max(1, Math.round(lebar * skala)), tinggi: Math.max(1, Math.round(tinggi * skala)) };
}

/** Membuka kamera depan. Memanggil ini hanya dari dialog absen; pemanggil wajib menghentikan trek saat selesai. */
export async function bukaKameraDepan(): Promise<MediaStream> {
  if (!navigator.mediaDevices?.getUserMedia) throw new GalatPerangkat("kamera_tidak_didukung");
  try {
    return await navigator.mediaDevices.getUserMedia({ video: { facingMode: "user" }, audio: false });
  } catch (e) {
    const nama = e instanceof DOMException ? e.name : "";
    if (nama === "NotAllowedError" || nama === "SecurityError") throw new GalatPerangkat("kamera_ditolak");
    if (nama === "NotFoundError" || nama === "OverconstrainedError") throw new GalatPerangkat("kamera_tidak_ada");
    throw new GalatPerangkat("kamera_gagal");
  }
}

export function hentikanKamera(aliran: MediaStream | null | undefined) {
  aliran?.getTracks().forEach((t) => t.stop());
}

/** Mengambil satu bingkai dari video, mengecilkannya, dan mengompresnya ke JPEG. */
export async function ambilFoto(video: HTMLVideoElement): Promise<Blob> {
  const { lebar, tinggi } = ukuranKompres(video.videoWidth, video.videoHeight);
  const kanvas = document.createElement("canvas");
  kanvas.width = lebar;
  kanvas.height = tinggi;
  const konteks = kanvas.getContext("2d");
  if (!konteks) throw new GalatPerangkat("foto_gagal");
  konteks.drawImage(video, 0, 0, lebar, tinggi);
  const blob = await new Promise<Blob | null>((selesai) => kanvas.toBlob(selesai, "image/jpeg", KUALITAS_JPEG));
  if (!blob) throw new GalatPerangkat("foto_gagal");
  return blob;
}

export type PosisiPerangkat = { latitude: number; longitude: number; akurasiM: number };

/** Posisi saat ini, satu kali, akurasi tinggi. Tidak memakai posisi lama (`maximumAge: 0`). */
export function ambilPosisi(): Promise<PosisiPerangkat> {
  return new Promise((selesai, gagal) => {
    if (!navigator.geolocation) return gagal(new GalatPerangkat("lokasi_tidak_didukung"));
    navigator.geolocation.getCurrentPosition(
      (p) => selesai({ latitude: p.coords.latitude, longitude: p.coords.longitude, akurasiM: p.coords.accuracy }),
      (e) => gagal(new GalatPerangkat(e.code === 1 ? "lokasi_ditolak" : e.code === 3 ? "lokasi_habis_waktu" : "lokasi_gagal")),
      { enableHighAccuracy: true, timeout: 20_000, maximumAge: 0 },
    );
  });
}

export type KodeGalatPerangkat =
  | "kamera_tidak_didukung"
  | "kamera_ditolak"
  | "kamera_tidak_ada"
  | "kamera_gagal"
  | "foto_gagal"
  | "lokasi_tidak_didukung"
  | "lokasi_ditolak"
  | "lokasi_habis_waktu"
  | "lokasi_gagal";

export class GalatPerangkat extends Error {
  constructor(public readonly kode: KodeGalatPerangkat) {
    super(kode);
  }
}

const PESAN: Record<KodeGalatPerangkat, string> = {
  kamera_tidak_didukung: "Peramban ini tidak bisa membuka kamera. Buka portal di Chrome, Edge, atau Safari terbaru lewat alamat HTTPS, lalu coba lagi.",
  kamera_ditolak: "Akses kamera ditolak. Ketuk ikon gembok di bilah alamat, izinkan Kamera untuk situs ini, lalu tekan Coba lagi.",
  kamera_tidak_ada: "Kamera depan tidak ditemukan. Pastikan perangkat Anda punya kamera dan tidak sedang dipakai aplikasi lain, lalu tekan Coba lagi.",
  kamera_gagal: "Kamera tidak bisa dibuka. Tutup aplikasi lain yang memakai kamera, lalu tekan Coba lagi.",
  foto_gagal: "Foto gagal diambil. Tekan Ambil foto sekali lagi.",
  lokasi_tidak_didukung: "Peramban ini tidak bisa membaca lokasi. Buka portal di Chrome, Edge, atau Safari terbaru, lalu coba lagi.",
  lokasi_ditolak: "Akses lokasi ditolak. Ketuk ikon gembok di bilah alamat, izinkan Lokasi untuk situs ini, nyalakan GPS, lalu ambil foto lagi.",
  lokasi_habis_waktu: "Lokasi belum terbaca. Nyalakan GPS dan pindah ke tempat terbuka atau dekat jendela, lalu ambil foto lagi.",
  lokasi_gagal: "Lokasi tidak bisa dibaca. Nyalakan GPS, lalu ambil foto lagi.",
};

export function pesanGalatPerangkat(e: unknown): string {
  return e instanceof GalatPerangkat ? PESAN[e.kode] : "Terjadi gangguan pada perangkat. Muat ulang halaman lalu coba lagi.";
}
