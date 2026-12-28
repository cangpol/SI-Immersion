import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components, paths } from "./schema";

export type TahapMatching = components["schemas"]["TahapMatching"];

export type LowonganBursa = components["schemas"]["LowonganBursa"];
export type UrutanBursa = components["schemas"]["UrutanBursa"];
type ParameterBursa = NonNullable<paths["/api/lowongan/bursa"]["get"]["parameters"]["query"]>;

/** Bursa lowongan untuk mahasiswa: hanya membaca; memilih lewat `useSimpanPreferensi`. */
export function useBursa(p: ParameterBursa, aktif = true) {
  return useQuery({
    queryKey: ["bursa", p],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/lowongan/bursa", { params: { query: p } })),
    placeholderData: keepPreviousData,
  });
}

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
    mutationFn: async (p: { laId: string; setujuDataPribadi?: boolean; setujuLokasi?: boolean }) =>
      pastikan(
        await klien.POST("/api/la/{id}/tandatangani", {
          params: { path: { id: p.laId } },
          body:
            p.setujuDataPribadi === undefined && p.setujuLokasi === undefined
              ? {}
              : { setuju_data_pribadi: p.setujuDataPribadi, setuju_lokasi: p.setujuLokasi },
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

/** Rekomendasi kecocokan lowongan untuk satu berkas Matching (Staf dan Kepala Biro). Hanya masukan. */
export function useRekomendasi(berkasId: string) {
  return useQuery({
    queryKey: ["matching", "rekomendasi", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/matching/berkas/{id}/rekomendasi", { params: { path: { id: berkasId } } })),
  });
}

/** Kandidat (shortlist) sebuah berkas beserta keputusan mitra (Staf dan Kepala Biro). */
export function useKandidatBerkas(berkasId: string) {
  return useQuery({
    queryKey: ["kandidat", "berkas", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/matching/berkas/{id}/kandidat", { params: { path: { id: berkasId } } })),
  });
}

export function useShortlist(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (lowonganIds: string[]) =>
      pastikan(await klien.POST("/api/matching/berkas/{id}/kandidat", { params: { path: { id: berkasId } }, body: { lowongan_ids: lowonganIds } })),
    onSuccess: (data) => {
      klienKueri.setQueryData(["kandidat", "berkas", berkasId], data);
      return klienKueri.invalidateQueries({ queryKey: ["matching"] });
    },
  });
}

/** Kandidat untuk lowongan mitra PIC; tanpa IPK, SKS, nilai, dan NIM. */
export function useKandidatMitra() {
  return useQuery({
    queryKey: ["kandidat", "mitra"],
    queryFn: async () => pastikan(await klien.GET("/api/matching/kandidat")),
  });
}

/** Keputusan PIC Mitra atas satu kandidat. `tolak` wajib beralasan (divalidasi server). */
export function useAksiKandidat() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (p: { id: string; aksi: "terima" | "tolak"; alasan?: string }) =>
      pastikan(await klien.POST("/api/kandidat/{id}/aksi", { params: { path: { id: p.id } }, body: { aksi: p.aksi, alasan: p.alasan ?? null } })),
    onSuccess: async () => {
      await Promise.all([["kandidat"], ["matching"], ["berkas"], ["inbox"]].map((queryKey) => klienKueri.invalidateQueries({ queryKey })));
    },
  });
}

/** Catatan kesesuaian CPL beserta lowongan yang diterima mitra (Kaprodi prodinya, Staf, Kepala). */
export function useCatatanCpl(berkasId: string) {
  return useQuery({
    queryKey: ["catatan-cpl", berkasId],
    queryFn: async () => pastikan(await klien.GET("/api/matching/berkas/{id}/catatan-cpl", { params: { path: { id: berkasId } } })),
  });
}

export function useSimpanCatatanCpl(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (p: { sesuai: boolean; catatan: string }) =>
      pastikan(
        await klien.PUT("/api/matching/berkas/{id}/catatan-cpl", {
          params: { path: { id: berkasId } },
          body: { sesuai: p.sesuai, catatan: p.catatan.trim() || null },
        }),
      ),
    onSuccess: async (data) => {
      klienKueri.setQueryData(["catatan-cpl", berkasId], data);
      await klienKueri.invalidateQueries({ queryKey: ["matching"] });
    },
  });
}

/** Penetapan penempatan oleh Kepala Biro. Syarat (catatan CPL, kuota, templat LA) diperiksa server. */
export function useTetapkanPenempatan(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async () => pastikan(await klien.POST("/api/matching/berkas/{id}/penempatan", { params: { path: { id: berkasId } } })),
    onSuccess: async () => {
      await Promise.all([["berkas"], ["la", berkasId], ["catatan-cpl", berkasId], ["matching"], ["inbox"]].map((queryKey) => klienKueri.invalidateQueries({ queryKey })));
    },
  });
}

/** Amandemen LA oleh Staf Biro: versi baru Draf; versi lama tetap berlaku sampai versi baru berlaku. */
export function useAmandemenLa(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (alasan: string) =>
      pastikan(await klien.POST("/api/berkas/{id}/la/amandemen", { params: { path: { id: berkasId } }, body: { alasan } })),
    onSuccess: async () => {
      await Promise.all([["la", berkasId], ["matching"]].map((queryKey) => klienKueri.invalidateQueries({ queryKey })));
    },
  });
}
