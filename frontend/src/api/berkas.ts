import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type BarisBerkas = components["schemas"]["BarisBerkas"];
export type KelompokBerkas = components["schemas"]["KelompokBerkas"];

export type ParameterDaftarBerkas = { halaman: number; ukuran: number; cari: string; kelompok?: KelompokBerkas };

/** Berkas di dalam cakupan pengguna (disaring server). Dipakai menu Berkas, Pelaksanaan, dan Presensi. */
export function useDaftarBerkas(p: ParameterDaftarBerkas) {
  return useQuery({
    queryKey: ["berkas", "daftar", p],
    queryFn: async () => pastikan(await klien.GET("/api/berkas", { params: { query: { ...p, cari: p.cari || undefined } } })),
    placeholderData: keepPreviousData,
  });
}
