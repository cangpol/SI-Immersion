import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import { useSaya } from "./kueri";

export function useDaftarLowongan(p: { halaman: number; ukuran: number; status: string }) {
  return useQuery({
    queryKey: ["lowongan", "daftar", p],
    queryFn: async () =>
      pastikan(await klien.GET("/api/lowongan", { params: { query: { halaman: p.halaman, ukuran: p.ukuran, status: p.status || undefined } } })),
    placeholderData: keepPreviousData,
  });
}

export function useLowongan(id: string) {
  return useQuery({
    queryKey: ["lowongan", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/lowongan/{id}", { params: { path: { id } } })),
  });
}

export function useProgramUntukLowongan(aktif: boolean) {
  return useQuery({
    queryKey: ["lowongan", "program-tersedia"],
    queryFn: async () => pastikan(await klien.GET("/api/lowongan/program-tersedia")),
    enabled: aktif,
  });
}

/** Mitra tempat pengguna menjadi PIC (satu saja; bila ada beberapa, yang pertama). Hanya petunjuk tampilan. */
export function useMitraPic(): string | undefined {
  const saya = useSaya().data;
  for (const p of saya?.peran ?? []) {
    if (p.peran === "pic_mitra" && p.cakupan.jenis === "mitra") return p.cakupan.nilai;
  }
  return undefined;
}
