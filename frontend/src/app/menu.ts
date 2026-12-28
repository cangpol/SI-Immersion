import { Briefcase, BriefcaseBusiness, Building2, ChartColumn, ClipboardList, DatabaseZap, Flag, Landmark, LayoutDashboard, MapPinned, Route, ScrollText, Sprout, UserCog, Users, type LucideIcon } from "lucide-react";

export type ItemMenu = { kode: string; label: string; ikon: LucideIcon; path: string };

/**
 * Tampilan modul yang dikenal. Daftar modul yang BOLEH muncul datang dari /api/saya (`menu`); di sini hanya
 * nama dan ikonnya. Menyembunyikan menu bukan pengaman: server tetap memeriksa peran dan cakupan.
 */
const MODUL: Record<string, { label: string; ikon: LucideIcon }> = {
  berkas: { label: "Berkas", ikon: ClipboardList },
  lowongan: { label: "Cari Magang", ikon: BriefcaseBusiness },
  mitra: { label: "Mitra", ikon: Building2 },
  program: { label: "Program", ikon: Route },
  matching: { label: "Matching", ikon: Briefcase },
  pelaksanaan: { label: "Pelaksanaan", ikon: ScrollText },
  presensi: { label: "Presensi", ikon: MapPinned },
  monitoring: { label: "Monitoring", ikon: Users },
  asesmen: { label: "Asesmen", ikon: Flag },
  gate: { label: "Gate", ikon: Landmark },
  keuangan: { label: "Keuangan", ikon: Landmark },
  outcome: { label: "Outcome", ikon: Sprout },
  laporan: { label: "Laporan", ikon: ChartColumn },
  pengguna: { label: "Pengguna", ikon: UserCog },
  siakad: { label: "Sinkron SIAKAD", ikon: DatabaseZap },
};

export const BERANDA: ItemMenu = { kode: "beranda", label: "Beranda", ikon: LayoutDashboard, path: "/" };

export function itemMenu(kode: string, mahasiswa: boolean): ItemMenu {
  const m = MODUL[kode] ?? { label: kode, ikon: ClipboardList };
  return {
    kode,
    label: mahasiswa && kode === "berkas" ? "Berkas Saya" : m.label,
    ikon: m.ikon,
    path: `/modul/${kode}`,
  };
}

export function namaModul(kode: string): string {
  return MODUL[kode]?.label ?? kode;
}
