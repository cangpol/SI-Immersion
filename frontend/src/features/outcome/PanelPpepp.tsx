import { ClipboardCheck, Lock } from "lucide-react";
import { useState } from "react";
import { LABEL_PENILAIAN, useEvaluasiPpepp, useSimpanPpepp, useTetapkanPpepp, type EvaluasiDto } from "../../api/outcome";
import { usePeriode } from "../../api/program";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { DialogTindakan, type SumberTindakan } from "./DialogTindakan";

type Isian = Record<string, { penilaian: string; catatan: string }>;

function awal(ev: EvaluasiDto): Isian {
  return Object.fromEntries(ev.butir.map((b) => [b.standar, { penilaian: b.penilaian ? String(b.penilaian) : "", catatan: b.catatan ?? "" }]));
}

function FormEvaluasi({ ev }: { ev: EvaluasiDto }) {
  const simpan = useSimpanPpepp(ev.periode_id);
  const tetapkan = useTetapkanPpepp(ev.periode_id);
  const { tampilkan } = useToast();
  const [isi, setIsi] = useState<Isian>(() => awal(ev));
  const [galat, setGalat] = useState<string>();
  const [konfirmasi, setKonfirmasi] = useState(false);
  const bisaTetapkan = ev.aksi_tersedia.includes("tetapkan");

  const kirim = () => {
    const butir = [];
    for (const b of ev.butir) {
      const x = isi[b.standar];
      if (!x || (!x.penilaian && !x.catatan.trim())) continue;
      if (!x.penilaian || !x.catatan.trim()) {
        setGalat(`Standar ${b.label}: isi penilaian dan catatan sekaligus, atau kosongkan keduanya.`);
        return;
      }
      butir.push({ standar: b.standar, penilaian: Number(x.penilaian), catatan: x.catatan.trim() });
    }
    if (butir.length === 0) {
      setGalat("Isi paling sedikit satu standar sebelum menyimpan.");
      return;
    }
    setGalat(undefined);
    simpan.mutate(butir, { onSuccess: () => tampilkan({ judul: "Evaluasi disimpan", pesan: "Tetapkan evaluasi setelah kelima standar terisi." }) });
  };

  return (
    <form
      noValidate
      aria-label="Isi evaluasi PPEPP"
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        kirim();
      }}
    >
      {ev.butir.map((b) => (
        <fieldset key={b.standar} className="grid gap-3 rounded-lg border border-border p-3 sm:grid-cols-[12rem_1fr]">
          <legend className="px-1 font-judul text-base font-bold text-text">{b.label}</legend>
          <FormField label={`Penilaian ${b.label}`}>
            {(p) => (
              <Select {...p} value={isi[b.standar]?.penilaian ?? ""} onChange={(e) => setIsi({ ...isi, [b.standar]: { ...isi[b.standar]!, penilaian: e.target.value } })}>
                <option value="">Pilih penilaian</option>
                {[1, 2, 3, 4].map((n) => (
                  <option key={n} value={n}>
                    {n} · {LABEL_PENILAIAN[n]}
                  </option>
                ))}
              </Select>
            )}
          </FormField>
          <FormField label={`Catatan ${b.label}`}>
            {(p) => <Textarea {...p} rows={2} maxLength={2000} value={isi[b.standar]?.catatan ?? ""} onChange={(e) => setIsi({ ...isi, [b.standar]: { ...isi[b.standar]!, catatan: e.target.value } })} />}
          </FormField>
        </fieldset>
      ))}
      {(galat || simpan.isError) && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {galat ?? pesanGalat(simpan.error)}
        </p>
      )}
      <div className="flex flex-col gap-2 sm:flex-row sm:justify-end">
        <Button type="submit" varian={bisaTetapkan ? "outline" : "primary"} memproses={simpan.isPending}>
          Simpan draf
        </Button>
        {bisaTetapkan && <Button onClick={() => setKonfirmasi(true)}>Tetapkan evaluasi</Button>}
      </div>
      <ConfirmDialog
        terbuka={konfirmasi}
        onTutup={() => setKonfirmasi(false)}
        judul="Tetapkan evaluasi PPEPP?"
        deskripsi="Setelah ditetapkan, isi evaluasi terkunci dan tidak dapat diubah. Evaluasi yang ditetapkan menjadi dasar tindakan perbaikan."
        labelKonfirmasi="Tetapkan"
        memproses={tetapkan.isPending}
        galat={tetapkan.isError ? pesanGalat(tetapkan.error) : null}
        onKonfirmasi={() => tetapkan.mutate(undefined, { onSuccess: () => setKonfirmasi(false) })}
      />
    </form>
  );
}

