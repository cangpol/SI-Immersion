/**
 * Monitoring dan intervensi (M7): kasus, kunjungan dan berita acara, progress report Mentor, peringatan dini, ambang per
 * periode, dan nomor WhatsApp. Frontend hanya mengirim AKSI; status, tingkat, dan penanggung jawab ditentukan server.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type KasusDto = components["schemas"]["KasusDto"];
export type DetailKasus = components["schemas"]["DetailKasus"];
export type AksiKasus = components["schemas"]["AksiKasus"];
export type JenisKasus = components["schemas"]["JenisKasus"];
export type Orang = components["schemas"]["Orang"];
export type BodyAksiKasus = components["schemas"]["BodyAksiKasus"];
export type KunjunganDto = components["schemas"]["KunjunganDto"];
export type CalonPetugas = components["schemas"]["CalonPetugas"];
export type BodyJadwalkan = components["schemas"]["BodyJadwalkan"];
export type ProgressReportDto = components["schemas"]["ProgressReportDto"];
export type DaftarProgressReport = components["schemas"]["DaftarProgressReport"];
export type PeringatanDto = components["schemas"]["PeringatanDto"];
export type AmbangDto = components["schemas"]["AmbangDto"];

async function segarkan(k: ReturnType<typeof useQueryClient>, ...kunci: string[]) {
  await Promise.all(kunci.map((x) => k.invalidateQueries({ queryKey: ["monitoring", x] })));
  // Antrean Mentor dan Dosen memuat tugas progress report; Beranda memuat tugas berkas.
  await k.invalidateQueries({ queryKey: ["pelaksanaan", "antrean"] });
}

// ----------------------------------------------------------------------------------------------- kasus

export function useDaftarKasus(status?: string) {
  return useQuery({
    queryKey: ["monitoring", "kasus", "daftar", status ?? "aktif"],
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/kasus", { params: { query: { status } } })),
  });
}

export function useKasus(id: string) {
  return useQuery({
    queryKey: ["monitoring", "kasus", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/kasus/{id}", { params: { path: { id } } })),
  });
}

/** Calon penanggung jawab menurut RACI untuk sebuah jenis; hanya Staf Biro. */
export function useCalonPenanggungJawab(kasusId: string, jenis: JenisKasus, aktif: boolean) {
  return useQuery({
    queryKey: ["monitoring", "kasus", "calon", kasusId, jenis],
    enabled: aktif,
    queryFn: async () =>
      pastikan(
        await klien.GET("/api/monitoring/kasus/{id}/calon-penanggung-jawab", {
          params: { path: { id: kasusId }, query: { jenis } },
        }),
      ),
  });
}

export function useBukaKasus(berkasId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { jenis: JenisKasus; judul: string; uraian: string }) =>
      pastikan(await klien.POST("/api/monitoring/berkas/{id}/kasus", { params: { path: { id: berkasId } }, body })),
    onSuccess: () => segarkan(k, "kasus"),
  });
}

export function useAksiKasus(id: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: BodyAksiKasus) =>
      pastikan(await klien.POST("/api/monitoring/kasus/{id}/aksi", { params: { path: { id } }, body })),
    onSuccess: () => Promise.all([segarkan(k, "kasus", "peringatan"), k.invalidateQueries({ queryKey: ["inbox"] })]),
  });
}

// ------------------------------------------------------------------------------------------- kunjungan

export function useDaftarKunjungan(status?: string) {
  return useQuery({
    queryKey: ["monitoring", "kunjungan", "daftar", status ?? "semua"],
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/kunjungan", { params: { query: { status } } })),
  });
}

export function useKunjungan(id: string) {
  return useQuery({
    queryKey: ["monitoring", "kunjungan", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/kunjungan/{id}", { params: { path: { id } } })),
  });
}

export function useCalonPetugas(berkasId: string | undefined, aktif: boolean) {
  return useQuery({
    queryKey: ["monitoring", "kunjungan", "calon-petugas", berkasId ?? "mitra"],
    enabled: aktif,
    queryFn: async () =>
      pastikan(await klien.GET("/api/monitoring/kunjungan/calon-petugas", { params: { query: { berkas_id: berkasId } } })),
  });
}

export function useJadwalkanKunjungan() {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: BodyJadwalkan) => pastikan(await klien.POST("/api/monitoring/kunjungan", { body })),
    onSuccess: () => segarkan(k, "kunjungan"),
  });
}

