import { Landmark } from "lucide-react";
import { useState } from "react";
import { useKonfigurasiGate, useUbahKonfigurasiGate, type JenisGate } from "../../api/gate";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LABEL_GATE, LABEL_PENETAP } from "./lencana";

/**
 * Siapa yang menetapkan tiap gate. Delegasi belum diputuskan, jadi Rektor dapat mendelegasikan Eligibility dan
 * Placement kepada WR Akademik. Hanya Rektor yang dapat mengubah; yang lain hanya membaca. Perubahan berlaku untuk
 * paket yang diajukan sesudahnya, tidak untuk paket yang sudah berjalan.
 */
export function TabPenetap({ rektor }: { rektor: boolean }) {
  const q = useKonfigurasiGate();
  const ubah = useUbahKonfigurasiGate();
  const { tampilkan } = useToast();
  const [pilihan, setPilihan] = useState<Partial<Record<JenisGate, "rektor" | "wr_akademik">>>({});
  const [galat, setGalat] = useState<string>();

  if (q.isPending) {
    return (
      <p role="status" className="py-2 text-sm text-text-muted">
        Memuat penetap gate…
      </p>
    );
  }
  if (q.isError) {
    return (
      <p role="alert" className="py-2 text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  }
  const daftar = q.data.konfigurasi;
  if (daftar.length === 0) {
    return (
      <Card>
        <EmptyState ikon={Landmark} judul="Penetap gate belum diatur" deskripsi="Hubungi Biro IT: konfigurasi penetap gate seharusnya sudah ada dari migrasi basis data." />
      </Card>
    );
  }
  const nilai = (j: JenisGate, bawaan: string) => pilihan[j] ?? (bawaan as "rektor" | "wr_akademik");
  const berubah = daftar.filter((k) => nilai(k.jenis, k.peran_penetap) !== k.peran_penetap);

  const simpan = async () => {
    setGalat(undefined);
    try {
      for (const k of berubah) await ubah.mutateAsync({ jenis: k.jenis, peran: nilai(k.jenis, k.peran_penetap) });
      setPilihan({});
      tampilkan({ judul: "Penetap gate disimpan", pesan: "Berlaku untuk paket yang diajukan sesudah ini." });
    } catch (e) {
      setGalat(pesanGalat(e));
    }
  };

  return (
    <Card aria-labelledby="judul-penetap">
      <CardHeader
        id="judul-penetap"
        judul="Penetap gate"
        deskripsi="Satu orang memutuskan tiap gate. Paket yang sudah diajukan tetap memakai penetap saat diajukan."
      />
      <CardBody className="flex flex-col gap-4">
        <ul className="flex flex-col gap-3" aria-label="Penetap per gate">
          {daftar.map((k) => (
            <li key={k.jenis} className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border p-3">
              <div>
                <p className="font-semibold text-text">{LABEL_GATE[k.jenis]}</p>
                <p className="text-sm text-text-muted">Terakhir diubah {formatTanggalJam(k.diubah_pada)}</p>
              </div>
              {rektor ? (
                <label className="flex items-center gap-2 text-sm font-semibold text-text">
                  Penetap {LABEL_GATE[k.jenis]}
                  <Select
                    className="w-auto"
                    value={nilai(k.jenis, k.peran_penetap)}
                    onChange={(e) => setPilihan((p) => ({ ...p, [k.jenis]: e.target.value as "rektor" | "wr_akademik" }))}
                  >
                    <option value="rektor">Rektor</option>
                    <option value="wr_akademik">WR Akademik</option>
                  </Select>
                </label>
              ) : (
                <p className="text-[15px] font-semibold text-text">{LABEL_PENETAP[k.peran_penetap] ?? k.peran_penetap}</p>
              )}
            </li>
          ))}
        </ul>
        {galat && (
          <p role="alert" className="text-sm font-medium text-danger">
            {galat}
          </p>
        )}
        {rektor ? (
          <div>
            <Button onClick={simpan} disabled={berubah.length === 0} memproses={ubah.isPending}>
              Simpan penetap
            </Button>
          </div>
        ) : (
          <p className="text-sm text-text-muted">Hanya Rektor yang dapat mengubah penetap gate.</p>
        )}
      </CardBody>
    </Card>
  );
}
