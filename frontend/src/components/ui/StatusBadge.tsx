import {
  Award,
  Ban,
  BadgeCheck,
  CircleCheck,
  CirclePlay,
  CircleX,
  ClipboardCheck,
  FileCheck,
  FilePen,
  Handshake,
  Hourglass,
  Lock,
  MapPin,
  Send,
  ShieldCheck,
  TriangleAlert,
  UserCheck,
  UserMinus,
  type LucideIcon,
} from "lucide-react";
import type { components } from "../../api/schema";
import { cn } from "../../lib/cn";

export type StatusBerkas = components["schemas"]["StatusBerkas"];
type Nada = "netral" | "info" | "sukses" | "peringatan" | "bahaya";

const NADA: Record<Nada, string> = {
  netral: "bg-slate-100 text-slate-700",
  info: "bg-blue-50 text-primary",
  sukses: "bg-green-50 text-success",
  peringatan: "bg-amber-50 text-warning",
  bahaya: "bg-red-50 text-danger",
};

const PETA: Record<StatusBerkas, { ikon: LucideIcon; nada: Nada }> = {
  draf: { ikon: FilePen, nada: "netral" },
  diajukan: { ikon: Send, nada: "info" },
  terverifikasi: { ikon: ShieldCheck, nada: "info" },
  eligible: { ikon: BadgeCheck, nada: "sukses" },
  matching: { ikon: Handshake, nada: "info" },
  diterima_mitra: { ikon: UserCheck, nada: "info" },
  ditempatkan: { ikon: MapPin, nada: "info" },
  la_lengkap: { ikon: FileCheck, nada: "sukses" },
  berjalan: { ikon: CirclePlay, nada: "info" },
  intervensi: { ikon: TriangleAlert, nada: "peringatan" },
  selesai: { ikon: CircleCheck, nada: "sukses" },
  dinilai: { ikon: ClipboardCheck, nada: "info" },
  direkognisi: { ikon: Award, nada: "sukses" },
  ditutup: { ikon: Lock, nada: "netral" },
  tidak_lolos: { ikon: CircleX, nada: "bahaya" },
  kedaluwarsa: { ikon: Hourglass, nada: "peringatan" },
  mengundurkan_diri: { ikon: UserMinus, nada: "netral" },
  dibatalkan: { ikon: Ban, nada: "bahaya" },
};

/** Badge status selalu teks + ikon, tidak hanya warna. Teks berasal dari server (`status_label`). */
export function StatusBadge({ status, label, className }: { status: StatusBerkas; label: string; className?: string }) {
  const { ikon: Ikon, nada } = PETA[status];
  return (
    <span className={cn("inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-sm font-semibold", NADA[nada], className)}>
      <Ikon className="size-4 shrink-0" aria-hidden="true" />
      {label}
    </span>
  );
}
