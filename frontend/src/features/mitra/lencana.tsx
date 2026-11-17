import { BadgeCheck, CircleCheck, CircleSlash, Clock, FilePen, FileSignature, FileX, Mail, PencilLine, ShieldCheck, type LucideIcon } from "lucide-react";
import { Lencana, type Nada } from "../../components/ui/Lencana";

const MITRA: Record<string, { ikon: LucideIcon; nada: Nada }> = {
  diundang: { ikon: Mail, nada: "netral" },
  mengisi_profil: { ikon: PencilLine, nada: "info" },
  diverifikasi_bks: { ikon: ShieldCheck, nada: "info" },
  aktif: { ikon: CircleCheck, nada: "sukses" },
  nonaktif: { ikon: CircleSlash, nada: "bahaya" },
};

const PKS: Record<string, { ikon: LucideIcon; nada: Nada }> = {
  draf: { ikon: FilePen, nada: "netral" },
  ditandatangani: { ikon: FileSignature, nada: "info" },
  berlaku: { ikon: BadgeCheck, nada: "sukses" },
  kedaluwarsa: { ikon: FileX, nada: "bahaya" },
};

export function LencanaMitra({ status, label }: { status: string; label: string }) {
  const { ikon, nada } = MITRA[status] ?? { ikon: Clock, nada: "netral" as Nada };
  return (
    <Lencana ikon={ikon} nada={nada}>
      {label}
    </Lencana>
  );
}

export function LencanaPks({ status, label }: { status: string; label: string }) {
  const { ikon, nada } = PKS[status] ?? { ikon: Clock, nada: "netral" as Nada };
  return (
    <Lencana ikon={ikon} nada={nada}>
      {label}
    </Lencana>
  );
}

const AKSI: Record<string, string> = {
  verifikasi: "Verifikasi profil",
  aktifkan: "Aktifkan mitra",
  tandatangani: "Tandatangani PKS",
  berlakukan: "Berlakukan PKS",
  perpanjang: "Perpanjang",
  isi_profil: "Isi profil",
};

export function labelAksiMitra(aksi: string): string {
  return AKSI[aksi] ?? aksi.replaceAll("_", " ");
}

export const JENIS_MITRA: Record<string, string> = {
  industri: "Industri",
  lembaga_riset: "Lembaga riset",
  desa: "Desa binaan",
  inkubator: "Inkubator",
};
