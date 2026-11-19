import { CircleCheck, ClipboardList, Lock, Trash2 } from "lucide-react";
import { useState } from "react";
import {
  LABEL_JENIS,
  useBukaInstrumen,
  useBuatInstrumen,
  useHapusPertanyaan,
  useInstrumen,
  useTambahPertanyaan,
  type InstrumenDto,
} from "../../api/outcome";
import { usePeriode } from "../../api/program";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HasilSurvei } from "./HasilSurvei";

const JENIS = ["mahasiswa", "mitra", "tracer"] as const;
const LABEL_TIPE: Record<string, string> = { skala: "Skala 1 sampai 5", pilihan: "Pilihan", teks: "Teks bebas" };
const baris = (t: string) => t.split("\n").map((s) => s.trim()).filter(Boolean);

function FormInstrumen({ periodeId, ada }: { periodeId: string; ada: string[] }) {
  const buat = useBuatInstrumen();
  const { tampilkan } = useToast();
  const sisa = JENIS.filter((j) => !ada.includes(j));
  const [jenis, setJenis] = useState("");
  const [judul, setJudul] = useState("");
  const [galat, setGalat] = useState<string>();
  if (sisa.length === 0) return null;
  const pilih = sisa.includes(jenis as (typeof JENIS)[number]) ? jenis : (sisa[0] ?? "");
  return (
    <form
      noValidate
      className="grid gap-3 sm:grid-cols-[14rem_1fr_auto] sm:items-start"
      onSubmit={(e) => {
        e.preventDefault();
        if (!judul.trim()) return setGalat("Tulis judul instrumen, mis. Survei kepuasan mahasiswa.");
        setGalat(undefined);
        buat.mutate(
          { periode_id: periodeId, jenis: pilih, judul: judul.trim() },
          {
            onSuccess: () => {
              setJudul("");
              tampilkan({ judul: "Instrumen dibuat", pesan: "Tambahkan pertanyaan, lalu buka instrumen." });
            },
          },
        );
      }}
    >
      <FormField label="Jenis survei">
        {(p) => (
          <Select {...p} value={pilih} onChange={(e) => setJenis(e.target.value)}>
            {sisa.map((j) => (
              <option key={j} value={j}>
                {LABEL_JENIS[j]}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Judul" galat={galat}>
        {(p) => <Input {...p} maxLength={150} value={judul} onChange={(e) => setJudul(e.target.value)} />}
      </FormField>
      <div className="sm:pt-[1.625rem]">
        <Button type="submit" varian="outline" memproses={buat.isPending}>
          Buat instrumen
        </Button>
      </div>
      {buat.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger sm:col-span-3">
          {pesanGalat(buat.error)}
        </p>
      )}
    </form>
  );
}

function FormPertanyaan({ instrumen }: { instrumen: InstrumenDto }) {
  const tambah = useTambahPertanyaan(instrumen.id);
  const [teks, setTeks] = useState("");
  const [tipe, setTipe] = useState("skala");
  const [wajib, setWajib] = useState(true);
  const [opsi, setOpsi] = useState("");
  const [positif, setPositif] = useState("");
  const [galat, setGalat] = useState<string>();
  return (
    <form
      noValidate
      className="flex flex-col gap-3 rounded-lg border border-dashed border-border p-3"
      aria-label={`Tambah pertanyaan ${instrumen.judul}`}
      onSubmit={(e) => {
        e.preventDefault();
        if (!teks.trim()) return setGalat("Tulis teks pertanyaan.");
        if (tipe === "pilihan" && baris(opsi).length < 2) return setGalat("Pertanyaan pilihan memerlukan paling sedikit 2 opsi, satu per baris.");
        setGalat(undefined);
        tambah.mutate(
          { teks: teks.trim(), tipe, wajib, opsi: tipe === "pilihan" ? baris(opsi) : [], opsi_positif: tipe === "pilihan" ? baris(positif) : [] },
          {
            onSuccess: () => {
              setTeks("");
              setOpsi("");
              setPositif("");
            },
          },
        );
      }}
    >
      <FormField label="Teks pertanyaan" galat={galat}>
        {(p) => <Input {...p} maxLength={500} value={teks} onChange={(e) => setTeks(e.target.value)} />}
      </FormField>
      <div className="grid gap-3 sm:grid-cols-2">
        <FormField label="Tipe jawaban">
          {(p) => (
            <Select {...p} value={tipe} onChange={(e) => setTipe(e.target.value)}>
              {Object.entries(LABEL_TIPE).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </Select>
          )}
        </FormField>
        <label className="flex min-h-11 items-center gap-2 self-end text-[15px] text-text">
          <input type="checkbox" className="size-4 accent-primary" checked={wajib} onChange={(e) => setWajib(e.target.checked)} />
          Wajib dijawab
        </label>
      </div>
      {tipe === "pilihan" && (
        <>
          <FormField label="Opsi (satu per baris)">{(p) => <Textarea {...p} value={opsi} onChange={(e) => setOpsi(e.target.value)} />}</FormField>
          {instrumen.jenis === "tracer" && (
            <FormField label="Opsi yang dihitung bekerja atau lanjut studi" petunjuk="Tulis persis seperti di daftar opsi, satu per baris. Indikator tracer dihitung dari pertanyaan ini.">
              {(p) => <Textarea {...p} value={positif} onChange={(e) => setPositif(e.target.value)} />}
            </FormField>
          )}
        </>
      )}
      <div>
        <Button type="submit" varian="outline" memproses={tambah.isPending}>
          Tambah pertanyaan
        </Button>
      </div>
      {tambah.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(tambah.error)}
        </p>
      )}
    </form>
  );
}

function KartuInstrumen({ i, bolehTindakan }: { i: InstrumenDto; bolehTindakan: boolean }) {
  const buka = useBukaInstrumen();
  const hapus = useHapusPertanyaan();
  const { tampilkan } = useToast();
  const draf = !i.dibuka_pada;
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-border p-4">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h3 className="font-judul text-base font-bold text-text">{i.judul}</h3>
          <p className="text-sm text-text-muted">
            {LABEL_JENIS[i.jenis] ?? i.jenis}
            {i.dibuka_pada ? ` · dibuka ${formatTanggal(i.dibuka_pada)} · ${i.jumlah_jawaban} jawaban` : ""}
          </p>
        </div>
        {draf ? (
          <Lencana ikon={ClipboardList} nada="netral">
            Draf
          </Lencana>
        ) : (
          <Lencana ikon={CircleCheck} nada="sukses">
            Dibuka
          </Lencana>
        )}
      </div>
      {i.pertanyaan.length === 0 ? (
        <p className="text-sm text-text-muted">Belum ada pertanyaan. Tambahkan paling sedikit satu pertanyaan sebelum instrumen dibuka.</p>
      ) : (
        <ol className="flex flex-col gap-1" aria-label={`Pertanyaan ${i.judul}`}>
          {i.pertanyaan.map((q) => (
            <li key={q.id} className="flex items-start justify-between gap-2 text-[15px] text-text">
              <span>
                {q.urutan}. {q.teks} <span className="text-sm text-text-muted">({LABEL_TIPE[q.tipe] ?? q.tipe}
                {q.opsi.length ? `: ${q.opsi.join(", ")}` : ""}
                {q.wajib ? "" : ", opsional"})</span>
              </span>
              {i.boleh_ubah && (
                <Button varian="ghost" aria-label={`Hapus pertanyaan ${q.urutan}`} disabled={hapus.isPending} onClick={() => hapus.mutate(q.id)}>
                  <Trash2 className="size-4" aria-hidden="true" />
                </Button>
              )}
            </li>
          ))}
        </ol>
      )}
      {!draf && (
        <p className="flex items-center gap-1.5 text-sm text-text-muted">
          <Lock className="size-4" aria-hidden="true" />
          Pertanyaan terkunci agar semua jawaban memakai pertanyaan yang sama.
        </p>
      )}
      {!draf && <HasilSurvei instrumen={i} bolehTindakan={bolehTindakan} />}
      {i.boleh_ubah && <FormPertanyaan instrumen={i} />}
      {i.aksi_tersedia.includes("buka") && (
        <div>
          <Button
            memproses={buka.isPending}
            onClick={() => buka.mutate(i.id, { onSuccess: () => tampilkan({ judul: "Instrumen dibuka", pesan: "Responden menerima undangan dan pengingat otomatis." }) })}
          >
            Buka instrumen
          </Button>
          {buka.isError && (
            <p role="alert" className="mt-2 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {pesanGalat(buka.error)}
            </p>
          )}
        </div>
      )}
    </li>
  );
}

/** Instrumen survei per periode. Biro menyusun dan membuka; LPM hanya membaca. */
export function PanelKelola({ boleh }: { boleh: boolean }) {
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const periodeId = dipilih || periode.data?.[0]?.id;
  const instrumen = useInstrumen(periodeId, true);
  return (
    <Card aria-labelledby="judul-instrumen">
      <CardHeader id="judul-instrumen" judul="Instrumen survei" deskripsi="Satu instrumen per jenis per periode. Setelah dibuka, pertanyaannya terkunci." />
      <CardBody className="flex flex-col gap-4">
        {periode.isPending ? (
          <p className="text-sm text-text-muted">Memuat periode…</p>
        ) : !periodeId ? (
          <EmptyState ikon={ClipboardList} judul="Belum ada periode" deskripsi="Instrumen survei disusun per periode. Buat periode di modul Program terlebih dahulu." />
        ) : (
          <>
            <div className="w-full sm:w-80">
              <FormField label="Periode">
                {(p) => (
                  <Select {...p} value={periodeId} onChange={(e) => setDipilih(e.target.value)}>
                    {periode.data?.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            {boleh && instrumen.data && <FormInstrumen periodeId={periodeId} ada={instrumen.data.map((i) => i.jenis)} />}
            {instrumen.isPending ? (
              <p className="text-sm text-text-muted">Memuat instrumen…</p>
            ) : instrumen.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(instrumen.error)}
              </p>
            ) : instrumen.data.length === 0 ? (
              <EmptyState
                ikon={ClipboardList}
                judul="Belum ada instrumen pada periode ini"
                deskripsi={boleh ? "Pilih jenis survei dan judul di atas, lalu tambahkan pertanyaannya." : "Biro Layanan Immersion menyusun instrumen. Hubungi Biro bila periode ini seharusnya sudah punya survei."}
              />
            ) : (
              <ul className="flex flex-col gap-3" aria-label="Daftar instrumen">
                {instrumen.data.map((i) => (
                  <KartuInstrumen key={i.id} i={i} bolehTindakan={boleh} />
                ))}
              </ul>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
