import { Check } from "lucide-react";
import { cn } from "../../lib/cn";

/** 8 tahap alur Immersion (spesifikasi "Peta modul per tahap"). */
export const TAHAP = [
  "Masukan Strategis",
  "Desain Program",
  "Kesiapan Mahasiswa",
  "Matching & Penempatan",
  "Pelaksanaan",
  "Monitoring & Intervensi",
  "Asesmen & Rekognisi",
  "Outcome & Peningkatan",
] as const;

type Props = {
  /** Tahap 3 sampai 8 dari server; kosong pada status akhir (tidak ada tahap berjalan). */
  tahap?: number | null;
  /** `gelap`: di atas header gradien Berkas. */
  latar?: "terang" | "gelap";
  className?: string;
};

export function Stepper({ tahap, latar = "terang", className }: Props) {
  const gelap = latar === "gelap";
  const aktif = tahap ?? 0;
  return (
    <nav aria-label="Posisi berkas pada 8 tahap" className={className}>
      <ol className="flex items-start gap-0.5 sm:gap-2">
        {TAHAP.map((nama, i) => {
          const no = i + 1;
          const selesai = aktif > 0 && no < aktif;
          const sekarang = no === aktif;
          return (
            <li key={nama} className="flex min-w-0 flex-1 flex-col items-center gap-1.5 text-center" aria-current={sekarang ? "step" : undefined}>
              <span
                className={cn(
                  "flex size-7 items-center justify-center rounded-full border-2 text-xs font-bold sm:size-8 sm:text-sm",
                  gelap
                    ? sekarang
                      ? "border-white bg-white text-navy"
                      : selesai
                        ? "border-sky bg-sky text-navy"
                        : "border-white/60 text-white"
                    : sekarang
                      ? "border-primary bg-primary text-white"
                      : selesai
                        ? "border-primary bg-card text-primary"
                        : "border-border bg-card text-text-muted",
                )}
              >
                {selesai ? <Check className="size-4" aria-hidden="true" /> : no}
              </span>
              {/* Di HP hanya tahap berjalan yang diberi nama tampak; sisanya tetap terbaca pembaca layar. */}
              <span className={cn("text-xs leading-tight", gelap ? "text-white" : "text-text-muted", sekarang ? "font-bold" : "hidden lg:block")}>
                <span className="sr-only">
                  {`Tahap ${no}: `}
                  {selesai ? "selesai, " : sekarang ? "sedang berjalan, " : "belum, "}
                </span>
                {nama}
              </span>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
