import { z } from "zod";
import { GalatPermintaan } from "../../lib/galat";

export const PETUNJUK_SANDI = "Minimal 12 karakter, berbeda dari kata sandi lama dan email Anda. Kata sandi umum atau berpola (mis. 123456789012) ditolak. Beberapa kata yang tidak berhubungan mudah diingat.";

/** Isian kata sandi baru. Server memeriksa ulang, termasuk aturan terhadap kata sandi lama dan email. */
export const isianSandiBaru = {
  sandi_baru: z.string().min(12, "Kata sandi baru minimal 12 karakter.").max(128, "Kata sandi baru maksimal 128 karakter."),
  ulangi: z.string().min(1, "Ketik ulang kata sandi baru."),
};

export const samaDenganUlangan = {
  cek: (v: { sandi_baru: string; ulangi: string }) => v.sandi_baru === v.ulangi,
  galat: { message: "Ketikan ulang belum sama dengan kata sandi baru.", path: ["ulangi"] },
};

/** `true` bila server menolak karena akun masih memakai kata sandi sementara. */
export function wajibGantiSandi(galat: unknown): boolean {
  return galat instanceof GalatPermintaan && galat.kode === "wajib_ganti_sandi";
}
