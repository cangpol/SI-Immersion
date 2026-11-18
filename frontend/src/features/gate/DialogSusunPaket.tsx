import { useState } from "react";
import { useSusunPaket, type JenisGate } from "../../api/gate";
import { usePeriode } from "../../api/program";
import type { components } from "../../api/schema";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { pesanGalat } from "../../lib/galat";
import { LABEL_GATE } from "./lencana";

type HasilSusun = components["schemas"]["HasilSusun"];

/**
 * Biro menyusun paket gate. Daftar nama TIDAK diketik: server memilih berkas yang memenuhi kriteria dan
 * melaporkan yang belum memenuhi (beserta alasannya) lewat `onSelesai`.
 */
export function DialogSusunPaket({ onTutup, onSelesai }: { onTutup: () => void; onSelesai: (hasil: HasilSusun) => void }) {
  const periode = usePeriode();
  const susun = useSusunPaket();
  const [jenis, setJenis] = useState<JenisGate>("eligibility");
  const [periodeId, setPeriodeId] = useState("");
  const [susulan, setSusulan] = useState(false);
  const [galatLokal, setGalatLokal] = useState<string>();
  const daftar = periode.data ?? [];

  return (
    <DialogForm
      judul="Susun paket gate"
      deskripsi="Paket disusun otomatis dari berkas periode ini yang memenuhi kriteria gate. Berkas yang belum memenuhi tidak ikut dan akan ditampilkan beserta alasannya."
      labelKirim="Susun paket"
      onTutup={onTutup}
      memproses={susun.isPending}
      galat={galatLokal ?? (susun.isError ? pesanGalat(susun.error) : null)}
      onKirim={() => {
        if (!periodeId) {
          setGalatLokal("Pilih periode lebih dulu. Paket gate disusun untuk satu periode.");
          return;
        }
        setGalatLokal(undefined);
        susun.mutate({ jenis, periodeId, susulan }, { onSuccess: onSelesai });
      }}
    >
      <FormField label="Jenis gate">
        {(p) => (
          <Select {...p} value={jenis} onChange={(e) => setJenis(e.target.value as JenisGate)}>
            {(Object.keys(LABEL_GATE) as JenisGate[]).map((j) => (
              <option key={j} value={j}>
                {LABEL_GATE[j]}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Periode" petunjuk={periode.isPending ? "Memuat daftar periode…" : daftar.length === 0 ? "Belum ada periode. Buat periode di modul Program." : undefined}>
        {(p) => (
          <Select {...p} value={periodeId} onChange={(e) => setPeriodeId(e.target.value)}>
            <option value="">Pilih periode</option>
            {daftar.map((d) => (
              <option key={d.id} value={d.id}>
                {d.nama}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <label className="flex min-h-11 cursor-pointer items-start gap-3 rounded-lg bg-surface p-3 text-sm text-text">
        <input type="checkbox" className="mt-0.5 size-5 shrink-0 accent-primary" checked={susulan} onChange={(e) => setSusulan(e.target.checked)} />
        <span>
          <span className="font-semibold">Paket susulan.</span> Berisi berkas yang belum siap saat paket utama diputuskan. Hanya dapat disusun setelah paket utama ditetapkan.
        </span>
      </label>
    </DialogForm>
  );
}
