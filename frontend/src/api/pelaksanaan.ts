import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { GalatPermintaan, pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type DetailLogbook = components["schemas"]["DetailLogbook"];
export type MingguLogbook = components["schemas"]["MingguLogbook"];
export type BodyLogbook = components["schemas"]["BodyLogbook"];
export type SlotLaporan = components["schemas"]["SlotLaporan"];

/** Daftar minggu logbook (diturunkan server dari penempatan aktif). */
export function useDaftarLogbook(berkasId: string | undefined) {
  return useQuery({
    queryKey: ["pelaksanaan", "logbook", berkasId],
    enabled: !!berkasId,
    queryFn: async () =>
      pastikan(await klien.GET("/api/pelaksanaan/berkas/{id}/logbook", { params: { path: { id: berkasId! } } })),
  });
}

export function useDetailLogbook(berkasId: string | undefined, minggu: string) {
  return useQuery({
    queryKey: ["pelaksanaan", "logbook", berkasId, minggu],
    enabled: !!berkasId,
    queryFn: async () =>
      pastikan(
        await klien.GET("/api/pelaksanaan/berkas/{id}/logbook/{minggu}", {
          params: { path: { id: berkasId!, minggu } },
        }),
      ),
  });
}

/** Menyimpan draf. `versi` dari detail terakhir; server menjawab 409 bila berubah dari perangkat lain. */
export function useSimpanLogbook(berkasId: string, minggu: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (body: BodyLogbook) =>
      pastikan(
        await klien.PUT("/api/pelaksanaan/berkas/{id}/logbook/{minggu}", {
          params: { path: { id: berkasId, minggu } },
          body,
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "logbook", berkasId] });
    },
  });
}

/** Mahasiswa hanya mengirim aksi `ajukan`; status tidak pernah dikirim dari klien. */
export function useAjukanLogbook(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (logbookId: string) =>
      pastikan(
        await klien.POST("/api/pelaksanaan/logbook/{id}/aksi", {
          params: { path: { id: logbookId } },
          body: { aksi: "ajukan" },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "logbook", berkasId] });
    },
  });
}

/** Bukti diunggah sebagai isi mentah (bukan JSON/multipart); server menentukan jenisnya dari isi. */
export function useUnggahBukti(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ logbookId, berkas }: { logbookId: string; berkas: File }) =>
      pastikan(
        await klien.POST("/api/pelaksanaan/logbook/{id}/bukti", {
          params: { path: { id: logbookId }, query: { nama: berkas.name } },
          body: berkas as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "logbook", berkasId] });
    },
  });
}

export function useHapusBukti(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async (buktiId: string) => {
      const { error, response } = await klien.DELETE("/api/pelaksanaan/bukti/{id}", { params: { path: { id: buktiId } } });
      if (!response.ok) throw new GalatPermintaan(response.status, error as { kode?: string; pesan?: string });
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "logbook", berkasId] });
    },
  });
}

/** Unduh bukti lewat tautan bertanda tangan 5 menit; server memeriksa cakupan. */
export function useUnduhBukti() {
  return useMutation({
    mutationFn: async (buktiId: string) => {
      const r = await klien.GET("/api/pelaksanaan/bukti/{id}/unduh", { params: { path: { id: buktiId } } });
      window.location.assign(pastikan(r).url);
    },
  });
}

export function useDaftarLaporan(berkasId: string | undefined) {
  return useQuery({
    queryKey: ["pelaksanaan", "laporan", berkasId],
    enabled: !!berkasId,
    queryFn: async () =>
      pastikan(await klien.GET("/api/pelaksanaan/berkas/{id}/laporan", { params: { path: { id: berkasId! } } })),
  });
}

/** Unggah adalah pengajuan laporan; unggah ulang hanya setelah laporan dikembalikan. */
export function useUnggahLaporan(berkasId: string) {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ jenis, nomor, berkas }: { jenis: string; nomor: number; berkas: File }) =>
      pastikan(
        await klien.POST("/api/pelaksanaan/berkas/{id}/laporan", {
          params: { path: { id: berkasId }, query: { jenis, nomor, nama: berkas.name } },
          body: berkas as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "laporan", berkasId] });
    },
  });
}

export function useUnduhLaporan() {
  return useMutation({
    mutationFn: async (laporanId: string) => {
      const r = await klien.GET("/api/pelaksanaan/laporan/{id}/unduh", { params: { path: { id: laporanId } } });
      window.location.assign(pastikan(r).url);
    },
  });
}

export type TugasPemeriksa = components["schemas"]["TugasPemeriksa"];

/** Antrean Mentor dan Dosen: logbook dan laporan yang menunggu mereka (diturunkan server saat dibaca). */
export function useAntrean(aktif: boolean) {
  return useQuery({
    queryKey: ["pelaksanaan", "antrean"],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/pelaksanaan/antrean")),
  });
}

export type AksiPemeriksaLogbook = "konfirmasi" | "validasi" | "kembalikan";
export type AksiPemeriksaLaporan = "periksa" | "terima" | "kembalikan";

/** Mentor mengonfirmasi atau Dosen memvalidasi; keduanya bisa mengembalikan dengan alasan. Server memutuskan sah atau tidaknya. */
export function useAksiLogbookPemeriksa() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, aksi, alasan }: { id: string; aksi: AksiPemeriksaLogbook; alasan?: string }) =>
      pastikan(
        await klien.POST("/api/pelaksanaan/logbook/{id}/aksi", {
          params: { path: { id } },
          body: { aksi, alasan: alasan ?? null },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan"] });
    },
  });
}

export function useAksiLaporanPemeriksa() {
  const klienKueri = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, aksi, alasan }: { id: string; aksi: AksiPemeriksaLaporan; alasan?: string }) =>
      pastikan(
        await klien.POST("/api/pelaksanaan/laporan/{id}/aksi", {
          params: { path: { id } },
          body: { aksi, alasan: alasan ?? null },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["pelaksanaan"] });
    },
  });
}
