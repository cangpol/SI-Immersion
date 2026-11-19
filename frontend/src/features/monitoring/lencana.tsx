import {
  Ban,
  CalendarClock,
  CircleCheck,
  CircleDashed,
  Hourglass,
  Lock,
  TriangleAlert,
  Wrench,
  type LucideIcon,
} from "lucide-react";
import type { JenisKasus, KasusDto, KunjunganDto, PeringatanDto } from "../../api/monitoring";
import { Lencana, type Nada } from "../../components/ui/Lencana";

const STATUS_KASUS: Record<string, { label: string; ikon: LucideIcon; nada: Nada }> = {
  dibuka: { label: "Dibuka, menunggu triase", ikon: CircleDashed, nada: "netral" },
  ditriase: { label: "Ditriase, menunggu respons", ikon: Hourglass, nada: "info" },
  ditangani: { label: "Sedang ditangani", ikon: Wrench, nada: "info" },
  selesai: { label: "Selesai, menunggu penutupan", ikon: CircleCheck, nada: "sukses" },
  ditutup: { label: "Ditutup", ikon: Lock, nada: "netral" },
};

export const LABEL_JENIS_KASUS: Record<JenisKasus, string> = {
  akademik: "Akademik",
  nonakademik: "Nonakademik",
  mitra: "Hubungan mitra",
};

/** Pemegang peran penanggung jawab menurut RACI (satu per jenis). */
export const PENANGGUNG_JAWAB_JENIS: Record<JenisKasus, string> = {
  akademik: "Kaprodi",
  nonakademik: "Biro Kemahasiswaan",
  mitra: "Biro Kerja Sama",
};

export function LencanaStatusKasus({ status }: { status: KasusDto["status"] }) {
  const s = STATUS_KASUS[status] ?? { label: status, ikon: CircleDashed, nada: "netral" as Nada };
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {s.label}
    </Lencana>
  );
}

export function LencanaTingkat({ tingkat }: { tingkat: number }) {
  if (tingkat < 2) return null;
  return (
    <Lencana ikon={TriangleAlert} nada="bahaya">
      Dieskalasi ke tingkat 2
    </Lencana>
  );
}

const STATUS_KUNJUNGAN: Record<string, { label: string; ikon: LucideIcon; nada: Nada }> = {
  dijadwalkan: { label: "Dijadwalkan", ikon: CalendarClock, nada: "info" },
  selesai: { label: "Selesai", ikon: CircleCheck, nada: "sukses" },
  dibatalkan: { label: "Dibatalkan", ikon: Ban, nada: "netral" },
};

export function LencanaKunjungan({ status }: { status: KunjunganDto["status"] }) {
  const s = STATUS_KUNJUNGAN[status] ?? { label: status, ikon: CircleDashed, nada: "netral" as Nada };
  return (
    <Lencana ikon={s.ikon} nada={s.nada}>
      {s.label}
    </Lencana>
  );
}

export const LABEL_PERINGATAN: Record<PeringatanDto["jenis"], string> = {
  logbook_telat: "Logbook telat",
  nilai_formatif_rendah: "Nilai formatif rendah",
  kehadiran_rendah: "Kehadiran rendah",
};

export function LencanaPeringatan({ jenis }: { jenis: PeringatanDto["jenis"] }) {
  return (
    <Lencana ikon={TriangleAlert} nada="peringatan">
      {LABEL_PERINGATAN[jenis]}
    </Lencana>
  );
}
