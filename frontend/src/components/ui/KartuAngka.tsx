import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "../../lib/cn";

export type WarnaKartuAngka = "biru" | "langit" | "kuning";

const KELAS: Record<WarnaKartuAngka, string> = { biru: "gradasi-biru", langit: "gradasi-langit", kuning: "gradasi-kuning" };

/**
 * Kartu angka bergradasi (gaya DropX), satu butir `<dl>`: pemanggil membungkusnya dengan `<dl>`. Anak langsungnya hanya
 * `dt` dan `dd` (syarat aksesibilitas); lingkaran dekoratif memakai pseudo-element. Kontras teks dijamin kelas gradasi.
 */
export function KartuAngka({ label, nilai, catatan, ikon: Ikon, warna = "biru", className }: { label: string; nilai: ReactNode; catatan?: string; ikon: LucideIcon; warna?: WarnaKartuAngka; className?: string }) {
  return (
    <div
      className={cn(
        "relative overflow-hidden rounded-kartu p-5 shadow-kartu before:absolute before:-right-4 before:-top-4 before:size-20 before:rounded-full before:bg-white/15 before:content-[''] after:absolute after:-bottom-6 after:-right-6 after:size-24 after:rounded-full after:bg-white/10 after:content-['']",
        KELAS[warna],
        className,
      )}
    >
      <dt className="pr-12 text-sm font-semibold">{label}</dt>
      <dd className="mt-2">
        <span className="absolute right-5 top-5 flex size-9 items-center justify-center rounded-lg bg-white/20">
          <Ikon className="size-5" aria-hidden="true" />
        </span>
        <span className="block font-judul text-2xl font-extrabold sm:text-3xl">{nilai}</span>
        {catatan && <span className="mt-1 block text-sm">{catatan}</span>}
      </dd>
    </div>
  );
}
