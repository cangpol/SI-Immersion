import { useSaya } from "../../api/kueri";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { PanelKelola } from "./PanelKelola";
import { PanelResponden } from "./PanelResponden";

/**
 * Modul Outcome (M9). Irisan ini: survei mahasiswa, survei mitra, dan tracer study. Biro Layanan Immersion menyusun dan
 * membuka instrumen, LPM membaca, mahasiswa dan PIC Mitra menjawab. Jenis responden dan kelayakannya dihitung server.
 */
export function HalamanOutcome() {
  const saya = useSaya();
  if (saya.data && !saya.data.menu.includes("outcome")) return <HalamanModul kode="outcome" />;
  const responden = punyaPeran(saya.data, "mahasiswa", "pic_mitra");
  const kelola = punyaPeran(saya.data, "staf_biro_immersion", "kepala_biro_immersion");
  const baca = kelola || punyaPeran(saya.data, "lpm");
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Outcome</h1>
      <p className="mb-4 text-sm text-text-muted">Survei kepuasan dan tracer study untuk memperbaiki program Immersion.</p>
      <div className="flex flex-col gap-4">
        {responden && <PanelResponden />}
        {baca && <PanelKelola boleh={kelola} />}
      </div>
    </div>
  );
}
