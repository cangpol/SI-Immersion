import { Target } from "lucide-react";
import { useState } from "react";
import { useKetercapaianCpl, useUbahAmbangCpl, type PeriodeDto } from "../../api/outcome";
import { usePeriode } from "../../api/program";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "./TabelBatang";

const koma = (n: number) => n.toLocaleString("id-ID", { maximumFractionDigits: 2 });

function FormAmbang({ periode }: { periode: PeriodeDto }) {
  const ubah = useUbahAmbangCpl(periode);
  const { tampilkan } = useToast();
  const [nilai, setNilai] = useState(String(periode.ambang_cpl).replace(".", ","));
  const [galat, setGalat] = useState<string>();
  return (
    <form
      noValidate
      className="grid gap-3 sm:grid-cols-[12rem_auto] sm:items-start"
      onSubmit={(e) => {
        e.preventDefault();
        const n = Number(nilai.trim().replace(",", "."));
        if (nilai.trim() === "" || !Number.isFinite(n) || n < 1 || n > 100) return setGalat("Ambang berupa angka 1 sampai 100. Contoh: 55 untuk nilai huruf C.");
        setGalat(undefined);
        ubah.mutate(n, { onSuccess: () => tampilkan({ judul: "Ambang disimpan", pesan: `CPL tercapai bila nilai akhir minimal ${koma(n)}.` }) });
      }}
    >
      <FormField label="Ambang ketercapaian (nilai akhir)" galat={galat}>
        {(p) => <Input {...p} inputMode="decimal" value={nilai} onChange={(e) => setNilai(e.target.value)} />}
      </FormField>
      <div className="sm:pt-[1.625rem]">
        <Button type="submit" varian="outline" memproses={ubah.isPending}>
          Simpan ambang
        </Button>
      </div>
      {ubah.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger sm:col-span-2">
          {pesanGalat(ubah.error)}
        </p>
      )}
    </form>
  );
}

/** Ketercapaian CPL per prodi dari nilai yang sudah diposting. Biro mengatur ambangnya; peran lain hanya membaca. */
export function PanelCpl({ bolehAtur }: { bolehAtur: boolean }) {
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const terpilih = periode.data?.find((p) => p.id === dipilih) ?? periode.data?.[0];
  const cpl = useKetercapaianCpl(terpilih?.id, undefined);
  const prodi = [...new Set(cpl.data?.baris.map((b) => b.prodi) ?? [])];
  return (
    <Card aria-labelledby="judul-cpl">
      <CardHeader id="judul-cpl" judul="Ketercapaian CPL" deskripsi="Dihitung dari nilai akhir yang sudah diposting ke SIAKAD. CPL dianggap tercapai bila nilai akhir mahasiswa mencapai ambang periode." />
      <CardBody className="flex flex-col gap-4">
        {periode.isPending ? (
          <p className="text-sm text-text-muted">Memuat periode…</p>
        ) : !terpilih ? (
          <EmptyState ikon={Target} judul="Belum ada periode" deskripsi="Ketercapaian CPL dihitung per periode. Periode dibuat Biro Immersion di modul Program." />
        ) : (
          <>
            <div className="w-full sm:w-80">
              <FormField label="Periode (ketercapaian CPL)">
                {(p) => (
                  <Select {...p} value={terpilih.id} onChange={(e) => setDipilih(e.target.value)}>
                    {periode.data?.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            {bolehAtur ? <FormAmbang key={`${terpilih.id}-${terpilih.ambang_cpl}`} periode={terpilih} /> : <p className="text-sm text-text-muted">Ambang ketercapaian: nilai akhir minimal {koma(terpilih.ambang_cpl)}.</p>}
            {cpl.isPending ? (
              <p className="text-sm text-text-muted">Memuat ketercapaian CPL…</p>
            ) : cpl.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(cpl.error)}
              </p>
            ) : cpl.data.baris.length === 0 ? (
              <EmptyState ikon={Target} judul="Belum ada CPL" deskripsi="CPL diisi Kaprodi di pemetaan SKS prodi. Setelah ada mahasiswa yang direkognisi, ketercapaiannya muncul di sini." />
            ) : (
              prodi.map((nama) => (
                <section key={nama} aria-label={`CPL ${nama}`}>
                  <h3 className="mb-2 font-judul text-base font-bold text-text">{nama}</h3>
                  <TabelBatang
                    keterangan={`Ketercapaian CPL ${nama}`}
                    kolomLabel="CPL"
                    kolomNilai="Tercapai"
                    baris={cpl.data.baris
                      .filter((b) => b.prodi === nama)
                      .map((b) => ({
                        label: b.kode,
                        nilai: b.persen ?? null,
                        teks: `${koma(b.persen ?? 0)}% (${b.tercapai} dari ${b.peserta})${b.rata_nilai != null ? `, rata-rata ${koma(b.rata_nilai)}` : ""}`,
                      }))}
                  />
                </section>
              ))
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
