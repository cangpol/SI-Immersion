import { CircleCheck, Hourglass, TriangleAlert } from "lucide-react";
import { Link } from "react-router-dom";
import { useAntrean, type TugasPemeriksa } from "../../api/pelaksanaan";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Lencana } from "../../components/ui/Lencana";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaTerlambat } from "./lencana";

const TAHAP_PRESENSI = { label: "Lewat tenggat 3 hari kerja", nada: "peringatan" } as const;

const TAHAP: Record<string, { label: string; nada: "peringatan" | "bahaya" } | undefined> = {
  normal: undefined,
  lewat_tenggat: { label: "Lewat tenggat 7 hari", nada: "peringatan" },
  eskalasi_pic: { label: "Eskalasi ke PIC Mitra", nada: "bahaya" },
  kasus_biro: { label: "Kasus ke Staf Biro", nada: "bahaya" },
};

const kehadiran = (t: TugasPemeriksa) => t.jenis === "presensi" || t.jenis === "izin";

function alamatTinjau(t: TugasPemeriksa): string {
  if (kehadiran(t)) return `/modul/pelaksanaan/kehadiran/${t.berkas_id}?bulan=${t.periode_mulai.slice(0, 7)}`;
  return t.jenis === "laporan"
    ? `/modul/pelaksanaan/tinjau/laporan/${t.berkas_id}/${t.id}`
    : `/modul/pelaksanaan/tinjau/logbook/${t.berkas_id}/${t.periode_mulai}`;
}

function periode(t: TugasPemeriksa): string {
  if (kehadiran(t)) return formatTanggal(t.periode_mulai);
  return t.periode_selesai ? `${formatTanggal(t.periode_mulai)} sampai ${formatTanggal(t.periode_selesai)}` : `mulai ${formatTanggal(t.periode_mulai)}`;
}

function KartuTugas({ t }: { t: TugasPemeriksa }) {
  const tahap = kehadiran(t) ? (t.tahap === "normal" ? undefined : TAHAP_PRESENSI) : TAHAP[t.tahap];
  const judul = t.jenis === "laporan" ? `${t.judul} #${t.nomor ?? 1}` : kehadiran(t) ? t.judul : "Logbook";
  return (
    <li>
      <Card className="flex flex-col gap-3 p-4">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h2 className="text-base font-bold text-text">
              {t.mahasiswa} <span className="font-normal text-text-muted">({t.nim})</span>
            </h2>
            <p className="text-sm text-text">
              {judul} · {periode(t)}
            </p>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <Lencana ikon={Hourglass} nada="info">
              {t.status_label}
            </Lencana>
            {tahap && (
              <Lencana ikon={TriangleAlert} nada={tahap.nada}>
                {tahap.label}
              </Lencana>
            )}
            {t.terlambat && <LencanaTerlambat label="Diajukan terlambat" />}
          </div>
        </div>
        <p className="text-sm text-text-muted">{t.umur_hari === 0 ? "Masuk hari ini" : `Menunggu ${t.umur_hari} hari`}</p>
        <Link to={alamatTinjau(t)} aria-label={`Tinjau ${judul} ${t.mahasiswa}`} className={kelasButton("primary", "w-full sm:w-auto sm:self-start")}>
          Tinjau
        </Link>
      </Card>
    </li>
  );
}

/** Antrean Mentor Mitra dan Dosen Pembimbing: logbook dan laporan yang menunggu mereka, terlama dulu. */
export function HalamanPemeriksa() {
  const antrean = useAntrean(true);
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Pelaksanaan</h1>
      <p className="mb-4 text-sm text-text-muted">Logbook, laporan, absen di luar titik, dan izin mahasiswa yang menunggu Anda.</p>
      {antrean.isPending ? (
        <p className="text-sm text-text-muted">Memuat antrean…</p>
      ) : antrean.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(antrean.error)}
        </p>
      ) : antrean.data.tugas.length === 0 ? (
        <Card>
          <CardBody>
            <EmptyState
              ikon={CircleCheck}
              judul="Tidak ada yang menunggu Anda"
              deskripsi="Logbook dan laporan yang diajukan mahasiswa bimbingan Anda akan muncul di sini. Tenggat pemeriksaan adalah 7 hari."
              aksi={
                <Link to="/" className={kelasButton("outline")}>
                  Kembali ke Beranda
                </Link>
              }
            />
          </CardBody>
        </Card>
      ) : (
        <div className="flex flex-col gap-3">
          <p className="text-sm text-text-muted">
            {antrean.data.total} tugas menunggu Anda. Tenggat logbook dan laporan {antrean.data.tenggat_hari} hari, absen dan izin {antrean.data.tenggat_presensi_hari_kerja} hari kerja; yang terlama tampil lebih dulu.
          </p>
          <ul className="flex flex-col gap-3" aria-label="Antrean pemeriksaan">
            {antrean.data.tugas.map((t) => (
              <KartuTugas key={`${t.jenis}:${t.id}`} t={t} />
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
