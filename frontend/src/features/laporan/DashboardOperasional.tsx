import { Link } from "react-router-dom";
import { useDashboardOperasional, type DashboardOperasional as Data } from "../../api/laporan";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { KartuDashboard } from "./KartuDashboard";

const LABEL_GATE: Record<string, string> = { eligibility: "Gate Eligibility", placement: "Gate Placement" };

function Isi({ d }: { d: Data }) {
  const maks = Math.max(1, ...d.corong.map((t) => t.jumlah));
  return (
    <div className="flex flex-col gap-5">
      <section aria-label="Corong periode">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Corong periode</h3>
        <TabelBatang keterangan="Jumlah berkas yang mencapai tiap tahap pada periode ini" kolomLabel="Tahap" kolomNilai="Berkas" maks={maks} baris={d.corong.map((t) => ({ label: t.label, nilai: t.jumlah, teks: String(t.jumlah) }))} />
        <p className="mt-1 text-sm text-text-muted">Dihitung dari status berkas sekarang; berkas yang mundur atau dibatalkan tidak ikut tahap berikutnya.</p>
      </section>

      <section aria-label="Kuota dan keterisian program">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Kuota dan keterisian program</h3>
        {d.program.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada program pada periode ini. Buat program per skema di modul Program.</p>
        ) : (
          <TabelBatang
            keterangan="Keterisian program terhadap kuota"
            kolomLabel="Program"
            kolomNilai="Terisi"
            baris={d.program.map((p) => ({ label: p.skema, nilai: p.persen, teks: `${formatDesimal(p.persen, 1)}% (${p.terisi} dari kuota ${p.kuota})` }))}
          />
        )}
      </section>

      <section aria-label="Kesiapan paket gate">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Kesiapan paket gate</h3>
        <div className="overflow-x-auto">
          <table className="w-full min-w-[28rem] border-collapse text-left text-[15px]">
            <caption className="sr-only">Berkas siap disusun dan paket gate per jenis</caption>
            <thead>
              <tr className="border-b border-border text-sm text-text-muted">
                <th scope="col" className="py-2 pr-3 font-semibold">
                  Gate
                </th>
                <th scope="col" className="py-2 pr-3 text-right font-semibold">
                  Siap disusun
                </th>
                <th scope="col" className="py-2 pr-3 text-right font-semibold">
                  Paket berjalan
                </th>
                <th scope="col" className="py-2 text-right font-semibold">
                  Paket ditetapkan
                </th>
              </tr>
            </thead>
            <tbody>
              {d.gate.map((g) => (
                <tr key={g.jenis} className="border-b border-border last:border-b-0">
                  <th scope="row" className="py-2 pr-3 font-medium text-text">
                    {LABEL_GATE[g.jenis] ?? g.jenis}
                  </th>
                  <td className="py-2 pr-3 text-right font-semibold">{g.siap_disusun}</td>
                  <td className="py-2 pr-3 text-right font-semibold">{g.paket_berjalan}</td>
                  <td className="py-2 text-right font-semibold">{g.paket_ditetapkan}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="mt-1 text-sm text-text-muted">
          Berkas siap disusun belum masuk paket yang masih berjalan. Susun paket di{" "}
          <Link to="/modul/gate" className="font-semibold text-primary underline">
            modul Gate
          </Link>
          .
        </p>
      </section>

      <section aria-label="Kasus terbuka">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Kasus terbuka</h3>
        <p className="text-[15px] text-text">
          <span className="font-judul text-2xl font-extrabold text-navy">{d.kasus.terbuka}</span> kasus terbuka, {d.kasus.belum_ditriase} belum ditriase, {d.kasus.eskalasi} sudah dieskalasi ke tingkat 2.
        </p>
      </section>
    </div>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardOperasional(periodeId);
  if (q.isPending)
    return (
      <p className="text-sm text-text-muted" role="status">
        Memuat dashboard…
      </p>
    );
  if (q.isError)
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  return <Isi d={q.data} />;
}

/** Dashboard Operasional untuk Biro Layanan Immersion: semua angka dihitung server dari data operasional. */
export function DashboardOperasional() {
  return (
    <KartuDashboard judul="Dashboard Operasional" deskripsi="Corong periode, keterisian program, kesiapan paket gate, dan kasus terbuka." unduh={["rekap_periode", "akreditasi", "ppepp"]}>
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </KartuDashboard>
  );
}
