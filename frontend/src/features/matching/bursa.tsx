import type { LowonganBursa } from "../../api/matching";
import { formatRupiah } from "../../lib/format";

export const tautanLowongan = (id: string) => `/modul/lowongan?pilih=${id}`;

export function teksUangSaku(n: number | null | undefined): string {
  if (n == null) return "Uang saku belum diumumkan";
  return n === 0 ? "Tanpa uang saku" : `${formatRupiah(n)} per bulan`;
}

/** Baris ringkas yang sama di Beranda dan di daftar Cari Magang. */
export function FaktaSingkat({ l }: { l: LowonganBursa }) {
  return (
    <>
      <span className="block text-sm text-text">
        {l.mitra}
        {l.lokasi ? ` · ${l.lokasi}` : ""}
      </span>
      <span className="block text-sm text-text-muted">
        {teksUangSaku(l.uang_saku)} · sisa {l.sisa_kuota} dari {l.kuota} tempat
      </span>
      <span className="block text-sm text-text-muted">
        {l.skema} · Kecocokan {l.skor} dari 100
      </span>
    </>
  );
}
