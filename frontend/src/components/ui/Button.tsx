import type { ButtonHTMLAttributes } from "react";
import { Loader2 } from "lucide-react";
import { cn } from "../../lib/cn";

export type VarianButton = "primary" | "outline" | "ghost" | "danger";

const VARIAN: Record<VarianButton, string> = {
  primary: "bg-primary gradasi-tombol text-white hover:brightness-90 border-transparent shadow-sm",
  outline: "bg-card text-primary border-border hover:bg-surface hover:border-primary",
  ghost: "bg-transparent text-primary border-transparent hover:bg-surface",
  danger: "bg-danger text-white border-transparent hover:bg-red-800",
};

type Props = ButtonHTMLAttributes<HTMLButtonElement> & {
  varian?: VarianButton;
  /** Menampilkan indikator proses dan menonaktifkan tombol. */
  memproses?: boolean;
};

/** Kelas tombol untuk tautan (`<a>`/`<Link>`) yang tampil seperti tombol. */
export function kelasButton(varian: VarianButton = "primary", className?: string): string {
  return cn(
    "inline-flex min-h-11 min-w-11 items-center justify-center gap-2 rounded-lg border px-4 py-2 text-[15px] font-semibold transition-colors",
    VARIAN[varian],
    className,
  );
}

/** Tinggi minimal 44 px agar mudah disentuh. Satu tombol primary per kartu. */
export function Button({ varian = "primary", memproses, className, children, disabled, type = "button", ...sisa }: Props) {
  return (
    <button
      type={type}
      disabled={disabled || memproses}
      aria-busy={memproses || undefined}
      className={cn(
        "inline-flex min-h-11 min-w-11 items-center justify-center gap-2 rounded-lg border px-4 py-2 text-[15px] font-semibold transition-colors",
        "disabled:cursor-not-allowed disabled:opacity-60",
        VARIAN[varian],
        className,
      )}
      {...sisa}
    >
      {memproses && <Loader2 className="size-4 animate-spin" aria-hidden="true" />}
      {children}
    </button>
  );
}
