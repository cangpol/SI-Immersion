import { CalendarX } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useDaftarKunjungan } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { DialogJadwalkan } from "./DialogJadwalkan";
import { LencanaKunjungan } from "./lencana";
import { NavMonitoring } from "./NavMonitoring";
import { punyaPeran } from "./peran";

const FILTER = [
  { nilai: "", label: "Semua" },
  { nilai: "dijadwalkan", label: "Dijadwalkan" },
  { nilai: "selesai", label: "Selesai" },
  { nilai: "dibatalkan", label: "Dibatalkan" },
];

/** Jadwal kunjungan yang boleh Anda lihat. Isi berita acara hanya tampil di detail bagi yang berwenang. */
export function HalamanKunjungan() {
  const saya = useSaya();
  const [status, setStatus] = useState("");
  const kunjungan = useDaftarKunjungan(status || undefined);
  const [dialog, setDialog] = useState(false);
  const staf = punyaPeran(saya.data, "staf_biro_immersion");

  if (saya.data && !saya.data.menu.includes("monitoring")) return <HalamanModul kode="monitoring" />;

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Monitoring</h1>
      <p className="mb-4 text-sm text-text-muted">Kasus, kunjungan, dan peringatan dini selama pelaksanaan Immersion.</p>
      <NavMonitoring />
      <Card>
        <header className="flex flex-wrap items-end justify-between gap-3 border-b border-border px-4 py-4 sm:px-6">
          <div className="w-full sm:w-64">
            <FormField label="Tampilkan">
              {(p) => (
                <Select {...p} value={status} onChange={(e) => setStatus(e.target.value)}>
                  {FILTER.map((f) => (
                    <option key={f.nilai} value={f.nilai}>
                      {f.label}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
          </div>
          {staf && <Button onClick={() => setDialog(true)}>Jadwalkan kunjungan ke mitra</Button>}
        </header>
        <CardBody>
          {kunjungan.isPending ? (
            <p className="text-sm text-text-muted">Memuat kunjungan…</p>
          ) : kunjungan.isError ? (
            <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {pesanGalat(kunjungan.error)}
            </p>
          ) : kunjungan.data.length === 0 ? (
            <EmptyState
              ikon={CalendarX}
              judul="Belum ada kunjungan"
              deskripsi={
                staf
                  ? "Jadwalkan kunjungan ke mitra dari sini, atau ke mahasiswa dari peringatan dini dan halaman kasus."
                  : "Jadwal kunjungan ke mahasiswa atau mitra yang menyangkut Anda akan muncul di sini."
              }
              aksi={
                staf ? (
                  <Button onClick={() => setDialog(true)}>Jadwalkan kunjungan ke mitra</Button>
                ) : undefined
              }
            />
          ) : (
            <ul className="flex flex-col gap-3" aria-label="Daftar kunjungan">
              {kunjungan.data.map((k) => (
                <li key={k.id}>
                  <Card className="flex flex-col gap-2 p-4">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div>
                        <h2 className="text-base font-bold text-text">{formatTanggal(k.tanggal)}</h2>
                        <p className="text-sm text-text">{k.tujuan}</p>
                        <p className="text-sm text-text-muted">
                          {k.mahasiswa ? `Mahasiswa ${k.mahasiswa} (${k.nim})` : `Mitra ${k.mitra ?? ""}`} · petugas {k.petugas.nama}
                        </p>
                      </div>
                      <LencanaKunjungan status={k.status} />
                    </div>
                    <Link to={`/modul/monitoring/kunjungan/${k.id}`} aria-label={`Buka kunjungan ${formatTanggal(k.tanggal)}`} className={kelasButton("outline", "w-full sm:w-auto sm:self-start")}>
                      Buka kunjungan
                    </Link>
                  </Card>
                </li>
              ))}
            </ul>
          )}
        </CardBody>
      </Card>
      {dialog && <DialogJadwalkan onTutup={() => setDialog(false)} />}
    </div>
  );
}
