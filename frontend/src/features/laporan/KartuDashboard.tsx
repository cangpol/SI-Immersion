import { ChartNoAxesColumn } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { usePeriode } from "../../api/program";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { pesanGalat } from "../../lib/galat";
import { UnduhLaporan, type JenisLaporan } from "./UnduhLaporan";

/** Kartu dashboard dengan pemilih periode. Isi dirender untuk periode terpilih; angka selalu dari server. */
export function KartuDashboard({ judul, deskripsi, unduh = [], children }: { judul: string; deskripsi: string; unduh?: JenisLaporan[]; children: (periodeId: string) => ReactNode }) {
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const terpilih = periode.data?.find((p) => p.id === dipilih) ?? periode.data?.[0];
  return (
    <Card aria-labelledby="judul-dashboard" className="lg:col-span-2">
      <CardHeader id="judul-dashboard" judul={judul} deskripsi={deskripsi} />
      <CardBody className="flex flex-col gap-4">
        {periode.isPending ? (
          <p className="text-sm text-text-muted">Memuat periode…</p>
        ) : !terpilih ? (
          <EmptyState ikon={ChartNoAxesColumn} judul="Belum ada periode" deskripsi="Dashboard dihitung per periode. Periode dibuat Biro Immersion di modul Program." />
        ) : (
          <>
            <div className="w-full sm:w-80">
              <FormField label="Periode (dashboard)">
                {(p) => (
                  <Select {...p} value={terpilih.id} onChange={(e) => setDipilih(e.target.value)}>
                    {periode.data?.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            {children(terpilih.id)}
            <UnduhLaporan periodeId={terpilih.id} jenis={unduh} />
          </>
        )}
      </CardBody>
    </Card>
  );
}

/** Kartu satu topik: judul berupa kalimat tindakan, isi, dan paling banyak satu tombol primary di bawah. */
export function Topik({ judul, catatan, lebar, aksi, children }: { judul: string; catatan?: string; lebar?: boolean; aksi?: ReactNode; children: ReactNode }) {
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

/**
 * Rangka dashboard yang lebih ringan: satu bilah atas (nama dashboard, judul tindakan, pemilih periode), lalu isi berupa
 * kartu-kartu terpisah (satu topik per kartu, satu tombol primary per kartu), dan kartu unduh di bawah.
 * Satu kolom di HP, dua kolom di layar lebar; kartu lebar memakai `md:col-span-2`. Angka tetap dari server.
 */
export function RangkaDashboard({ nama, judul, unduh = [], children }: { nama: string; judul: string; unduh?: JenisLaporan[]; children: (periodeId: string) => ReactNode }) {
  const periode = usePeriode();
  // Hanya Biro, Kaprodi, dan WR Akademik yang punya modul Program; peran lain tidak ditawari tautan yang akan ditolak.
  const bisaProgram = useSaya().data?.menu.includes("program") ?? false;
  const [dipilih, setDipilih] = useState("");
  const terpilih = periode.data?.find((p) => p.id === dipilih) ?? periode.data?.[0];
  return (
    <section aria-labelledby="judul-dashboard" className="flex flex-col gap-4 lg:col-span-2">
      <header className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="text-sm font-semibold text-text-muted">{nama}</p>
          <h2 id="judul-dashboard" className="font-judul text-xl font-extrabold text-navy">
            {judul}
          </h2>
        </div>
        {terpilih && (
          <div className="w-full sm:w-72">
            <FormField label="Periode (dashboard)">
              {(p) => (
                <Select {...p} value={terpilih.id} onChange={(e) => setDipilih(e.target.value)}>
                  {periode.data?.map((x) => (
                    <option key={x.id} value={x.id}>
                      {x.nama}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
          </div>
        )}
      </header>
      {periode.isPending ? (
        <p className="text-sm text-text-muted">Memuat periode…</p>
      ) : periode.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(periode.error)}
        </p>
      ) : !terpilih ? (
        <Card>
          <CardBody>
            <EmptyState
              ikon={ChartNoAxesColumn}
              judul="Belum ada periode"
              deskripsi={bisaProgram ? "Dashboard dihitung per periode. Buat periode lebih dulu di modul Program." : "Dashboard dihitung per periode. Angkanya muncul setelah Biro Immersion membuat periode."}
              aksi={
                bisaProgram ? (
                  <Link to="/modul/program" className={kelasButton("primary")}>
                    Buka modul Program
                  </Link>
                ) : undefined
              }
            />
          </CardBody>
        </Card>
      ) : (
        <>
          <div className="grid gap-4 md:grid-cols-2">{children(terpilih.id)}</div>
          <UnduhLaporan periodeId={terpilih.id} jenis={unduh} />
        </>
      )}
    </section>
  );
}
