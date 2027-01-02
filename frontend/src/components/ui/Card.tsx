import type { HTMLAttributes, ReactNode } from "react";
import { cn } from "../../lib/cn";

export function Card({ className, ...sisa }: HTMLAttributes<HTMLElement>) {
  return <section className={cn("rounded-kartu border border-border bg-card shadow-kartu", className)} {...sisa} />;
}

export function CardHeader({ judul, deskripsi, aksi, id }: { judul: string; deskripsi?: string; aksi?: ReactNode; id?: string }) {
  return (
    <header className="flex flex-wrap items-start justify-between gap-3 border-b border-border px-4 py-4 sm:px-6">
      <div>
        <h2 id={id} className="font-judul text-lg font-bold text-navy">
          {judul}
        </h2>
        {deskripsi && <p className="mt-0.5 text-sm text-text-muted">{deskripsi}</p>}
      </div>
      {aksi}
    </header>
  );
}

export function CardBody({ className, ...sisa }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("px-4 py-4 sm:px-6", className)} {...sisa} />;
}
