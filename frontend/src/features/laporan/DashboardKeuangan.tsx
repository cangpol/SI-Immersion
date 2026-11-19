import { Link } from "react-router-dom";
import { useDashboardKeuangan, type DashboardKeuangan as Data } from "../../api/laporan";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { KartuDashboard } from "./KartuDashboard";

const rupiah = (n: number) => new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 }).format(n);

function Isi({ d }: { d: Data }) {
  return (
    <div className="flex flex-col gap-5">
      <section aria-label="Pelunasan per program">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Tagihan dan pelunasan per program</h3>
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
        <p className="mt-1 text-sm text-text-muted">
          Terbitkan tagihan dan tandai lunas di{" "}
          <Link to="/modul/keuangan" className="font-semibold text-primary underline">
            modul Keuangan
          </Link>
          .
        </p>
      </section>
      <section aria-label="Berkas tertahan karena administrasi">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Berkas tertahan karena administrasi</h3>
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
      </section>
    </div>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardKeuangan(periodeId);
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

/** Dashboard Keuangan untuk Biro Keuangan: angka dari tagihan yang sama dengan modul Keuangan. */
export function DashboardKeuangan() {
  return (
    <KartuDashboard judul="Dashboard Keuangan" deskripsi="Tagihan dan pelunasan per program, serta berkas yang tertahan karena administrasi.">
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </KartuDashboard>
  );
}
