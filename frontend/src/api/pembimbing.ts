import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type DaftarPembimbing = components["schemas"]["DaftarPembimbing"];
export type BodyPembimbing = components["schemas"]["BodyPembimbing"];

export type ParameterPembimbing = { daftar: DaftarPembimbing; halaman: number; ukuran: number; cari: string };

/** Berkas di prodi Kaprodi (tanpa atau sudah punya pembimbing) beserta dosen yang boleh dipilih. */
export function usePembimbing(p: ParameterPembimbing) {
  return useQuery({
    queryKey: ["pembimbing", p],
    queryFn: async () =>
      pastikan(await klien.GET("/api/pembimbing", { params: { query: { ...p, cari: p.cari || undefined } } })),
    placeholderData: keepPreviousData,
  });
}

/** Satu pintu untuk `tunjuk_pembimbing` dan `ganti_pembimbing`. */
export function useAksiPembimbing() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (body: BodyPembimbing) => pastikan(await klien.POST("/api/pembimbing", { body })),
    onSuccess: () =>
      Promise.all(
        ["pembimbing", "inbox", "berkas"].map((k) => klienKueri.invalidateQueries({ queryKey: [k] })),
      ),
  });
}
