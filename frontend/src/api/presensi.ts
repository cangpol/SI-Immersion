import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type DaftarPresensi = components["schemas"]["DaftarPresensi"];
export type PresensiDto = components["schemas"]["PresensiDto"];
export type IzinDto = components["schemas"]["IzinDto"];
export type HariIni = components["schemas"]["HariIni"];
export type SlotJadwal = components["schemas"]["SlotJadwal"];
export type JenisPresensi = components["schemas"]["JenisPresensi"];

/** Kalender kehadiran satu bulan (`YYYY-MM`, bawaannya bulan ini menurut server) dan keadaan absen hari ini. */
export function usePresensi(berkasId: string | undefined, bulan?: string) {
  return useQuery({
    queryKey: ["presensi", berkasId, bulan ?? "ini"],
    enabled: !!berkasId,
    queryFn: async () =>
      pastikan(
        await klien.GET("/api/presensi/berkas/{id}", {
          params: { path: { id: berkasId! }, query: { bulan } },
        }),
      ),
  });
}

/** Kode absen mitra untuk layar tempat magang; diminta ulang tepat setelah berganti, juga saat tab tidak aktif. */
export function useKodeAbsen() {
  return useQuery({
    queryKey: ["presensi", "kode"],
    queryFn: async () => pastikan(await klien.GET("/api/presensi/kode")),
    staleTime: 0,
    gcTime: 0,
    refetchInterval: (q) => (q.state.data ? q.state.data.sisa_detik * 1000 + 250 : false),
    refetchIntervalInBackground: true,
  });
}

async function segarkan(klienKueri: ReturnType<typeof useQueryClient>) {
  await Promise.all([
    klienKueri.invalidateQueries({ queryKey: ["presensi"] }),
    klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "antrean"] }),
  ]);
}

/**
 * Absen: foto mentah (dari kamera) dan koordinat. Tidak ada waktu atau tanggal yang dikirim; keduanya dari server.
 * Satu-satunya jalur absen, tidak ada unggah dari galeri.
 */
export function useAbsen(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (p: { jenis: JenisPresensi; latitude: number; longitude: number; akurasiM: number; foto: Blob; kode?: string }) =>
      pastikan(
        await klien.POST("/api/presensi/berkas/{id}/absen", {
          params: {
            path: { id: berkasId },
            query: { jenis: p.jenis, latitude: p.latitude, longitude: p.longitude, akurasi_m: p.akurasiM, kode: p.kode || undefined },
          },
          body: p.foto as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: () => segarkan(klienKueri),
  });
}

export type IsianIzinLokasi = components["schemas"]["BodyIzinLokasi"];

export function useIzinLokasi(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (body: IsianIzinLokasi) =>
      pastikan(await klien.POST("/api/presensi/berkas/{id}/izin-lokasi", { params: { path: { id: berkasId } }, body })),
    onSuccess: () => segarkan(klienKueri),
  });
}

/** Sakit atau Izin dengan bukti sebagai isi mentah; server menentukan jenis berkas dari isinya. */
export function useIzinBukti(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (p: { jenis: "sakit" | "izin"; tanggal: string; keterangan: string; bukti: File }) =>
      pastikan(
        await klien.POST("/api/presensi/berkas/{id}/izin-bukti", {
          params: { path: { id: berkasId }, query: { jenis: p.jenis, tanggal: p.tanggal, keterangan: p.keterangan } },
          body: p.bukti as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: () => segarkan(klienKueri),
  });
}

/** Mentor mengonfirmasi atau menolak absen di luar titik. Server memeriksa peran, status, dan cakupan. */
export function useAksiPresensi() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, aksi, alasan }: { id: string; aksi: "konfirmasi" | "tolak"; alasan?: string }) =>
      pastikan(await klien.POST("/api/presensi/{id}/aksi", { params: { path: { id } }, body: { aksi, alasan: alasan ?? null } })),
    onSuccess: () => segarkan(klienKueri),
  });
}

export function useAksiIzin() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, aksi, alasan }: { id: string; aksi: "setujui" | "tolak"; alasan?: string }) =>
      pastikan(await klien.POST("/api/presensi/izin/{id}/aksi", { params: { path: { id } }, body: { aksi, alasan: alasan ?? null } })),
    onSuccess: () => segarkan(klienKueri),
  });
}

/** Kehadiran tervalidasi per program; hanya Biro Immersion. */
export function useRingkasanPresensi() {
  return useQuery({
    queryKey: ["presensi", "ringkasan"],
    queryFn: async () => pastikan(await klien.GET("/api/presensi/ringkasan")),
  });
}

/** Tautan foto bertanda tangan 5 menit; hanya Mentor, Dosen, dan Biro. Tautan tidak disimpan di mana pun. */
export function useFotoPresensi() {
  return useMutation({
    mutationFn: async (id: string) => pastikan(await klien.GET("/api/presensi/{id}/foto", { params: { path: { id } } })),
  });
}

export function useBuktiIzin() {
  return useMutation({
    mutationFn: async (id: string) => pastikan(await klien.GET("/api/presensi/izin/{id}/bukti", { params: { path: { id } } })),
  });
}
