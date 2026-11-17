import { BadgeCheck, CircleCheck, CircleSlash, Clock, FilePen, FileSignature, FileX, Mail, PencilLine, ShieldCheck, Users, type LucideIcon } from "lucide-react";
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

const LOWONGAN: Record<string, { ikon: LucideIcon; nada: Nada }> = {
  draf: { ikon: FilePen, nada: "netral" },
  diajukan: { ikon: Clock, nada: "info" },
  dipublikasikan: { ikon: BadgeCheck, nada: "sukses" },
  penuh: { ikon: Users, nada: "peringatan" },
  ditutup: { ikon: CircleSlash, nada: "netral" },
};

export function LencanaLowongan({ status, label }: { status: string; label: string }) {
  const { ikon, nada } = LOWONGAN[status] ?? { ikon: Clock, nada: "netral" as Nada };
  return (
    <Lencana ikon={ikon} nada={nada}>
      {label}
    </Lencana>
  );
}

const AKSI_LOWONGAN: Record<string, string> = {
  ajukan: "Ajukan ke Biro Immersion",
  publikasikan: "Publikasikan",
  kembalikan: "Kembalikan ke PIC",
  tutup: "Tutup lowongan",
};

export function labelAksiLowongan(aksi: string): string {
  return AKSI_LOWONGAN[aksi] ?? aksi.replaceAll("_", " ");
}
