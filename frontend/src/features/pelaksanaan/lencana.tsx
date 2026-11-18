import { CircleCheck, CircleDashed, Clock, CornerUpLeft, FilePen, Hourglass, Lock, type LucideIcon } from "lucide-react";
import type { components } from "../../api/schema";
import { Lencana, type Nada } from "../../components/ui/Lencana";

type StatusLogbook = components["schemas"]["StatusLogbook"];
type StatusLaporan = components["schemas"]["StatusLaporan"];

const LOGBOOK: Record<StatusLogbook, { ikon: LucideIcon; nada: Nada }> = {
  belum_diisi: { ikon: CircleDashed, nada: "netral" },
  draf: { ikon: FilePen, nada: "netral" },
  diajukan: { ikon: Hourglass, nada: "info" },
  dikonfirmasi_mentor: { ikon: Hourglass, nada: "info" },
  divalidasi_pembimbing: { ikon: Lock, nada: "sukses" },
};

const LAPORAN: Record<StatusLaporan, { ikon: LucideIcon; nada: Nada }> = {
  belum_diunggah: { ikon: CircleDashed, nada: "netral" },
  diunggah: { ikon: Hourglass, nada: "info" },
  diperiksa_mentor: { ikon: Hourglass, nada: "info" },
  diterima_pembimbing: { ikon: CircleCheck, nada: "sukses" },
  dikembalikan: { ikon: CornerUpLeft, nada: "peringatan" },
};

/** Badge status logbook: selalu ikon + teks. Teks (`status_label`) berasal dari server. */
export function LencanaLogbook({ status, label }: { status: StatusLogbook; label: string }) {
  const { ikon, nada } = LOGBOOK[status];
  return (
    <Lencana ikon={ikon} nada={nada}>
      {label}
    </Lencana>
  );
}

export function LencanaLaporan({ status, label }: { status: StatusLaporan; label: string }) {
  const { ikon, nada } = LAPORAN[status];
  return (
    <Lencana ikon={ikon} nada={nada}>
      {label}
    </Lencana>
  );
}

/** Penanda, bukan status: logbook atau laporan terlambat tetap bisa diisi. */
export function LencanaTerlambat({ label = "Terlambat" }: { label?: string }) {
  return (
    <Lencana ikon={Clock} nada="peringatan">
      {label}
    </Lencana>
  );
}
