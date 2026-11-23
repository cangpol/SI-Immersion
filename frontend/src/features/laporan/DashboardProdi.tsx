import { Link } from "react-router-dom";
import { useDashboardProdi, type DashboardProdi as Data } from "../../api/laporan";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";
import { kelasButton } from "../../components/ui/Button";
import { RangkaDashboard, Topik } from "./KartuDashboard";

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
    <>
      <Topik
        judul="Validasi berkas yang menunggu Anda"
        lebar
        aksi={
          d.validasi_menunggu > 0 ? (
            <Link to="/" className={kelasButton("primary", "w-full sm:w-auto")}>
              Buka Inbox
            </Link>
          ) : undefined
        }
      >
        <p className="text-[15px] text-text">
          <span className="font-judul text-2xl font-extrabold text-navy">{d.validasi_menunggu}</span> berkas menunggu validasi akademik Anda.
        </p>
      </Topik>
      <Topik judul="Pantau berkas prodi di tiap tahap" lebar>
        <TabelBatang keterangan="Jumlah berkas prodi yang mencapai tiap tahap" kolomLabel="Tahap" kolomNilai="Berkas" maks={maksCorong} baris={d.corong.map((t) => ({ label: t.label, nilai: t.jumlah, teks: String(t.jumlah) }))} />
      </Topik>
      <Topik judul="Lihat posisi berkas sekarang" lebar>
        {d.per_tahap.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada berkas prodi Anda pada periode ini. Mahasiswa mendaftar lewat Portal Immersion.</p>
        ) : (
          <TabelBatang keterangan="Jumlah berkas prodi per tahap saat ini" kolomLabel="Tahap" kolomNilai="Berkas" maks={maksTahap} baris={d.per_tahap.map((t) => ({ label: NAMA_TAHAP[t.tahap] ?? `Tahap ${t.tahap}`, nilai: t.jumlah, teks: String(t.jumlah) }))} />
        )}
      </Topik>
      <Topik judul="Cek sebaran skema">
        {d.skema.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada berkas yang mendaftar.</p>
        ) : (
          <TabelBatang keterangan="Jumlah berkas prodi per skema" kolomLabel="Skema" kolomNilai="Berkas" maks={Math.max(1, ...d.skema.map((x) => x.jumlah))} baris={d.skema.map((x) => ({ label: x.nama, nilai: x.jumlah, teks: String(x.jumlah) }))} />
        )}
      </Topik>
      <Topik judul="Cek sebaran mitra">
        {d.mitra.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada mahasiswa prodi Anda yang ditempatkan di mitra.</p>
        ) : (
          <TabelBatang keterangan="Jumlah mahasiswa prodi per mitra" kolomLabel="Mitra" kolomNilai="Mahasiswa" maks={Math.max(1, ...d.mitra.map((x) => x.jumlah))} baris={d.mitra.map((x) => ({ label: x.nama, nilai: x.jumlah, teks: String(x.jumlah) }))} />
        )}
      </Topik>
      <Topik
        judul="Tinjau ketercapaian CPL prodi"
        catatan="Nilai dan ketercapaian CPL prodi Anda ada di halaman Outcome."
        lebar
        aksi={
          <Link to="/modul/outcome" className={kelasButton("outline", "w-full sm:w-auto")}>
            Buka halaman Outcome
          </Link>
        }
      >
        {null}
      </Topik>
    </>
  );
}

function IsiPeriode({ periodeId }: { periodeId: string }) {
  const q = useDashboardProdi(periodeId);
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

/** Dashboard Prodi untuk Kaprodi: hanya prodi Anda, dihitung server dari data operasional. */
export function DashboardProdi() {
  return (
    <RangkaDashboard nama="Dashboard Prodi" judul="Validasi berkas dan pantau mahasiswa prodi Anda">
      {(periodeId) => <IsiPeriode periodeId={periodeId} />}
    </RangkaDashboard>
  );
}
