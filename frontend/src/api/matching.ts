import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type TahapMatching = components["schemas"]["TahapMatching"];

/** Preferensi lowongan berkas (maks. 3) dan, untuk pemilik, lowongan yang bisa dipilih. */
export function usePreferensi(berkasId: string) {
  return useQuery({
    queryKey: ["preferensi", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/berkas/{id}/preferensi", { params: { path: { id: berkasId } } })),
  });
}

/** Mengganti seluruh daftar preferensi sekaligus; urutan larik = urutan pilihan. */
export function useSimpanPreferensi(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (lowonganIds: string[]) =>
      pastikan(await klien.PUT("/api/berkas/{id}/preferensi", { params: { path: { id: berkasId } }, body: { lowongan_ids: lowonganIds } })),
    onSuccess: (data) => {
      klienKueri.setQueryData(["preferensi", berkasId], data);
      return klienKueri.invalidateQueries({ queryKey: ["matching"] });
    },
  });
}

/** Learning Agreement terbaru berkas beserta tanda tangan dan giliran. */
export function useLa(berkasId: string) {
  return useQuery({
    queryKey: ["la", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/berkas/{id}/la", { params: { path: { id: berkasId } } })),
  });
}

/** Menandatangani LA sesuai giliran. Server menentukan giliran dari status LA; klien tidak mengirim status. */
export function useTandatangani(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (p: { laId: string; setujuDataPribadi?: boolean }) =>
      pastikan(
        await klien.POST("/api/la/{id}/tandatangani", {
          params: { path: { id: p.laId } },
          body: p.setujuDataPribadi === undefined ? {} : { setuju_data_pribadi: p.setujuDataPribadi },
        }),
      ),
    onSuccess: async () => {
      await Promise.all(
        [["la", berkasId], ["berkas"], ["matching"], ["inbox"]].map((queryKey) => klienKueri.invalidateQueries({ queryKey })),
      );
    },
  });
}

export function useAntreanMatching(p: { tahap: TahapMatching; halaman: number; ukuran: number }) {
  return useQuery({
    queryKey: ["matching", "antrean", p],
    queryFn: async () =>
      pastikan(await klien.GET("/api/matching/berkas", { params: { query: { tahap: p.tahap, halaman: p.halaman, ukuran: p.ukuran } } })),
    placeholderData: keepPreviousData,
  });
}
