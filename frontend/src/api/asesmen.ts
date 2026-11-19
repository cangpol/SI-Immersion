/**
 * Asesmen dan rekognisi (M8): penilaian per semester, rekognisi 40 SKS (posting BAA ke SIAKAD), dan Koreksi Nilai.
 * Frontend hanya mengirim AKSI dan isian; status, nilai berbobot, huruf, dan dampak koreksi dihitung server.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type BerkasAsesmen = components["schemas"]["BerkasAsesmen"];
export type DetailPenilaian = components["schemas"]["DetailPenilaian"];
export type SemesterPenilaian = components["schemas"]["SemesterPenilaian"];
export type KomponenNilai = components["schemas"]["KomponenNilai"];
export type RingkasanPenilaian = components["schemas"]["RingkasanPenilaian"];
export type DetailRekognisi = components["schemas"]["DetailRekognisi"];
export type RingkasanRekognisi = components["schemas"]["RingkasanRekognisi"];
export type KoreksiDto = components["schemas"]["KoreksiDto"];
export type RingkasanKoreksi = components["schemas"]["RingkasanKoreksi"];
export type UsulSkor = components["schemas"]["UsulSkor"];

async function segarkan(k: ReturnType<typeof useQueryClient>) {
  await k.invalidateQueries({ queryKey: ["asesmen"] });
  // Notifikasi dan tugas Beranda ikut berubah saat nilai ditetapkan atau diposting.
  await k.invalidateQueries({ queryKey: ["inbox"] });
}

export function useBerkasAsesmen() {
  return useQuery({
    queryKey: ["asesmen", "berkas"],
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/berkas")),
  });
}

export function usePenilaian(berkasId: string) {
  return useQuery({
    queryKey: ["asesmen", "penilaian", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/berkas/{id}/penilaian", { params: { path: { id: berkasId } } })),
  });
}

export function useDaftarPenilaian(status: string | undefined, aktif = true) {
  return useQuery({
    queryKey: ["asesmen", "penilaian-daftar", status ?? "semua"],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/penilaian", { params: { query: { status } } })),
  });
}

export function useIsiNilai(berkasId: string, semester: number) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { komponen: string; skor: number; catatan?: string }) =>
      pastikan(
        await klien.POST("/api/asesmen/berkas/{id}/penilaian/{semester}/nilai", {
          params: { path: { id: berkasId, semester } },
          body: { komponen: body.komponen, skor: body.skor, catatan: body.catatan ?? null },
        }),
      ),
    onSuccess: () => segarkan(k),
  });
}

export function useTetapkanNilai() {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (penilaianId: string) =>
      pastikan(await klien.POST("/api/asesmen/penilaian/{id}/aksi", { params: { path: { id: penilaianId } }, body: { aksi: "tetapkan" } })),
    onSuccess: () => segarkan(k),
  });
}

export function useRekognisi(berkasId: string) {
  return useQuery({
    queryKey: ["asesmen", "rekognisi", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/berkas/{id}/rekognisi", { params: { path: { id: berkasId } } })),
  });
}

export function useDaftarRekognisi(tampil: "menunggu" | "terposting", aktif = true) {
  return useQuery({
    queryKey: ["asesmen", "rekognisi-daftar", tampil],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/rekognisi", { params: { query: { tampil } } })),
  });
}

export function usePostingRekognisi(berkasId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async () =>
      pastikan(await klien.POST("/api/asesmen/berkas/{id}/rekognisi/posting", { params: { path: { id: berkasId } } })),
    onSuccess: () => segarkan(k),
  });
}

export function useDaftarKoreksi(status: string | undefined, aktif = true) {
  return useQuery({
    queryKey: ["asesmen", "koreksi-daftar", status ?? "semua"],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/koreksi", { params: { query: { status } } })),
  });
}

export function useKoreksi(id: string) {
  return useQuery({
    queryKey: ["asesmen", "koreksi", id],
    queryFn: async () => pastikan(await klien.GET("/api/asesmen/koreksi/{id}", { params: { path: { id } } })),
  });
}

export function useAjukanKoreksi(berkasId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { alasan: string; perubahan: UsulSkor[] }) =>
      pastikan(await klien.POST("/api/asesmen/berkas/{id}/koreksi", { params: { path: { id: berkasId } }, body })),
    onSuccess: () => segarkan(k),
  });
}

export function useAksiKoreksi(id: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { aksi: "setujui" | "tolak"; catatan?: string }) =>
      pastikan(
        await klien.POST("/api/asesmen/koreksi/{id}/aksi", {
          params: { path: { id } },
          body: { aksi: body.aksi, catatan: body.catatan ?? null },
        }),
      ),
    onSuccess: () => segarkan(k),
  });
}
