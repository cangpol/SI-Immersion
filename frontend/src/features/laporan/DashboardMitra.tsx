import { Building2 } from "lucide-react";
import { useDashboardMitra } from "../../api/laporan";
import { EmptyState } from "../../components/ui/EmptyState";
import { pesanGalat } from "../../lib/galat";
import { Link } from "react-router-dom";
import { kelasButton } from "../../components/ui/Button";
import { RangkaDashboard, Topik } from "./KartuDashboard";

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardMitra(periodeId);
  if (q.isPending)
    return (
      <p className="text-sm text-text-muted md:col-span-2" role="status">
        Memuat dashboard…
      </p>
    );
  if (q.isError)
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger md:col-span-2">
        {pesanGalat(q.error)}
      </p>
    );
  const d = q.data;
  if (d.mitra.length === 0)
    return (
      <Topik judul="Pantau kandidat dan peserta tiap mitra" lebar>
        <EmptyState
          ikon={Building2}
          judul="Belum ada mitra aktif"
          deskripsi="Mitra muncul di sini setelah diverifikasi dan berstatus aktif oleh Biro Kerja Sama."
          aksi={
            <Link to="/modul/mitra" className={kelasButton("primary")}>
              Buka modul Mitra
            </Link>
          }
        />
      </Topik>
    );
  return (
    <Topik judul="Pantau kandidat dan peserta tiap mitra" lebar>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[34rem] border-collapse text-left text-[15px]">
          <caption className="sr-only">Kandidat, peserta, dan kapasitas per mitra</caption>
          <thead>
            <tr className="border-b border-border text-sm text-text-muted">
              <th scope="col" className="py-2 pr-3 font-semibold">Mitra</th>
              <th scope="col" className="py-2 pr-3 text-right font-semibold">Kandidat diajukan</th>
              <th scope="col" className="py-2 pr-3 text-right font-semibold">Kandidat diterima</th>
              <th scope="col" className="py-2 pr-3 text-right font-semibold">Peserta</th>
              <th scope="col" className="py-2 text-right font-semibold">Kapasitas {d.periode_berikutnya ?? "periode berikutnya"}</th>
            </tr>
          </thead>
          <tbody>
            {d.mitra.map((m) => (
              <tr key={m.mitra_id} className="border-b border-border last:border-b-0">
                <th scope="row" className="py-2 pr-3 font-medium text-text">{m.nama}</th>
                <td className="py-2 pr-3 text-right font-semibold">{m.kandidat_diajukan}</td>
                <td className="py-2 pr-3 text-right font-semibold">{m.kandidat_diterima}</td>
                <td className="py-2 pr-3 text-right font-semibold">{m.peserta}</td>
                <td className="py-2 text-right font-semibold">{m.kapasitas_berikutnya}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {d.periode_berikutnya == null && <p className="text-sm text-text-muted">Periode berikutnya belum dijadwalkan, jadi kapasitasnya belum dapat dihitung.</p>}
    </Topik>
  );
}

/** Dashboard Mitra: PIC Mitra hanya melihat mitranya, Biro Kerja Sama semua mitra aktif. */
export function DashboardMitra() {
  return (
    <RangkaDashboard nama="Dashboard Mitra" judul="Pantau kandidat dan kapasitas mitra" unduh={["mitra"]}>
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </RangkaDashboard>
  );
}
