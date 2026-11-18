import { ChevronLeft, ChevronRight, CircleDashed } from "lucide-react";
import type { ReactNode } from "react";
import type { DaftarPresensi, IzinDto, PresensiDto } from "../../api/presensi";
import { Button } from "../../components/ui/Button";
import { Lencana } from "../../components/ui/Lencana";
import { formatJam, geserBulan, labelHari, namaBulan, nomorHariIso, tanggalDalamBulan } from "./bulan";
import { labelJenisIzin, LencanaIzin, LencanaPresensi, penjelasanSebab } from "./lencana";

type Props = {
  data: DaftarPresensi;
  onGeser: (bulan: string) => void;
  /** Tambahan per presensi (mis. foto dan keputusan Mentor); kosong untuk mahasiswa. */
  aksiPresensi?: (p: PresensiDto) => ReactNode;
  aksiIzin?: (i: IzinDto) => ReactNode;
};

/**
 * Kalender kehadiran satu bulan sebagai daftar hari (nyaman di HP): hari kerja menurut LA dan hari yang punya catatan.
 * Semua status berupa ikon + teks. Hari kerja yang sudah lewat tanpa catatan ditandai "Tidak ada catatan absen";
 * penandanya memakai tanggal hari ini dari server (hanya tersedia untuk mahasiswa pemilik).
 */
export function KalenderKehadiran({ data, onGeser, aksiPresensi, aksiIzin }: Props) {
  const hariIni = data.hari_ini?.tanggal;
  const hariKerja = new Set((data.jadwal_kerja ?? []).map((s) => s.hari));
  const presensiPerHari = new Map<string, PresensiDto[]>();
  for (const p of data.presensi) presensiPerHari.set(p.tanggal, [...(presensiPerHari.get(p.tanggal) ?? []), p]);
  const izinPerHari = new Map<string, IzinDto[]>();
  for (const i of data.izin) izinPerHari.set(i.tanggal, [...(izinPerHari.get(i.tanggal) ?? []), i]);

  // Hari yang punya catatan, ditambah (bagi mahasiswa pemilik) hari kerja yang sudah lewat tanpa catatan.
  const hari = tanggalDalamBulan(data.bulan).filter(
    (t) => presensiPerHari.has(t) || izinPerHari.has(t) || (hariIni !== undefined && t < hariIni && hariKerja.has(nomorHariIso(t))),
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-2">
        <Button varian="outline" aria-label="Bulan sebelumnya" onClick={() => onGeser(geserBulan(data.bulan, -1))}>
          <ChevronLeft className="size-4" aria-hidden="true" />
        </Button>
        <h3 className="text-base font-bold text-text" aria-live="polite">
          {namaBulan(data.bulan)}
        </h3>
        <Button varian="outline" aria-label="Bulan berikutnya" onClick={() => onGeser(geserBulan(data.bulan, 1))}>
          <ChevronRight className="size-4" aria-hidden="true" />
        </Button>
      </div>
      {hari.length === 0 ? (
        <p className="rounded-lg bg-surface px-3 py-3 text-sm text-text-muted">
          Belum ada catatan kehadiran di bulan ini. Catatan muncul setelah absen pertama atau setelah izin diajukan.
        </p>
      ) : (
        <ul className="divide-y divide-border rounded-lg border border-border" aria-label={`Kehadiran ${namaBulan(data.bulan)}`}>
          {hari.map((t) => {
            const p = presensiPerHari.get(t) ?? [];
            const i = izinPerHari.get(t) ?? [];
            const lewat = hariIni !== undefined && t < hariIni;
            return (
              <li key={t} className="flex flex-col gap-2 px-3 py-3 sm:flex-row sm:gap-4">
                <p className="w-24 shrink-0 text-sm font-semibold text-text">{labelHari(t)}</p>
                <div className="flex min-w-0 flex-1 flex-col gap-2">
                  {p.map((x) => (
                    <div key={x.id} className="flex flex-col gap-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-medium text-text">
                          {x.jenis === "masuk" ? "Masuk" : "Pulang"} {formatJam(x.jam)}
                        </span>
                        <LencanaPresensi p={x} />
                      </div>
                      {x.hasil === "di_luar_titik" && penjelasanSebab(x) && <p className="text-sm text-text-muted">{penjelasanSebab(x)}</p>}
                      {x.konfirmasi === "ditolak" && x.alasan && <p className="text-sm text-danger">Alasan Mentor: {x.alasan}</p>}
                      {aksiPresensi?.(x)}
                    </div>
                  ))}
                  {i.map((x) => (
                    <div key={x.id} className="flex flex-col gap-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-medium text-text">
                          {labelJenisIzin(x.jenis)}
                          {x.lokasi_nama ? ` di ${x.lokasi_nama}` : ""}
                        </span>
                        <LencanaIzin izin={x} />
                      </div>
                      <p className="text-sm text-text-muted">{x.keterangan}</p>
                      {x.status === "ditolak" && x.alasan && <p className="text-sm text-danger">Alasan Mentor: {x.alasan}</p>}
                      {aksiIzin?.(x)}
                    </div>
                  ))}
                  {p.length === 0 && i.length === 0 && lewat && (
                    <Lencana ikon={CircleDashed} nada="netral" className="self-start">
                      Tidak ada catatan absen
                    </Lencana>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
