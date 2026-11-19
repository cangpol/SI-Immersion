import { LifeBuoy } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useDaftarKasus } from "../../api/monitoring";
import { usePendaftaranSaya } from "../../api/pendaftaran";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { DialogBukaKasus } from "./DialogBukaKasus";
import { LABEL_JENIS_KASUS, LencanaStatusKasus, LencanaTingkat } from "./lencana";
import { NavMonitoring } from "./NavMonitoring";
import { punyaPeran } from "./peran";

const FILTER = [
  { nilai: "", label: "Belum ditutup" },
  { nilai: "dibuka", label: "Dibuka" },
  { nilai: "ditriase", label: "Ditriase" },
  { nilai: "ditangani", label: "Ditangani" },
  { nilai: "selesai", label: "Selesai" },
  { nilai: "ditutup", label: "Ditutup" },
];

/**
 * Modul Monitoring: daftar kasus yang boleh Anda lihat. Mahasiswa melaporkan masalah dari sini; peran lain membuka kasus
 * dari konteksnya (peringatan dini atau antrean pemeriksaan) karena kasus selalu menyangkut satu berkas.
 */
export function HalamanKasus() {
  const saya = useSaya();
  const [status, setStatus] = useState("");
  const kasus = useDaftarKasus(status || undefined);
  const mahasiswa = punyaPeran(saya.data, "mahasiswa");
  const pend = usePendaftaranSaya(mahasiswa);
  const [dialog, setDialog] = useState(false);

  if (saya.data && !saya.data.menu.includes("monitoring")) return <HalamanModul kode="monitoring" />;

  const berkasId = pend.data?.berkas_id ?? undefined;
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
          {mahasiswa && berkasId && <Button onClick={() => setDialog(true)}>Laporkan masalah</Button>}
        </header>
        <CardBody>
          {kasus.isPending ? (
            <p className="text-sm text-text-muted">Memuat kasus…</p>
          ) : kasus.isError ? (
            <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {pesanGalat(kasus.error)}
            </p>
          ) : kasus.data.length === 0 ? (
            <EmptyState
              ikon={LifeBuoy}
              judul="Tidak ada kasus"
              deskripsi={
                mahasiswa
                  ? "Bila Anda mengalami masalah selama Immersion, laporkan di sini. Staf Biro akan menetapkan penanggung jawabnya."
                  : "Kasus muncul di sini setelah dibuka. Anda dapat membukanya dari peringatan dini atau dari antrean pemeriksaan mahasiswa."
              }
              aksi={
                mahasiswa && berkasId ? (
                  <Button onClick={() => setDialog(true)}>Laporkan masalah</Button>
                ) : (
                  <Link to="/modul/monitoring/peringatan" className={kelasButton("outline")}>
                    Lihat peringatan dini
                  </Link>
                )
              }
            />
          ) : (
            <ul className="flex flex-col gap-3" aria-label="Daftar kasus">
              {kasus.data.map((k) => (
                <li key={k.id}>
                  <Card className="flex flex-col gap-2 p-4">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div>
                        <h2 className="text-base font-bold text-text">{k.judul}</h2>
                        <p className="text-sm text-text-muted">
                          {k.mahasiswa} ({k.nim}) · {LABEL_JENIS_KASUS[k.jenis]} · dibuka {formatTanggal(k.dibuka_pada)}
                        </p>
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        <LencanaStatusKasus status={k.status} />
                        <LencanaTingkat tingkat={k.tingkat} />
                      </div>
                    </div>
                    <p className="text-sm text-text-muted">
                      Penanggung jawab: {k.penanggung_jawab ? k.penanggung_jawab.nama : "belum ditetapkan (menunggu triase Staf Biro)"}
                    </p>
                    <Link to={`/modul/monitoring/kasus/${k.id}`} aria-label={`Buka kasus ${k.judul}`} className={kelasButton("outline", "w-full sm:w-auto sm:self-start")}>
                      Buka kasus
                    </Link>
                  </Card>
                </li>
              ))}
            </ul>
          )}
        </CardBody>
      </Card>
      {dialog && berkasId && <DialogBukaKasus berkasId={berkasId} onTutup={() => setDialog(false)} />}
    </div>
  );
}
