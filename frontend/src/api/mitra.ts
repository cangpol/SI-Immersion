import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import { useSaya } from "./kueri";

export function useDaftarMitra(p: { halaman: number; ukuran: number; cari: string }) {
  return useQuery({
    queryKey: ["mitra", "daftar", p],
    queryFn: async () =>
      pastikan(await klien.GET("/api/mitra", { params: { query: { halaman: p.halaman, ukuran: p.ukuran, cari: p.cari || undefined } } })),
    placeholderData: keepPreviousData,
  });
}

export function useMitra(id: string) {
  return useQuery({
    queryKey: ["mitra", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/mitra/{id}", { params: { path: { id } } })),
  });
}

export function usePksAkanBerakhir() {
  return useQuery({
    queryKey: ["mitra", "pks-akan-berakhir"],
    queryFn: async () => pastikan(await klien.GET("/api/pks/akan-berakhir")),
  });
}

/** Peran Biro Kerja Sama. Hanya petunjuk tampilan; server memeriksa ulang. */
export function useAdalahBks(): boolean {
  const saya = useSaya().data;
  return !!saya?.peran.some((p) => p.peran === "biro_kerja_sama");
}

/** Boleh melihat peringatan PKS (BKS atau PIC Mitra). */
export function useLihatPeringatanPks(): boolean {
  const saya = useSaya().data;
  return !!saya?.peran.some((p) => p.peran === "biro_kerja_sama" || p.peran === "pic_mitra");
}
