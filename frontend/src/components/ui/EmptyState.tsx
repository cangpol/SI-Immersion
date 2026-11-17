import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** Setiap halaman punya empty state yang menunjukkan langkah berikutnya. */
export function EmptyState({ ikon: Ikon, judul, deskripsi, aksi }: { ikon: LucideIcon; judul: string; deskripsi: string; aksi?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-3 px-4 py-10 text-center">
      <span className="flex size-12 items-center justify-center rounded-full bg-surface text-primary">
        <Ikon className="size-6" aria-hidden="true" />
      </span>
      <h3 className="text-base font-bold text-text">{judul}</h3>
      <p className="max-w-md text-sm text-text-muted">{deskripsi}</p>
      {aksi}
    </div>
  );
}
