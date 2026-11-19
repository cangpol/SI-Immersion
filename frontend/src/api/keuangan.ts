/**
 * Keuangan (M11): komponen biaya per program, tagihan per berkas, dan status lunas. Frontend hanya mengirim isian dan
 * aksi; status lunas lahir di server (konfirmasi Biro Keuangan atau impor dari sistem keuangan).
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";

export type ProgramKeuangan = components["schemas"]["ProgramKeuangan"];
export type KomponenBiayaDto = components["schemas"]["KomponenBiayaDto"];
export type TagihanDto = components["schemas"]["TagihanDto"];
export type KeuanganBerkas = components["schemas"]["KeuanganBerkas"];

async function segarkan(k: ReturnType<typeof useQueryClient>) {
  await k.invalidateQueries({ queryKey: ["keuangan"] });
  // Syarat lunas pada halaman rekognisi ikut berubah.
  await k.invalidateQueries({ queryKey: ["asesmen"] });
}

export function useProgramKeuangan() {
  return useQuery({
    queryKey: ["keuangan", "program"],
    queryFn: async () => pastikan(await klien.GET("/api/keuangan/program")),
  });
}

export function useKomponenBiaya(programId: string | undefined) {
  return useQuery({
    queryKey: ["keuangan", "komponen", programId],
    enabled: !!programId,
    queryFn: async () => pastikan(await klien.GET("/api/keuangan/program/{id}/komponen", { params: { path: { id: programId ?? "" } } })),
  });
}

export function useTambahKomponen(programId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (body: { nama: string; jumlah: number }) =>
      pastikan(await klien.POST("/api/keuangan/program/{id}/komponen", { params: { path: { id: programId } }, body })),
    onSuccess: () => segarkan(k),
  });
}

export function useTerbitkanTagihan(programId: string) {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async () => pastikan(await klien.POST("/api/keuangan/program/{id}/tagihan", { params: { path: { id: programId } } })),
    onSuccess: () => segarkan(k),
  });
}

export function useDaftarTagihan(programId: string | undefined, status: string | undefined) {
  return useQuery({
    queryKey: ["keuangan", "tagihan", programId, status ?? "semua"],
    enabled: !!programId,
    queryFn: async () => pastikan(await klien.GET("/api/keuangan/tagihan", { params: { query: { program_id: programId, status } } })),
  });
}

export function useKonfirmasiLunas() {
  const k = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      pastikan(await klien.POST("/api/keuangan/tagihan/{id}/aksi", { params: { path: { id } }, body: { aksi: "konfirmasi_lunas" } })),
    onSuccess: () => segarkan(k),
  });
}

/** Tagihan dan status lunas satu berkas (mahasiswa pemilik, Kaprodi prodinya, dan pengelola keuangan). */
export function useKeuanganBerkas(berkasId: string, aktif = true) {
  return useQuery({
    queryKey: ["keuangan", "berkas", berkasId],
    enabled: aktif,
    queryFn: async () => pastikan(await klien.GET("/api/keuangan/berkas/{id}", { params: { path: { id: berkasId } } })),
  });
}
