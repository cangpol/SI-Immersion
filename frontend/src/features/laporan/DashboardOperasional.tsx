import { LayoutList } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { useDashboardOperasional, type DashboardOperasional as Data } from "../../api/laporan";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { RangkaDashboard } from "./KartuDashboard";

const LABEL_GATE: Record<string, string> = { eligibility: "Gate Eligibility", placement: "Gate Placement" };

/** Kartu satu topik: judul berupa kalimat tindakan, isi, dan paling banyak satu tombol primary di bawah. */
function Topik({ judul, catatan, lebar, aksi, children }: { judul: string; catatan?: string; lebar?: boolean; aksi?: ReactNode; children: ReactNode }) {
  return (
    <Card aria-label={judul} className={lebar ? "md:col-span-2" : undefined}>
      <CardBody className="flex h-full flex-col gap-3">
        <div>
          <h3 className="font-judul text-base font-bold text-text">{judul}</h3>
          {catatan && <p className="mt-0.5 text-sm text-text-muted">{catatan}</p>}
        </div>
        {children}
        {aksi && <div className="mt-auto pt-1">{aksi}</div>}
      </CardBody>
    </Card>
  );
}

function Ubin({ label, nilai }: { label: string; nilai: number }) {
  return (
    <div className="rounded-lg border border-border bg-surface p-3">
      <dt className="text-sm text-text-muted">{label}</dt>
      <dd className="mt-1 font-judul text-2xl font-extrabold text-navy">{nilai}</dd>
    </div>
  );
}

function Isi({ d }: { d: Data }) {
  const maks = Math.max(1, ...d.corong.map((t) => t.jumlah));
  return (
    <>
      <Topik judul="Pantau berkas di tiap tahap" catatan="Dihitung dari status berkas sekarang; berkas yang mundur atau dibatalkan tidak ikut tahap berikutnya." lebar>
        <TabelBatang keterangan="Jumlah berkas yang mencapai tiap tahap pada periode ini" kolomLabel="Tahap" kolomNilai="Berkas" maks={maks} baris={d.corong.map((t) => ({ label: t.label, nilai: t.jumlah, teks: String(t.jumlah) }))} />
      </Topik>

      <Topik judul="Cek keterisian tiap program">
        {d.program.length === 0 ? (
          <EmptyState
            ikon={LayoutList}
            judul="Belum ada program pada periode ini"
            deskripsi="Buat program per skema di modul Program supaya keterisian dan kuotanya tampil di sini."
            aksi={
              <Link to="/modul/program" className={kelasButton("primary")}>
                Buka modul Program
              </Link>
            }
          />
        ) : (
          <TabelBatang
            keterangan="Keterisian program terhadap kuota"
            kolomLabel="Program"
            kolomNilai="Terisi"
            baris={d.program.map((p) => ({ label: p.skema, nilai: p.persen, teks: `${formatDesimal(p.persen, 1)}% (${p.terisi} dari kuota ${p.kuota})` }))}
          />
        )}
      </Topik>

      <Topik
        judul="Tangani kasus yang masih terbuka"
        aksi={
          <Link to="/modul/monitoring" className={kelasButton("primary", "w-full sm:w-auto")}>
            Buka daftar kasus
          </Link>
        }
      >
        {d.kasus.terbuka === 0 ? (
          <p className="text-[15px] text-text">Tidak ada kasus terbuka pada periode ini.</p>
        ) : (
          <dl aria-label="Ringkasan kasus" className="grid grid-cols-3 gap-2">
            <Ubin label="Terbuka" nilai={d.kasus.terbuka} />
            <Ubin label="Belum ditriase" nilai={d.kasus.belum_ditriase} />
            <Ubin label="Dieskalasi ke tingkat 2" nilai={d.kasus.eskalasi} />
          </dl>
        )}
      </Topik>

      <Topik
        judul="Susun paket gate untuk berkas yang siap"
        catatan="Berkas siap disusun belum masuk paket yang masih berjalan."
        lebar
        aksi={
          <Link to="/modul/gate" className={kelasButton("primary", "w-full sm:w-auto")}>
            Susun paket di modul Gate
          </Link>
        }
      >
        <div className="overflow-x-auto">
          <table className="w-full min-w-88 border-collapse text-left text-[15px]">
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
      </Topik>
    </>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardOperasional(periodeId);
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
  return <Isi d={q.data} />;
}

/** Dashboard Operasional untuk Biro Layanan Immersion: semua angka dihitung server dari data operasional. */
export function DashboardOperasional() {
  return (
    <RangkaDashboard nama="Dashboard Operasional" judul="Pantau periode dan tentukan langkah berikutnya" unduh={["rekap_periode", "akreditasi", "ppepp"]}>
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </RangkaDashboard>
  );
}
