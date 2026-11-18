import { CircleCheck, CircleX, Hourglass, MapPinCheck, MapPinOff, type LucideIcon } from "lucide-react";
import type { IzinDto, PresensiDto } from "../../api/presensi";
import { Lencana, type Nada } from "../../components/ui/Lencana";

type Tampilan = { ikon: LucideIcon; nada: Nada; label: string };

/** Status satu absen: ikon + teks. Dasarnya hasil otomatis dan keputusan Mentor (konfirmasi). */
export function tampilanPresensi(p: Pick<PresensiDto, "hasil" | "konfirmasi">): Tampilan {
  if (p.hasil === "sesuai_titik") return { ikon: MapPinCheck, nada: "sukses", label: "Sesuai titik" };
  switch (p.konfirmasi) {
    case "dikonfirmasi":
      return { ikon: CircleCheck, nada: "sukses", label: "Dikonfirmasi Mentor" };
    case "ditolak":
      return { ikon: CircleX, nada: "bahaya", label: "Ditolak Mentor" };
    default:
      return { ikon: MapPinOff, nada: "peringatan", label: "Di luar titik, menunggu Mentor" };
  }
}

export function LencanaPresensi({ p }: { p: Pick<PresensiDto, "hasil" | "konfirmasi"> }) {
  const t = tampilanPresensi(p);
  return (
    <Lencana ikon={t.ikon} nada={t.nada}>
      {t.label}
    </Lencana>
  );
}

const JENIS_IZIN: Record<string, string> = { lokasi_lain: "Izin lokasi lain", sakit: "Izin sakit", izin: "Izin" };
export const labelJenisIzin = (jenis: string) => JENIS_IZIN[jenis] ?? "Izin";

export function LencanaIzin({ izin }: { izin: Pick<IzinDto, "status" | "jenis"> }) {
  if (izin.status === "disetujui")
    return (
      <Lencana ikon={CircleCheck} nada="sukses">
        Disetujui
      </Lencana>
    );
  if (izin.status === "ditolak")
    return (
      <Lencana ikon={CircleX} nada="bahaya">
        Ditolak
      </Lencana>
    );
  return (
    <Lencana ikon={Hourglass} nada="info">
      Menunggu Mentor
    </Lencana>
  );
}


/** Penjelasan mengapa absen dinilai di luar titik, dari data yang dikirim server (sebab, jarak, akurasi). */
export function penjelasanSebab(p: Pick<PresensiDto, "sebab" | "jarak_m" | "akurasi_m">): string | null {
  switch (p.sebab) {
    case "tanpa_titik":
      return "Belum ada titik absen terverifikasi di tempat magang, jadi Mentor yang menilai absen ini.";
    case "gps_lemah":
      return `Akurasi GPS kurang baik (sekitar ${Math.round(p.akurasi_m)} m; batasnya 50 m).`;
    case "di_luar_radius":
      return `Posisi ${p.jarak_m != null ? `sekitar ${Math.round(p.jarak_m)} m dari titik absen terdekat, di luar radiusnya` : "di luar radius titik absen"}.`;
    default:
      return null;
  }
}