function BacaEvaluasi({ ev, bolehTindakan }: { ev: EvaluasiDto; bolehTindakan: boolean }) {
  const [sumber, setSumber] = useState<SumberTindakan>();
  return (
    <>
      <ul aria-label="Hasil evaluasi PPEPP" className="flex flex-col gap-3">
        {ev.butir.map((b) => (
          <li key={b.standar} className="rounded-lg border border-border p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="font-judul text-base font-bold text-text">{b.label}</h3>
              {b.penilaian ? <Lencana ikon={ClipboardCheck} nada={b.penilaian >= 3 ? "sukses" : b.penilaian === 2 ? "peringatan" : "bahaya"}>{`${b.penilaian} · ${LABEL_PENILAIAN[b.penilaian]}`}</Lencana> : <span className="text-sm text-text-muted">Belum diisi</span>}
            </div>
            {b.catatan && <p className="mt-1.5 whitespace-pre-wrap text-sm text-text">{b.catatan}</p>}
            {bolehTindakan && ev.id && ev.status === "ditetapkan" && (
              <div className="mt-2">
                <Button varian="outline" onClick={() => setSumber({ jenis: "ppepp", evaluasiId: ev.id!, standar: b.standar, label: `PPEPP ${ev.periode}, standar ${b.label}` })}>
                  Jadikan tindakan perbaikan
                </Button>
              </div>
            )}
          </li>
        ))}
      </ul>
      {sumber && <DialogTindakan sumber={sumber} periodeId={ev.periode_id} onTutup={() => setSumber(undefined)} />}
    </>
  );
}

/** Evaluasi PPEPP per periode. Hanya LPM yang mengisi dan menetapkan; peran lain membaca. */
export function PanelPpepp({ lpm }: { lpm: boolean }) {
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const terpilih = periode.data?.find((p) => p.id === dipilih) ?? periode.data?.[0];
  const ev = useEvaluasiPpepp(terpilih?.id);
  return (
    <Card aria-labelledby="judul-ppepp">
      <CardHeader id="judul-ppepp" judul="Evaluasi PPEPP" deskripsi="Penetapan, Pelaksanaan, Evaluasi, Pengendalian, dan Peningkatan program Immersion per periode. LPM mengisi dan menetapkan." />
      <CardBody className="flex flex-col gap-4">
        {periode.isPending ? (
          <p className="text-sm text-text-muted">Memuat periode…</p>
        ) : !terpilih ? (
          <EmptyState ikon={ClipboardCheck} judul="Belum ada periode" deskripsi="Evaluasi PPEPP dibuat per periode. Periode dibuat Biro Immersion di modul Program." />
        ) : (
          <>
            <div className="w-full sm:w-80">
              <FormField label="Periode (evaluasi PPEPP)">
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
            {ev.isPending ? (
              <p className="text-sm text-text-muted">Memuat evaluasi…</p>
            ) : ev.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(ev.error)}
              </p>
            ) : (
              <>
                {ev.data.status === "ditetapkan" && (
                  <p className="flex items-center gap-2 text-sm font-semibold text-success">
                    <Lock className="size-4" aria-hidden="true" />
                    Ditetapkan dan terkunci
                  </p>
                )}
                {ev.data.aksi_tersedia.includes("simpan") ? (
                  <FormEvaluasi key={`${ev.data.periode_id}-${ev.data.status}-${ev.dataUpdatedAt}`} ev={ev.data} />
                ) : ev.data.status === "belum_ada" ? (
                  <EmptyState ikon={ClipboardCheck} judul="Evaluasi periode ini belum diisi" deskripsi="LPM mengisi kelima standar PPEPP, lalu menetapkannya. Setelah itu temuan dapat dijadikan tindakan perbaikan." />
                ) : (
                  <BacaEvaluasi ev={ev.data} bolehTindakan={lpm} />
                )}
              </>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
