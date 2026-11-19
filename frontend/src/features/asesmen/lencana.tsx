import { CircleCheck, CircleDashed, CircleX, FileCheck2, Hourglass, Lock, type LucideIcon } from "lucide-react";
import { Lencana, type Nada } from "../../components/ui/Lencana";

const STATUS_PENILAIAN: Record<string, { label: string; ikon: LucideIcon; nada: Nada }> = {
  belum_dimulai: { label: "Belum dimulai", ikon: CircleDashed, nada: "netral" },
  dibuka: { label: "Skor belum lengkap", ikon: Hourglass, nada: "netral" },
  komponen_terisi: { label: "Menunggu penetapan Kaprodi", ikon: Hourglass, nada: "info" },
  ditetapkan: { label: "Nilai ditetapkan", ikon: CircleCheck, nada: "sukses" },
  terposting: { label: "Terposting ke SIAKAD", ikon: Lock, nada: "sukses" },
};

const STATUS_KOREKSI: Record<string, { label: string; ikon: LucideIcon; nada: Nada }> = {
  diajukan: { label: "Menunggu keputusan BAA", ikon: Hourglass, nada: "info" },
  disetujui: { label: "Disetujui", ikon: FileCheck2, nada: "sukses" },
  ditolak: { label: "Ditolak", ikon: CircleX, nada: "bahaya" },
};

export function LencanaPenilaian({ status }: { status: string }) {
  const s = STATUS_PENILAIAN[status] ?? { label: status, ikon: CircleDashed, nada: "netral" as Nada };
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {s.label}
    </Lencana>
  );
}

export function LencanaKoreksi({ status }: { status: string }) {
  const s = STATUS_KOREKSI[status] ?? { label: status, ikon: CircleDashed, nada: "netral" as Nada };
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {s.label}
    </Lencana>
  );
}

/** Desimal koma: 84.5 menjadi `84,5`. */
export function angka(n: number | null | undefined): string {
  return n === null || n === undefined ? "-" : String(n).replace(".", ",");
}

/** Label status berkas yang relevan bagi asesmen (berjalan sampai ditutup). */
export const LABEL_STATUS_BERKAS: Record<string, string> = {
  berjalan: "Berjalan",
  intervensi: "Dalam intervensi",
  selesai: "Selesai",
  dinilai: "Dinilai",
  direkognisi: "Direkognisi",
  ditutup: "Ditutup",
};
