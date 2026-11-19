import { Download } from "lucide-react";
import { kelasButton } from "../../components/ui/Button";

export type JenisLaporan = "rekap_periode" | "akreditasi" | "ppepp" | "mitra";

const LABEL: Record<JenisLaporan, string> = {
  rekap_periode: "Rekap periode",
  akreditasi: "Data akreditasi dan IKU",
  ppepp: "Laporan PPEPP",
  mitra: "Daftar mitra",
};

/**
 * Tautan unduh CSV dan PDF. Berkas dibuat server dari data yang sama dengan layar; server memeriksa peran dan cakupan
 * serta mencatat setiap unduhan di audit. Tautan biasa (GET) dengan cookie sesi, jadi tidak ada token yang disimpan di peramban.
 */
export function UnduhLaporan({ periodeId, jenis }: { periodeId: string; jenis: JenisLaporan[] }) {
  if (jenis.length === 0) return null;
  return (
    <section aria-label="Unduh laporan" className="rounded-lg border border-border bg-surface p-3">
      <h3 className="mb-2 flex items-center gap-2 font-judul text-base font-bold text-text">
        <Download className="size-4" aria-hidden="true" />
        Unduh laporan
      </h3>
      <ul className="flex flex-col gap-2">
        {jenis.map((j) => (
          <li key={j} className="flex flex-wrap items-center gap-2">
            <span className="min-w-48 text-[15px] font-semibold text-text">{LABEL[j]}</span>
            {(["csv", "pdf"] as const).map((f) => (
              <a key={f} className={kelasButton("outline")} href={`/api/laporan/ekspor/${j}?periode_id=${encodeURIComponent(periodeId)}&format=${f}`} download aria-label={`Unduh ${LABEL[j]} (${f.toUpperCase()})`}>
                {f.toUpperCase()}
              </a>
            ))}
          </li>
        ))}
      </ul>
    </section>
  );
}
