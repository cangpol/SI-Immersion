import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type JenisGate = components["schemas"]["JenisGate"];
export type AksiPaket = components["schemas"]["AksiPaket"];
export type BerkasCoret = components["schemas"]["BerkasCoret"];
export type DetailPaket = components["schemas"]["DetailPaket"];
export type RingkasanPaket = components["schemas"]["RingkasanPaket"];

/** Daftar paket gate, terbaru lebih dulu. Hanya Biro, Dekan, WR Akademik, dan Rektor (server memeriksa). */
export function useDaftarPaket() {
  return useQuery({
    queryKey: ["gate", "paket"],
    queryFn: async () => pastikan(await klien.GET("/api/gate/paket", { params: { query: {} } })),
  });
}

export function useDetailPaket(id: string) {
  return useQuery({
    queryKey: ["gate", "paket", id],
    queryFn: async () => pastikan(await klien.GET("/api/gate/paket/{id}", { params: { path: { id } } })),
  });
}

function segarkan(klienKueri: ReturnType<typeof useQueryClient>) {
  return Promise.all([klienKueri.invalidateQueries({ queryKey: ["gate"] }), klienKueri.invalidateQueries({ queryKey: ["berkas"] })]);
}

/** Biro menyusun paket: server menghitung berkas yang layak; klien hanya memilih jenis gate dan periode. */
export function useSusunPaket() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (b: { jenis: JenisGate; periodeId: string; susulan: boolean }) =>
      pastikan(await klien.POST("/api/gate/paket", { body: { jenis: b.jenis, periode_id: b.periodeId, susulan: b.susulan } })),
    onSuccess: () => klienKueri.invalidateQueries({ queryKey: ["gate", "paket"] }),
  });
}

/** Satu pintu aksi paket. Klien mengirim aksi (bukan status); server memeriksa peran, urutan, dan penetap. */
export function useAksiPaket(id: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (b: { aksi: AksiPaket; alasan?: string; coret?: BerkasCoret[] }) =>
      pastikan(
        await klien.POST("/api/gate/paket/{id}/aksi", {
          params: { path: { id } },
          body: { aksi: b.aksi, alasan: b.alasan, coret: b.coret },
        }),
      ),
    onSuccess: () => segarkan(klienKueri),
  });
}

/** Dekan memberi catatan (bukan persetujuan). */
export function useCatatanDekan(id: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (isi: string) =>
      pastikan(await klien.POST("/api/gate/paket/{id}/catatan", { params: { path: { id } }, body: { isi } })),
    onSuccess: () => klienKueri.invalidateQueries({ queryKey: ["gate"] }),
  });
}

export function useKonfigurasiGate() {
  return useQuery({
    queryKey: ["gate", "konfigurasi"],
    queryFn: async () => pastikan(await klien.GET("/api/gate/konfigurasi")),
  });
}

/** Hanya Rektor. Berlaku untuk paket yang diajukan sesudahnya. */
export function useUbahKonfigurasiGate() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (b: { jenis: JenisGate; peran: "rektor" | "wr_akademik" }) =>
      pastikan(await klien.PUT("/api/gate/konfigurasi/{jenis}", { params: { path: { jenis: b.jenis } }, body: { peran_penetap: b.peran } })),
    onSuccess: (data) => {
      klienKueri.setQueryData(["gate", "konfigurasi"], data);
    },
  });
}

/** Alamat unduhan SK (PDF). Memakai cookie sesi yang sama; server memeriksa peran dan status paket. */
export function alamatSk(id: string): string {
  return `/api/gate/paket/${id}/sk.pdf`;
}
