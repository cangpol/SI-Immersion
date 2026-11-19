/**
 * Laporan dan dashboard (M12): hanya membaca. Semua angka dihitung server dari data operasional dan sudah disaring
 * cakupan peran; frontend tidak menghitung ulang apa pun.
 */
import { useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type IndikatorPeriode = components["schemas"]["IndikatorPeriode"];
export type Rasio = components["schemas"]["Rasio"];

export function useIndikatorPeriode(periodeId: string | undefined) {
  return useQuery({
    queryKey: ["laporan", "indikator", periodeId],
    enabled: !!periodeId,
    queryFn: async () => pastikan(await klien.GET("/api/laporan/indikator", { params: { query: { periode_id: periodeId ?? "" } } })),
  });
}
