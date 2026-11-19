/**
 * Outcome (M9): survei mahasiswa, survei mitra, dan tracer study. Frontend hanya mengirim pertanyaan, jawaban, dan
 * aksi `buka`; jenis responden dan kelayakannya dihitung server.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type InstrumenDto = components["schemas"]["InstrumenDto"];
export type PertanyaanDto = components["schemas"]["PertanyaanDto"];
export type BodyPertanyaan = components["schemas"]["BodyPertanyaan"];
export type TugasSurvei = components["schemas"]["TugasSurvei"];
export type ButirJawaban = components["schemas"]["ButirJawaban"];

export const LABEL_JENIS: Record<string, string> = {
  mahasiswa: "Survei kepuasan mahasiswa",
  mitra: "Survei mitra",
  tracer: "Tracer study",
};

export function useInstrumen(periodeId: string | undefined, aktif: boolean) {
  return useQuery({
    queryKey: ["outcome", "instrumen", periodeId ?? "semua"],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/outcome/survei/instrumen", { params: { query: { periode_id: periodeId } } })),
  });
}

export function useTugasSurvei() {
  return useQuery({
    queryKey: ["outcome", "tugas"],
    queryFn: async () => pastikan(await klien.GET("/api/outcome/survei/tugas")),
  });
}

function useSegarkan() {
  const k = useQueryClient();
  return () => k.invalidateQueries({ queryKey: ["outcome"] });
}

export function useBuatInstrumen() {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: { periode_id: string; jenis: string; judul: string }) =>
      pastikan(await klien.POST("/api/outcome/survei/instrumen", { body })),
    onSuccess: segarkan,
  });
}

export function useTambahPertanyaan(instrumenId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: BodyPertanyaan) =>
      pastikan(await klien.POST("/api/outcome/survei/instrumen/{id}/pertanyaan", { params: { path: { id: instrumenId } }, body })),
    onSuccess: segarkan,
  });
}

export function useHapusPertanyaan() {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (id: string) => {
      const r = await klien.DELETE("/api/outcome/survei/pertanyaan/{id}", { params: { path: { id } } });
      // 204 tanpa isi: hanya galat yang dilempar.
      if (!r.response.ok) pastikan({ error: r.error, response: r.response });
    },
    onSuccess: segarkan,
  });
}

export function useBukaInstrumen() {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (id: string) =>
      pastikan(await klien.POST("/api/outcome/survei/instrumen/{id}/aksi", { params: { path: { id } }, body: { aksi: "buka" } })),
    onSuccess: segarkan,
  });
}

export function useKirimJawaban(instrumenId: string, berkasId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (jawaban: ButirJawaban[]) =>
      pastikan(
        await klien.POST("/api/outcome/survei/instrumen/{id}/berkas/{berkas_id}/jawaban", {
          params: { path: { id: instrumenId, berkas_id: berkasId } },
          body: { jawaban },
        }),
      ),
    onSuccess: segarkan,
  });
}

export type KetercapaianCpl = components["schemas"]["KetercapaianCpl"];
export type RekapSurvei = components["schemas"]["RekapSurvei"];
export type PeriodeDto = components["schemas"]["PeriodeDto"];

export function useKetercapaianCpl(periodeId: string | undefined, prodiId: string | undefined) {
  return useQuery({
    queryKey: ["outcome", "cpl", periodeId, prodiId ?? "semua"],
    enabled: !!periodeId,
    queryFn: async () =>
      pastikan(await klien.GET("/api/outcome/cpl", { params: { query: { periode_id: periodeId ?? "", prodi_id: prodiId || undefined } } })),
  });
}

export function useRekapSurvei(instrumenId: string, aktif: boolean) {
  return useQuery({
    queryKey: ["outcome", "rekap", instrumenId],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/outcome/survei/rekap", { params: { query: { instrumen_id: instrumenId } } })),
  });
}

/** Mengubah ambang CPL periode lewat endpoint periode yang sudah ada (nama dan tanggal dikirim ulang apa adanya). */
export function useUbahAmbangCpl(periode: PeriodeDto) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (ambang: number) =>
      pastikan(
        await klien.PUT("/api/periode/{id}", {
          params: { path: { id: periode.id } },
          body: { nama: periode.nama, tanggal_buka: periode.tanggal_buka, tanggal_tutup: periode.tanggal_tutup, ambang_cpl: ambang },
        }),
      ),
    onSuccess: async () => {
      await k.invalidateQueries({ queryKey: ["periode"] });
      await k.invalidateQueries({ queryKey: ["outcome"] });
    },
  });
}

export type EvaluasiDto = components["schemas"]["EvaluasiDto"];
export type TindakanDto = components["schemas"]["TindakanDto"];
export type BodyBuatTindakan = components["schemas"]["BodyBuatTindakan"];
export type IsiButir = components["schemas"]["IsiButir"];

export const LABEL_PENILAIAN: Record<number, string> = { 1: "Kurang", 2: "Cukup", 3: "Baik", 4: "Sangat baik" };

export function useEvaluasiPpepp(periodeId: string | undefined) {
  return useQuery({
    queryKey: ["outcome", "ppepp", periodeId],
    enabled: !!periodeId,
    queryFn: async () => pastikan(await klien.GET("/api/outcome/ppepp", { params: { query: { periode_id: periodeId ?? "" } } })),
  });
}

export function useSimpanPpepp(periodeId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (butir: IsiButir[]) => pastikan(await klien.PUT("/api/outcome/ppepp/{periode_id}", { params: { path: { periode_id: periodeId } }, body: { butir } })),
    onSuccess: segarkan,
  });
}

/** Frontend hanya mengirim aksi `tetapkan`; status baru dihitung server. */
export function useTetapkanPpepp(periodeId: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async () => pastikan(await klien.POST("/api/outcome/ppepp/{periode_id}/aksi", { params: { path: { periode_id: periodeId } }, body: { aksi: "tetapkan" } })),
    onSuccess: segarkan,
  });
}

export function useTindakan(periodeId: string | undefined, aktif: boolean) {
  return useQuery({
    queryKey: ["outcome", "tindakan", periodeId ?? "semua"],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/outcome/tindakan", { params: { query: { periode_id: periodeId } } })),
  });
}

export function useBuatTindakan() {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (body: BodyBuatTindakan) => pastikan(await klien.POST("/api/outcome/tindakan", { body })),
    onSuccess: segarkan,
  });
}

export function useAksiTindakan(id: string) {
  const segarkan = useSegarkan();
  return useMutation({
    mutationFn: async (b: { aksi: "mulai" | "selesaikan" | "tolak"; catatan?: string }) =>
      pastikan(await klien.POST("/api/outcome/tindakan/{id}/aksi", { params: { path: { id } }, body: b })),
    onSuccess: segarkan,
  });
}
