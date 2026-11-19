import { Link } from "react-router-dom";
import { useDashboardProdi, type DashboardProdi as Data } from "../../api/laporan";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { KartuDashboard } from "./KartuDashboard";

const NAMA_TAHAP: Record<number, string> = {
  3: "3 Kesiapan mahasiswa",
  4: "4 Matching dan penempatan",
  5: "5 Pelaksanaan",
  6: "6 Monitoring dan intervensi",
  7: "7 Asesmen dan rekognisi",
  8: "8 Outcome dan peningkatan",
};

function Isi({ d }: { d: Data }) {
  const maksTahap = Math.max(1, ...d.per_tahap.map((t) => t.jumlah));
  const maksCorong = Math.max(1, ...d.corong.map((t) => t.jumlah));
  return (
    <div className="flex flex-col gap-5">
      <p className="text-[15px] text-text">
        <span className="font-judul text-2xl font-extrabold text-navy">{d.validasi_menunggu}</span> berkas menunggu validasi akademik Anda.{" "}
        {d.validasi_menunggu > 0 && (
          <Link to="/" className="font-semibold text-primary underline">
            Buka Inbox
          </Link>
        )}
      </p>
      <section aria-label="Corong prodi">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Corong prodi</h3>
        <TabelBatang keterangan="Jumlah berkas prodi yang mencapai tiap tahap" kolomLabel="Tahap" kolomNilai="Berkas" maks={maksCorong} baris={d.corong.map((t) => ({ label: t.label, nilai: t.jumlah, teks: String(t.jumlah) }))} />
      </section>
      <section aria-label="Berkas per tahap">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Posisi berkas sekarang</h3>
        {d.per_tahap.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada berkas prodi Anda pada periode ini. Mahasiswa mendaftar lewat Portal Immersion.</p>
        ) : (
          <TabelBatang keterangan="Jumlah berkas prodi per tahap saat ini" kolomLabel="Tahap" kolomNilai="Berkas" maks={maksTahap} baris={d.per_tahap.map((t) => ({ label: NAMA_TAHAP[t.tahap] ?? `Tahap ${t.tahap}`, nilai: t.jumlah, teks: String(t.jumlah) }))} />
        )}
      </section>
      <div className="grid gap-5 sm:grid-cols-2">
        <section aria-label="Sebaran skema">
          <h3 className="mb-2 font-judul text-base font-bold text-text">Sebaran skema</h3>
          {d.skema.length === 0 ? (
            <p className="text-sm text-text-muted">Belum ada berkas yang mendaftar.</p>
          ) : (
            <TabelBatang keterangan="Jumlah berkas prodi per skema" kolomLabel="Skema" kolomNilai="Berkas" maks={Math.max(1, ...d.skema.map((s) => s.jumlah))} baris={d.skema.map((s) => ({ label: s.nama, nilai: s.jumlah, teks: String(s.jumlah) }))} />
          )}
        </section>
        <section aria-label="Sebaran mitra">
          <h3 className="mb-2 font-judul text-base font-bold text-text">Sebaran mitra</h3>
          {d.mitra.length === 0 ? (
            <p className="text-sm text-text-muted">Belum ada mahasiswa prodi Anda yang ditempatkan di mitra.</p>
          ) : (
            <TabelBatang keterangan="Jumlah mahasiswa prodi per mitra" kolomLabel="Mitra" kolomNilai="Mahasiswa" maks={Math.max(1, ...d.mitra.map((s) => s.jumlah))} baris={d.mitra.map((s) => ({ label: s.nama, nilai: s.jumlah, teks: String(s.jumlah) }))} />
          )}
        </section>
      </div>
      <p className="text-sm text-text-muted">
        Nilai dan ketercapaian CPL prodi Anda ada di{" "}
        <Link to="/modul/outcome" className="font-semibold text-primary underline">
          halaman Outcome
        </Link>
        .
      </p>
    </div>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardProdi(periodeId);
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

/** Dashboard Prodi untuk Kaprodi: hanya prodi Anda, dihitung server dari data operasional. */
export function DashboardProdi() {
  return (
    <KartuDashboard judul="Dashboard Prodi" deskripsi="Corong, validasi yang menunggu, serta sebaran skema dan mitra untuk prodi Anda.">
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </KartuDashboard>
  );
}
