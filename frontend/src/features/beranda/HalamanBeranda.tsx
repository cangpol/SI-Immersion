import { ChartNoAxesColumn, ClipboardList } from "lucide-react";
import { Link } from "react-router-dom";
import { useInbox, useSaya } from "../../api/kueri";
import { useLihatPeringatanPks } from "../../api/mitra";
import { PksAkanBerakhir } from "../mitra/PksAkanBerakhir";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Stepper } from "../../components/ui/Stepper";
import { DASHBOARD_PERAN } from "../../lib/peran";
import { DashboardIndikator } from "../laporan/DashboardIndikator";
import { DashboardBerkasSaya } from "../laporan/DashboardBerkasSaya";
import { DashboardBimbingan } from "../laporan/DashboardBimbingan";
import { DashboardKeuangan } from "../laporan/DashboardKeuangan";
import { DashboardMitra } from "../laporan/DashboardMitra";
import { DashboardOperasional } from "../laporan/DashboardOperasional";
import { DashboardProdi } from "../laporan/DashboardProdi";
import { LowonganCocok } from "../matching/LowonganCocok";
import { InboxTugas } from "./InboxTugas";

/** Ringkasan di bawah Inbox. Hanya angka yang sudah dihitung server dari data operasional (tidak ada angka karangan). */
function Ringkasan({ mahasiswa, dashboard }: { mahasiswa: boolean; dashboard?: string }) {
  const inbox = useInbox({ halaman: 1, ukuran: 10, cari: "" });
  const data = inbox.data;
  const pertama = data?.tugas[0];
  const bukaBerkas = (
    <Link to="/modul/berkas" className={kelasButton("primary", "w-full sm:w-auto")}>
      Buka Berkas Saya
    </Link>
  );

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Card aria-labelledby="judul-ringkasan">
        <CardHeader id="judul-ringkasan" judul={mahasiswa ? "Pantau perjalanan Berkas Anda" : "Lihat ringkasan tugas"} />
        <CardBody>
          {inbox.isPending ? (
            <p className="text-sm text-text-muted" role="status">
              Memuat ringkasan…
            </p>
          ) : !data || data.total === 0 ? (
            <EmptyState
              ikon={ClipboardList}
              judul="Belum ada ringkasan"
              deskripsi="Ringkasan muncul setelah ada tugas yang menunggu Anda."
              aksi={mahasiswa ? bukaBerkas : undefined}
            />
          ) : (
            <div className="flex flex-col gap-4">
              {mahasiswa && pertama && (
                <div>
                  <StatusBadge status={pertama.status} label={pertama.status_label} />
                  <div className="mt-4 rounded-lg bg-gradient-to-r from-navy to-primary p-4">
                    <Stepper tahap={pertama.tahap} latar="gelap" />
                  </div>
                </div>
              )}
              <p className="text-3xl font-extrabold text-navy">
                {data.total} <span className="text-base font-semibold text-text-muted">tugas menunggu</span>
              </p>
              <ul className="flex flex-col gap-2">
                {data.per_status.map((s) => (
                  <li key={s.status} className="flex items-center justify-between gap-3">
                    <StatusBadge status={s.status} label={s.status_label} />
                    <span className="text-lg font-bold text-text">{s.jumlah}</span>
                  </li>
                ))}
              </ul>
              {mahasiswa && <div>{bukaBerkas}</div>}
            </div>
          )}
        </CardBody>
      </Card>

      {(dashboard === "Pimpinan" || dashboard === "Mutu") && <DashboardIndikator varian={dashboard} />}
      {dashboard === "Operasional" && <DashboardOperasional />}
      {dashboard === "Prodi" && <DashboardProdi />}
      {dashboard === "Berkas Saya" && <DashboardBerkasSaya />}
      {dashboard === "Bimbingan" && <DashboardBimbingan />}
      {dashboard === "Mitra" && <DashboardMitra />}
      {dashboard === "Keuangan" && <DashboardKeuangan />}
      {dashboard && !["Pimpinan", "Mutu", "Operasional", "Prodi"].includes(dashboard) && (
        <Card aria-labelledby="judul-dashboard">
          <CardHeader id="judul-dashboard" judul={`Dashboard ${dashboard}`} />
          <EmptyState
            ikon={ChartNoAxesColumn}
            judul="Dashboard belum tersedia"
            deskripsi="Dashboard ini dihitung dari data pelaksanaan (logbook, penilaian, kuota) yang modulnya belum dibuka. Sampai saat itu, kerjakan tugas di Inbox di atas."
          />
        </Card>
      )}
    </div>
  );
}

export function HalamanBeranda() {
  const saya = useSaya().data;
  const lihatPks = useLihatPeringatanPks();
  if (!saya) return null;
  const mahasiswa = saya.peran.every((p) => p.peran === "mahasiswa");
  const dashboard = saya.peran.map((p) => DASHBOARD_PERAN[p.peran]).find(Boolean);

  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-extrabold text-navy">Halo, {saya.nama}</h1>
      <InboxTugas />
      {saya.menu.includes("lowongan") && <LowonganCocok />}
      <Ringkasan mahasiswa={mahasiswa} dashboard={dashboard} />
      {lihatPks && <PksAkanBerakhir />}
    </div>
  );
}
