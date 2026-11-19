import { useState } from "react";
import { useSaya } from "../../api/kueri";
import { useAmbang, useAturAmbang, type AmbangDto } from "../../api/monitoring";
import { usePeriode } from "../../api/program";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { NavMonitoring } from "./NavMonitoring";
import { punyaPeran } from "./peran";

type Isian = { logbook: string; nilai: string; hadir: string };

const RENTANG = {
  logbook: { min: 1, maks: 10, label: "Logbook yang tertinggal", petunjuk: "Peringatan bila jumlah logbook yang lewat tenggat dan belum diajukan mencapai angka ini (1 sampai 10)." },
  nilai: { min: 1, maks: 100, label: "Nilai formatif minimal", petunjuk: "Peringatan bila nilai formatif terbaru dari Mentor di bawah angka ini (1 sampai 100)." },
  hadir: { min: 1, maks: 100, label: "Kehadiran minimal (%)", petunjuk: "Peringatan bila kehadiran tervalidasi di bawah angka ini (1 sampai 100). Dinilai setelah 5 hari kerja." },
} as const;

function FormAmbang({ periodeId, ambang, boleh }: { periodeId: string; ambang: AmbangDto; boleh: boolean }) {
  const atur = useAturAmbang(periodeId);
  const { tampilkan } = useToast();
  const [isian, setIsian] = useState<Isian>({
    logbook: String(ambang.logbook_telat_maks),
    nilai: String(ambang.nilai_formatif_min),
    hadir: String(ambang.kehadiran_min_persen),
  });
  const [galat, setGalat] = useState<Partial<Record<keyof Isian, string>>>({});

  const kirim = () => {
    const g: typeof galat = {};
    const angka: Record<keyof Isian, number> = { logbook: 0, nilai: 0, hadir: 0 };
    (Object.keys(RENTANG) as (keyof Isian)[]).forEach((k) => {
      const n = Number(isian[k].trim());
      const r = RENTANG[k];
      if (isian[k].trim() === "" || !Number.isInteger(n) || n < r.min || n > r.maks) g[k] = `${r.label} harus berupa angka bulat ${r.min} sampai ${r.maks}.`;
      angka[k] = n;
    });
    setGalat(g);
    if (Object.keys(g).length) return;
    atur.mutate(
      { logbook_telat_maks: angka.logbook, nilai_formatif_min: angka.nilai, kehadiran_min_persen: angka.hadir },
      { onSuccess: () => tampilkan({ judul: "Ambang tersimpan", pesan: "Berlaku langsung pada peringatan berikutnya. Perubahan tercatat di audit." }) },
    );
  };

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        kirim();
      }}
    >
      {ambang.bawaan ? (
        <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text-muted">Belum diatur untuk periode ini; nilai bawaan berlaku.</p>
      ) : (
        ambang.diubah_pada && <p className="text-sm text-text-muted">Terakhir diubah {formatTanggalJam(ambang.diubah_pada)}.</p>
      )}
      {(Object.keys(RENTANG) as (keyof Isian)[]).map((k) => (
        <FormField key={k} label={RENTANG[k].label} petunjuk={RENTANG[k].petunjuk} galat={galat[k]}>
          {(p) => <Input {...p} inputMode="numeric" disabled={!boleh} value={isian[k]} onChange={(e) => setIsian({ ...isian, [k]: e.target.value })} />}
        </FormField>
      ))}
      {atur.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(atur.error)}
        </p>
      )}
      {boleh ? (
        <Button type="submit" memproses={atur.isPending} className="w-full sm:w-auto sm:self-start">
          Simpan ambang
        </Button>
      ) : (
        <p className="text-sm text-text-muted">Hanya Kepala Biro Layanan Immersion yang dapat mengubah ambang. Anda dapat melihatnya.</p>
      )}
    </form>
  );
}

/** Ambang peringatan dini per periode. Kepala Biro mengubah; Staf dan Kaprodi membaca. */
export function HalamanAmbang() {
  const saya = useSaya();
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const periodeId = dipilih || periode.data?.[0]?.id;
  const ambang = useAmbang(periodeId);
  const boleh = punyaPeran(saya.data, "kepala_biro_immersion");

  if (saya.data && !saya.data.menu.includes("monitoring")) return <HalamanModul kode="monitoring" />;

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Monitoring</h1>
      <p className="mb-4 text-sm text-text-muted">Kasus, kunjungan, dan peringatan dini selama pelaksanaan Immersion.</p>
      <NavMonitoring />
      <Card>
        <CardHeader judul="Ambang peringatan dini" deskripsi="Diatur per periode, jadi satu angkatan tidak pernah punya dua ambang." />
        <CardBody className="flex flex-col gap-4">
          {periode.isPending ? (
            <p className="text-sm text-text-muted">Memuat periode…</p>
          ) : periode.isError ? (
            <p role="alert" className="text-sm font-medium text-danger">
              {pesanGalat(periode.error)}
            </p>
          ) : periode.data.length === 0 ? (
            <p className="text-sm text-text-muted">Belum ada periode. Ambang diatur setelah Biro membuat periode di modul Program.</p>
          ) : (
            <>
              <div className="w-full sm:w-72">
                <FormField label="Periode">
                  {(p) => (
                    <Select {...p} value={periodeId ?? ""} onChange={(e) => setDipilih(e.target.value)}>
                      {periode.data.map((x) => (
                        <option key={x.id} value={x.id}>
                          {x.nama}
                        </option>
                      ))}
                    </Select>
                  )}
                </FormField>
              </div>
              {ambang.isPending ? (
                <p className="text-sm text-text-muted">Memuat ambang…</p>
              ) : ambang.isError ? (
                <p role="alert" className="text-sm font-medium text-danger">
                  {pesanGalat(ambang.error)}
                </p>
              ) : (
                <FormAmbang key={`${periodeId}:${ambang.dataUpdatedAt}`} periodeId={periodeId!} ambang={ambang.data} boleh={boleh} />
              )}
            </>
          )}
        </CardBody>
      </Card>
    </div>
  );
}
