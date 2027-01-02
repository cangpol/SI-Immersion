import { ScrollText, TriangleAlert, Users } from "lucide-react";
import { useDashboardBimbingan, type DashboardBimbingan as Data } from "../../api/laporan";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { KartuAngka } from "../../components/ui/KartuAngka";
import { Lencana } from "../../components/ui/Lencana";
import { pesanGalat } from "../../lib/galat";

const PERINGATAN: Record<string, string> = {
  logbook_telat: "Logbook telat",
  nilai_formatif_rendah: "Nilai formatif rendah",
  kehadiran_rendah: "Kehadiran rendah",
};

function Isi({ d }: { d: Data }) {
  return (
    <div className="flex flex-col gap-4">
      <dl aria-label="Ringkasan bimbingan" className="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <KartuAngka label="Logbook menunggu giliran Anda" nilai={d.logbook_menunggu} ikon={ScrollText} warna="biru" />
        <KartuAngka label="Mahasiswa dengan peringatan dini" nilai={d.dengan_peringatan} ikon={TriangleAlert} warna="kuning" />
      </dl>
      <ul aria-label="Mahasiswa bimbingan" className="flex flex-col gap-3">
        {d.mahasiswa.map((m) => (
          <li key={m.berkas_id} className="rounded-xl border border-border p-3 transition-shadow hover:shadow-kartu">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="font-judul text-base font-bold text-text">
                {m.mahasiswa} <span className="font-normal text-text-muted">({m.nim})</span>
              </h3>
              <span className="text-sm font-semibold text-text-muted">{m.status_label}</span>
            </div>
            <p className="mt-1 text-sm text-text">
              {m.logbook_menunggu > 0 ? `${m.logbook_menunggu} logbook menunggu Anda` : "Tidak ada logbook menunggu"}
              {m.penilaian_terbuka.length > 0 && ` · Penilaian terbuka: semester ${m.penilaian_terbuka.join(", ")}`}
            </p>
            {m.peringatan.length > 0 && (
              <div className="mt-2 flex flex-wrap gap-2">
                {m.peringatan.map((p) => (
                  <Lencana key={p} ikon={TriangleAlert} nada="peringatan">
                    {PERINGATAN[p] ?? p}
                  </Lencana>
                ))}
              </div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Dashboard Bimbingan: Dosen Pembimbing dan Mentor Mitra hanya melihat mahasiswa bimbingannya. */
export function DashboardBimbingan() {
  const q = useDashboardBimbingan();
  return (
    <Card aria-labelledby="judul-dashboard" className="lg:col-span-2">
      <CardHeader id="judul-dashboard" judul="Pantau mahasiswa bimbingan Anda" deskripsi="Dashboard Bimbingan: mahasiswa bimbingan Anda, logbook yang menunggu, peringatan dini, dan penilaian yang masih terbuka." />
      <CardBody>
        {q.isPending ? (
          <p className="text-sm text-text-muted" role="status">
            Memuat mahasiswa bimbingan…
          </p>
        ) : q.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
        ) : q.data.mahasiswa.length === 0 ? (
          <EmptyState ikon={Users} judul="Belum ada mahasiswa bimbingan" deskripsi="Mahasiswa muncul di sini setelah Learning Agreement lengkap dan Anda ditetapkan sebagai pembimbing atau mentornya." />
        ) : (
          <Isi d={q.data} />
        )}
      </CardBody>
    </Card>
  );
}
