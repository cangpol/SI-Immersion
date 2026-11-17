import { keepPreviousData, queryOptions, useQuery } from "@tanstack/react-query";
import { klien } from "./klien";
import { GalatPermintaan } from "../lib/galat";

/** Profil pengguna yang sedang masuk; `null` bila belum masuk (401). */
export const kueriSaya = queryOptions({
  queryKey: ["saya"],
  queryFn: async () => {
    const { data, error, response } = await klien.GET("/api/saya");
    if (response.status === 401) return null;
    if (!data) throw new GalatPermintaan(response.status, error);
    return data;
  },
  staleTime: 60_000,
  retry: false,
});

export function useSaya() {
  return useQuery(kueriSaya);
}

export type ParameterInbox = { halaman: number; ukuran: number; cari: string };

export function useInbox(p: ParameterInbox) {
  return useQuery({
    queryKey: ["inbox", p],
    queryFn: async () => {
      const { data, error, response } = await klien.GET("/api/inbox", {
        params: { query: { halaman: p.halaman, ukuran: p.ukuran, cari: p.cari || undefined } },
      });
      if (!data) throw new GalatPermintaan(response.status, error);
      return data;
    },
    placeholderData: keepPreviousData,
  });
}
