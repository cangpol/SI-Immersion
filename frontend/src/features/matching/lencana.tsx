import { Archive, CircleCheck, FilePen, Hourglass, PenLine, type LucideIcon } from "lucide-react";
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
