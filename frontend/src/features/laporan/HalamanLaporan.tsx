import { useSaya } from "../../api/kueri";
import { HalamanModul } from "../modul/HalamanModul";
import { DashboardIndikator } from "./DashboardIndikator";

/** `/modul/laporan`: indikator satu periode dan unduhan CSV/PDF untuk peran yang boleh membacanya (server memeriksa lagi). */
export function HalamanLaporan() {
  const saya = useSaya();
  if (saya.isPending) return <p className="text-sm text-text-muted">Memuat…</p>;
  if (!saya.data?.menu.includes("laporan")) return <HalamanModul kode="laporan" />;
  return (
    <div className="flex flex-col gap-4">
      <h1 className="text-2xl font-extrabold text-navy">Laporan</h1>
      <DashboardIndikator varian="Pimpinan" nama="Laporan periode" judul="Tinjau capaian periode lalu unduh laporannya" />
    </div>
  );
}
