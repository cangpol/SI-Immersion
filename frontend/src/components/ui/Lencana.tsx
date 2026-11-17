import type { LucideIcon } from "lucide-react";
import { cn } from "../../lib/cn";

export type Nada = "netral" | "info" | "sukses" | "peringatan" | "bahaya";

export const KELAS_NADA: Record<Nada, string> = {
  netral: "bg-slate-100 text-slate-700",
  info: "bg-blue-50 text-primary",
  sukses: "bg-green-50 text-success",
  peringatan: "bg-amber-50 text-warning",
  bahaya: "bg-red-50 text-danger",
};

/** Lencana umum: selalu ikon + teks, tidak hanya warna. */
export function Lencana({ ikon: Ikon, nada, children, className }: { ikon: LucideIcon; nada: Nada; children: string; className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-sm font-semibold", KELAS_NADA[nada], className)}>
      <Ikon className="size-4 shrink-0" aria-hidden="true" />
      {children}
    </span>
  );
}
