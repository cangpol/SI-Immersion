import { CircleCheck, Hourglass, Wallet } from "lucide-react";
import { Link } from "react-router-dom";
import { useDashboardKeuangan, type DashboardKeuangan as Data } from "../../api/laporan";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { kelasButton } from "../../components/ui/Button";
import { KartuAngka } from "../../components/ui/KartuAngka";
import { RangkaDashboard, Topik } from "./KartuDashboard";

const rupiah = (n: number) => new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 }).format(n);

function Isi({ d }: { d: Data }) {
  const jumlah = (k: "ditagih" | "lunas" | "belum_lunas") => d.program.reduce((t, p) => t + p[k], 0);
  return (
    <>
      {d.program.length > 0 && (
        <dl aria-label="Ringkasan tagihan" className="grid grid-cols-1 gap-4 sm:grid-cols-3 md:col-span-2">
          <KartuAngka label="Total ditagih" nilai={rupiah(jumlah("ditagih"))} ikon={Wallet} warna="biru" />
          <KartuAngka label="Sudah lunas" nilai={rupiah(jumlah("lunas"))} ikon={CircleCheck} warna="langit" />
          <KartuAngka label="Belum lunas" nilai={rupiah(jumlah("belum_lunas"))} ikon={Hourglass} warna="kuning" />
        </dl>
      )}
      <Topik
        judul="Pantau pelunasan tiap program"
        catatan="Terbitkan tagihan dan tandai lunas di modul Keuangan."
        lebar
        aksi={
          <Link to="/modul/keuangan" className={kelasButton("primary", "w-full sm:w-auto")}>
            Buka modul Keuangan
          </Link>
        }
      >
        {d.program.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada program pada periode ini.</p>
        ) : (
          <TabelBatang
            keterangan="Persentase tagihan yang sudah lunas per program"
            kolomLabel="Program"
            kolomNilai="Lunas"
            baris={d.program.map((p) => ({
              label: p.skema,
              nilai: p.persen_lunas ?? null,
              teks: `${formatDesimal(p.persen_lunas ?? 0, 1)}% (${rupiah(p.lunas)} dari ${rupiah(p.ditagih)}; belum lunas ${rupiah(p.belum_lunas)})`,
            }))}
          />
        )}
      </Topik>
      <Topik judul="Tindak lanjuti berkas yang tertahan karena administrasi" lebar>
        {d.tertahan.length === 0 ? (
          <p className="text-sm text-text-muted">Tidak ada berkas yang tertahan. Berkas yang sudah dinilai tetapi belum lunas akan muncul di sini.</p>
        ) : (
          <ul aria-label="Daftar berkas tertahan" className="flex flex-col gap-2">
            {d.tertahan.map((b) => (
              <li key={b.berkas_id} className="rounded-lg border border-border p-3 text-[15px] text-text">
                <span className="font-semibold">{b.mahasiswa}</span> <span className="text-text-muted">({b.nim})</span>:{" "}
                {[b.belum_lunas > 0 && `${b.belum_lunas} tagihan belum lunas`, b.belum_terbit > 0 && `${b.belum_terbit} tagihan belum terbit`].filter(Boolean).join(", ")}
              </li>
            ))}
          </ul>
        )}
      </Topik>
    </>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardKeuangan(periodeId);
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

/** Dashboard Keuangan untuk Biro Keuangan: angka dari tagihan yang sama dengan modul Keuangan. */
export function DashboardKeuangan() {
  return (
    <RangkaDashboard nama="Dashboard Keuangan" judul="Pantau pelunasan dan berkas yang tertahan">
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </RangkaDashboard>
  );
}
