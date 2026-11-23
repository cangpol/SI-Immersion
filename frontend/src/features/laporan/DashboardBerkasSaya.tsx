import { CircleAlert, CircleCheck, FileQuestion } from "lucide-react";
import { useDashboardBerkasSaya, type DashboardBerkasSaya as Data } from "../../api/laporan";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Lencana } from "../../components/ui/Lencana";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";

const STATUS_NILAI: Record<string, string> = {
  dibuka: "Belum dinilai",
  komponen_terisi: "Komponen terisi, menunggu penetapan Kaprodi",
  ditetapkan: "Ditetapkan",
  terposting: "Sudah diposting ke SIAKAD",
};

type Berkas = NonNullable<Data["berkas"]>;

function Ubin({ label, nilai, catatan }: { label: string; nilai: string; catatan?: string }) {
  return (
    <div className="rounded-lg border border-border bg-card p-3">
      <dt className="text-sm text-text-muted">{label}</dt>
      <dd className="mt-1">
        <span className="font-judul text-2xl font-extrabold text-navy">{nilai}</span>
        {catatan && <span className="mt-0.5 block text-sm text-text-muted">{catatan}</span>}
      </dd>
    </div>
  );
}

function Isi({ b }: { b: Berkas }) {
  const menunggu = b.logbook.diajukan + b.logbook.dikonfirmasi_mentor;
  const k = b.keuangan;
  return (
    <div className="flex flex-col gap-5">
      <p className="text-sm text-text-muted">
        Periode {b.periode} · Status {b.status_label}
      </p>
      <dl aria-label="Ringkasan berkas saya" className="grid gap-3 sm:grid-cols-3">
        <Ubin label="Logbook tervalidasi" nilai={String(b.logbook.divalidasi_pembimbing)} catatan={menunggu > 0 ? `${menunggu} menunggu konfirmasi atau validasi` : undefined} />
        <Ubin label="SKS direkognisi" nilai={`${b.sks_direkognisi} dari ${b.total_sks}`} catatan="Nilai yang sudah diposting ke SIAKAD" />
        <div className="rounded-lg border border-border bg-card p-3">
          <dt className="text-sm text-text-muted">Administrasi keuangan</dt>
          <dd className="mt-2">
            {k.lunas ? (
              <Lencana ikon={CircleCheck} nada="sukses">
                Lunas
              </Lencana>
            ) : (
              <Lencana ikon={CircleAlert} nada="peringatan">
                {k.belum_lunas > 0 ? `${k.belum_lunas} tagihan belum lunas` : `${k.belum_terbit} tagihan belum terbit`}
              </Lencana>
            )}
            {!k.lunas && <span className="mt-1 block text-sm text-text-muted">Rekognisi baru dapat diposting setelah administrasi lunas.</span>}
          </dd>
        </div>
      </dl>
      <section aria-label="Nilai semester">
        <h3 className="mb-2 font-judul text-base font-bold text-text">Nilai semester</h3>
        {b.nilai.length === 0 ? (
          <p className="text-sm text-text-muted">Penilaian dibuka saat pelaksanaan berjalan. Nilai muncul setelah Kaprodi menetapkannya.</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[22rem] border-collapse text-left text-[15px]">
              <caption className="sr-only">Nilai per semester</caption>
              <thead>
                <tr className="border-b border-border text-sm text-text-muted">
                  <th scope="col" className="py-2 pr-3 font-semibold">Semester</th>
                  <th scope="col" className="py-2 pr-3 font-semibold">Status</th>
                  <th scope="col" className="py-2 text-right font-semibold">Nilai</th>
                </tr>
              </thead>
              <tbody>
                {b.nilai.map((n) => (
                  <tr key={n.semester} className="border-b border-border last:border-b-0">
                    <th scope="row" className="py-2 pr-3 font-medium text-text">Semester {n.semester}</th>
                    <td className="py-2 pr-3 text-text">{STATUS_NILAI[n.status] ?? n.status}</td>
                    <td className="py-2 text-right font-semibold text-text">{n.nilai == null ? <span className="font-normal text-text-muted">Belum ada</span> : `${formatDesimal(n.nilai)} (${n.huruf})`}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

/** Dashboard Berkas Saya: hanya berkas milik mahasiswa yang masuk; semua angka dari server. */
export function DashboardBerkasSaya() {
  const q = useDashboardBerkasSaya();
  return (
    <Card aria-labelledby="judul-dashboard" className="lg:col-span-2">
      <CardHeader id="judul-dashboard" judul="Pantau perjalanan Immersion Anda" deskripsi="Dashboard Berkas Saya: logbook, nilai semester, SKS yang sudah direkognisi, dan administrasi Anda." />
      <CardBody>
        {q.isPending ? (
          <p className="text-sm text-text-muted" role="status">
            Memuat berkas…
          </p>
        ) : q.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
        ) : !q.data.berkas ? (
          <EmptyState ikon={FileQuestion} judul="Anda belum punya berkas Immersion" deskripsi="Berkas dibuat saat Anda mendaftar pada periode yang dibuka. Setelah mendaftar, logbook dan nilai Anda tampil di sini." />
        ) : (
          <Isi b={q.data.berkas} />
        )}
      </CardBody>
    </Card>
  );
}
