import { CircleCheck, FilePen, Hourglass, ThumbsUp, Undo2, type LucideIcon } from "lucide-react";
import { Lencana, type Nada } from "../../components/ui/Lencana";
import type { JenisGate } from "../../api/gate";
import type { Peran } from "../../lib/peran";

const STATUS_PAKET: Record<string, { ikon: LucideIcon; nada: Nada; label: string }> = {
  disusun: { ikon: FilePen, nada: "netral", label: "Disusun" },
  diajukan: { ikon: Hourglass, nada: "info", label: "Diajukan" },
  direkomendasikan: { ikon: ThumbsUp, nada: "info", label: "Direkomendasikan" },
  ditetapkan: { ikon: CircleCheck, nada: "sukses", label: "Ditetapkan" },
  dikembalikan: { ikon: Undo2, nada: "peringatan", label: "Dikembalikan" },
};

export function labelStatusPaket(status: string): string {
  return STATUS_PAKET[status]?.label ?? status.replaceAll("_", " ");
}

/** Status paket gate: selalu ikon + teks, tidak hanya warna. */
export function LencanaPaket({ status }: { status: string }) {
  const s = STATUS_PAKET[status] ?? STATUS_PAKET.disusun!;
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {labelStatusPaket(status)}
    </Lencana>
  );
}

export const LABEL_GATE: Record<JenisGate, string> = {
  eligibility: "Gate Eligibility",
  placement: "Gate Placement",
};

export const LABEL_PENETAP: Record<string, string> = {
  rektor: "Rektor",
  wr_akademik: "WR Akademik",
};

/**
 * Peran yang diharapkan memegang langkah berikutnya, hanya sebagai petunjuk tampilan ("Menunggu Anda" dan tombol).
 * Server tetap memeriksa peran, urutan, dan keterlibatan orang yang sama. `null` bila tidak ada langkah (paket final).
 */
export function pemilikLangkah(status: string, penetap?: string | null): Peran[] | null {
  switch (status) {
    case "disusun":
      return ["staf_biro_immersion", "kepala_biro_immersion"];
    case "diajukan":
      // Penetap WR Akademik langsung memutuskan; bila Rektor, WR Akademik meninjau lebih dulu.
      return ["wr_akademik"];
    case "direkomendasikan":
      return [penetap === "wr_akademik" ? "wr_akademik" : "rektor"];
    default:
      return null;
  }
}
