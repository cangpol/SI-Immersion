import { useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { useSaya } from "./kueri";
import { klien } from "./klien";

export function useSkema() {
  return useQuery({
    queryKey: ["skema"],
    queryFn: async () => pastikan(await klien.GET("/api/skema")),
    staleTime: Infinity,
  });
}

export function usePeriode() {
  return useQuery({
    queryKey: ["periode"],
    queryFn: async () => pastikan(await klien.GET("/api/periode")),
  });
}

/** `periodeId` kosong: semua program (dipakai untuk memilih aturan yang akan disalin). */
export function useProgram(periodeId?: string) {
  return useQuery({
    queryKey: ["program", periodeId ?? "semua"],
    queryFn: async () =>
      pastikan(await klien.GET("/api/program", { params: { query: { periode_id: periodeId } } })),
  });
}

export function useAturan(id: string) {
  return useQuery({
    queryKey: ["aturan", id],
    queryFn: async () => pastikan(await klien.GET("/api/aturan-skema/{id}", { params: { path: { id } } })),
  });
}

/** Peran yang mengelola Periode, Program, dan Aturan Skema. Hanya petunjuk tampilan; server memeriksa ulang. */
export function useBolehKelolaProgram(): boolean {
  const saya = useSaya().data;
  return !!saya?.peran.some((p) => p.peran === "staf_biro_immersion" || p.peran === "kepala_biro_immersion");
}
