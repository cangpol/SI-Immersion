import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { GalatPermintaan, pastikan, type GalatApi } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type RingkasanPengguna = components["schemas"]["RingkasanPengguna"];
export type DetailPengguna = components["schemas"]["DetailPengguna"];
export type PeranTercatat = components["schemas"]["PeranTercatat"];
export type BodyBeriPeran = components["schemas"]["BodyBeriPeran"];
export type HasilImporPengguna = components["schemas"]["HasilImporPengguna"];
export type ModeImpor = components["schemas"]["ModeImpor"];

export type ParameterPengguna = { halaman: number; ukuran: number; cari: string; peran: components["schemas"]["Peran"] | "" };

export function useDaftarPengguna(p: ParameterPengguna) {
  return useQuery({
    queryKey: ["pengguna", "daftar", p],
    queryFn: async () =>
      pastikan(
        await klien.GET("/api/pengguna", {
          params: { query: { halaman: p.halaman, ukuran: p.ukuran, cari: p.cari || undefined, peran: p.peran || undefined } },
        }),
      ),
    placeholderData: keepPreviousData,
  });
}

export function usePilihanPengguna() {
  return useQuery({
    queryKey: ["pengguna", "pilihan"],
    queryFn: async () => pastikan(await klien.GET("/api/pengguna/pilihan")),
  });
}

export function useDetailPengguna(id: string) {
  return useQuery({
    queryKey: ["pengguna", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/pengguna/{id}", { params: { path: { id } } })),
  });
}

/** Aksi `beri_peran`. */
export function useBeriPeran(id: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (body: BodyBeriPeran) => {
      const r = await klien.POST("/api/pengguna/{id}/peran", { params: { path: { id } }, body });
      if (!r.response.ok) throw new GalatPermintaan(r.response.status, r.error as GalatApi | undefined);
    },
    onSuccess: () => klienKueri.invalidateQueries({ queryKey: ["pengguna"] }),
  });
}

/** Aksi `cabut_peran`. */
export function useCabutPeran() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, alasan }: { id: string; alasan: string }) => {
      const r = await klien.POST("/api/pengguna/peran/{id}/cabut", { params: { path: { id } }, body: { alasan } });
      if (!r.response.ok) throw new GalatPermintaan(r.response.status, r.error as GalatApi | undefined);
    },
    onSuccess: () => klienKueri.invalidateQueries({ queryKey: ["pengguna"] }),
  });
}

/** Berkas CSV dikirim apa adanya; server yang memeriksa penyandian dan isinya. */
export async function imporPengguna(berkas: File, mode: ModeImpor): Promise<HasilImporPengguna> {
  return pastikan(
    await klien.POST("/api/pengguna/impor", {
      params: { query: { mode } },
      body: berkas as unknown as string,
      bodySerializer: (b) => b,
      headers: { "Content-Type": "text/csv" },
    }),
  );
}
