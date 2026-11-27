import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { GalatPermintaan, pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type BodyUndangMentor = components["schemas"]["BodyUndangMentor"];
export type BodyAksiAkunMentor = components["schemas"]["BodyAksiAkunMentor"];
export type BodyMentorPenempatan = components["schemas"]["BodyMentorPenempatan"];
export type BodyTautkanMentor = components["schemas"]["BodyTautkanMentor"];

/** Tim Mentor sebuah mitra (hanya untuk PIC mitra itu; server memeriksa). */
export function useTimMentor(mitraId: string | undefined) {
  return useQuery({
    queryKey: ["mentor", mitraId],
    queryFn: async () => pastikan(await klien.GET("/api/mitra/{id}/mentor", { params: { path: { id: mitraId! } } })),
    enabled: !!mitraId,
  });
}

/** Setelah aksi Mentor, semua tampilan yang memuat Mentor disegarkan ("saya": PIC bisa merangkap Mentor). */
function useSegarkan() {
  const klienKueri = useQueryClient();
  return () => Promise.all(["mentor", "lowongan", "inbox", "saya"].map((k) => klienKueri.invalidateQueries({ queryKey: [k] })));
}

export function useUndangMentor(mitraId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: BodyUndangMentor) =>
      pastikan(await klien.POST("/api/mitra/{id}/mentor", { params: { path: { id: mitraId } }, body })),
    onSuccess: segarkan,
  });
}

export function useAksiAkunMentor(mitraId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async ({ mentorId, body }: { mentorId: string; body: BodyAksiAkunMentor }) =>
      pastikan(await klien.POST("/api/mitra/{id}/mentor/{mentor_id}/aksi", { params: { path: { id: mitraId, mentor_id: mentorId } }, body })),
    onSuccess: segarkan,
  });
}

/** Satu pintu untuk `tunjuk_mentor` dan `ganti_mentor`. */
export function useMentorPenempatan() {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: BodyMentorPenempatan) => pastikan(await klien.POST("/api/penempatan/mentor", { body })),
    onSuccess: segarkan,
  });
}

export function useTautkanMentor(lowonganId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: BodyTautkanMentor) => {
      const { error, response } = await klien.POST("/api/lowongan/{id}/mentor", { params: { path: { id: lowonganId } }, body });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: segarkan,
  });
}
