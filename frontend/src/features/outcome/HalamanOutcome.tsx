import { useSaya } from "../../api/kueri";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { PanelCpl } from "./PanelCpl";
import { PanelKelola } from "./PanelKelola";
import { PanelPpepp } from "./PanelPpepp";
import { PanelTindakan } from "./PanelTindakan";
import { PanelResponden } from "./PanelResponden";

/**
 * Modul Outcome (M9): ketercapaian CPL, survei mahasiswa, survei mitra, tracer study, evaluasi PPEPP (LPM), dan tindakan perbaikan. Biro Layanan Immersion
 * menyusun dan membuka instrumen serta mengatur ambang CPL; LPM dan pimpinan membaca; mahasiswa dan PIC Mitra menjawab. Jenis responden dan kelayakannya dihitung server.
 */
export function HalamanOutcome() {
  const saya = useSaya();
  if (saya.data && !saya.data.menu.includes("outcome")) return <HalamanModul kode="outcome" />;
  const responden = punyaPeran(saya.data, "mahasiswa", "pic_mitra");
  const kelola = punyaPeran(saya.data, "staf_biro_immersion", "kepala_biro_immersion");
  const baca = kelola || punyaPeran(saya.data, "lpm", "wr_akademik", "rektor");
  const cpl = baca || punyaPeran(saya.data, "kaprodi", "dekan");
  const lpm = punyaPeran(saya.data, "lpm");
  const tindakan = baca || punyaPeran(saya.data, "kaprodi");
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Outcome</h1>
      <p className="mb-4 text-sm text-text-muted">Ketercapaian CPL, survei kepuasan, dan tracer study untuk memperbaiki program Immersion.</p>
      <div className="flex flex-col gap-4">
        {responden && <PanelResponden />}
        {cpl && <PanelCpl bolehAtur={kelola} />}
        {baca && <PanelPpepp lpm={lpm} />}
        {tindakan && <PanelTindakan />}
        {baca && <PanelKelola boleh={kelola} />}
      </div>
    </div>
  );
}