export function useAksiKunjungan(id: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { aksi: "selesaikan" | "batalkan"; ringkasan?: string; temuan?: string; alasan?: string }) =>
      pastikan(
        await klien.POST("/api/monitoring/kunjungan/{id}/aksi", {
          params: { path: { id } },
          body: { aksi: body.aksi, ringkasan: body.ringkasan ?? null, temuan: body.temuan ?? null, alasan: body.alasan ?? null },
        }),
      ),
    onSuccess: () => segarkan(k, "kunjungan"),
  });
}

/** Lampiran berita acara sebagai isi mentah (PDF, PNG, atau JPEG, maksimal 5 MB); jenisnya dinilai server dari isinya. */
export function useUnggahLampiran(id: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (berkas: File) =>
      pastikan(
        await klien.POST("/api/monitoring/kunjungan/{id}/lampiran", {
          params: { path: { id }, query: { nama: berkas.name } },
          body: berkas as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: () => segarkan(k, "kunjungan"),
  });
}

/** Tautan unduh bertanda tangan 5 menit; tidak disimpan di mana pun. */
export function useUnduhLampiran() {
  return useMutation({
    mutationFn: async (id: string) =>
      pastikan(await klien.GET("/api/monitoring/kunjungan/{id}/lampiran", { params: { path: { id } } })),
  });
}

// ------------------------------------------------------------------------------------ progress report

export function useProgressReport(berkasId: string) {
  return useQuery({
    queryKey: ["monitoring", "progress", berkasId],
    queryFn: async () =>
      pastikan(await klien.GET("/api/monitoring/berkas/{id}/progress-report", { params: { path: { id: berkasId } } })),
  });
}

export function useIsiProgressReport(berkasId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { bulan: string; nilai_formatif: number; ringkasan: string; catatan?: string }) =>
      pastikan(
        await klien.POST("/api/monitoring/berkas/{id}/progress-report", {
          params: { path: { id: berkasId } },
          body: { ...body, catatan: body.catatan?.trim() ? body.catatan.trim() : null },
        }),
      ),
    onSuccess: () => Promise.all([segarkan(k, "progress", "peringatan")]),
  });
}

// --------------------------------------------------------------------------------------- peringatan

export function usePeringatan() {
  return useQuery({
    queryKey: ["monitoring", "peringatan"],
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/peringatan", { params: { query: {} } })),
  });
}

export function useAmbang(periodeId: string | undefined) {
  return useQuery({
    queryKey: ["monitoring", "ambang", periodeId],
    enabled: !!periodeId,
    queryFn: async () => pastikan(await klien.GET("/api/monitoring/periode/{id}/ambang", { params: { path: { id: periodeId! } } })),
  });
}

export function useAturAmbang(periodeId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { logbook_telat_maks: number; nilai_formatif_min: number; kehadiran_min_persen: number }) =>
      pastikan(await klien.PUT("/api/monitoring/periode/{id}/ambang", { params: { path: { id: periodeId } }, body })),
    onSuccess: () => segarkan(k, "ambang", "peringatan"),
  });
}

// ------------------------------------------------------------------------------------------ whatsapp

export function useWhatsapp() {
  return useQuery({
    queryKey: ["saya", "whatsapp"],
    queryFn: async () => pastikan(await klien.GET("/api/saya/whatsapp")),
  });
}

export function useAturWhatsapp() {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { nomor: string | null; setuju: boolean }) =>
      pastikan(await klien.PUT("/api/saya/whatsapp", { body })),
    onSuccess: () => k.invalidateQueries({ queryKey: ["saya", "whatsapp"] }),
  });
}
