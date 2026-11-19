import { ChartNoAxesColumn } from "lucide-react";
import { useState, type ReactNode } from "react";
import { usePeriode } from "../../api/program";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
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
