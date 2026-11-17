import { Archive, Ban, CircleCheck, CircleDashed, CircleX, FilePen, Hourglass, PenLine, Undo2, type LucideIcon } from "lucide-react";
import { Lencana, type Nada } from "../../components/ui/Lencana";

const STATUS_LA: Record<string, { ikon: LucideIcon; nada: Nada; label: string }> = {
  draf: { ikon: FilePen, nada: "netral", label: "Draf" },
  ttd_mahasiswa: { ikon: PenLine, nada: "info", label: "Ditandatangani mahasiswa" },
  ttd_mitra: { ikon: Hourglass, nada: "info", label: "Ditandatangani mitra" },
  berlaku: { ikon: CircleCheck, nada: "sukses", label: "Berlaku" },
  diarsipkan: { ikon: Archive, nada: "netral", label: "Diarsipkan" },
};

export function labelStatusLa(status: string): string {
  return STATUS_LA[status]?.label ?? status.replaceAll("_", " ");
}

/** Status Learning Agreement: selalu ikon + teks, tidak hanya warna. */
export function LencanaLa({ status }: { status: string }) {
  const s = STATUS_LA[status] ?? STATUS_LA.draf!;
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {STATUS_LA[status] ? s.label : labelStatusLa(status)}
    </Lencana>
  );
}

const STATUS_KANDIDAT: Record<string, { ikon: LucideIcon; nada: Nada; label: string }> = {
  diajukan: { ikon: Hourglass, nada: "info", label: "Menunggu keputusan mitra" },
  diterima: { ikon: CircleCheck, nada: "sukses", label: "Diterima mitra" },
  ditolak: { ikon: CircleX, nada: "bahaya", label: "Ditolak mitra" },
  ditarik: { ikon: Undo2, nada: "netral", label: "Ditarik" },
  dibatalkan: { ikon: Ban, nada: "netral", label: "Dibatalkan" },
};

/** Status kandidat (shortlist): ikon + teks. */
export function LencanaKandidat({ status }: { status: string }) {
  const s = STATUS_KANDIDAT[status];
  return (
    <Lencana ikon={s?.ikon ?? CircleDashed} nada={s?.nada ?? "netral"}>
      {s?.label ?? status.replaceAll("_", " ")}
    </Lencana>
  );
}

/** Hasil catatan CPL Kaprodi: belum dicatat, sesuai, atau tidak sesuai. */
export function LencanaCpl({ sesuai }: { sesuai: boolean | null | undefined }) {
  if (sesuai === true) return <Lencana ikon={CircleCheck} nada="sukses">CPL sesuai</Lencana>;
  if (sesuai === false) return <Lencana ikon={CircleX} nada="bahaya">CPL tidak sesuai</Lencana>;
  return <Lencana ikon={CircleDashed} nada="netral">CPL belum dicatat</Lencana>;
}
