import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, Lock, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { klien } from "../../api/klien";
import { useAturan, useBolehKelolaProgram } from "../../api/program";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatDesimal, formatTanggalJam } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";

type Isi = components["schemas"]["IsiAturan"];
type Frekuensi = components["schemas"]["Frekuensi"];

const FREKUENSI: Array<{ nilai: Frekuensi; label: string }> = [
  { nilai: "mingguan", label: "Mingguan" },
  { nilai: "dua_mingguan", label: "Dua mingguan" },
  { nilai: "bulanan", label: "Bulanan" },
  { nilai: "sekali", label: "Sekali" },
];

type Isian = {
  ipk: string;
  sks: string;
  semester: string;
  dokumen: string;
  templat: string;
  laporan: Array<{ nama: string; frekuensi: Frekuensi }>;
  rubrik: Array<{ nama: string; bobot: string; penilai: "dosen" | "mentor" }>;
};

/** Angka dengan koma atau titik desimal; kosong berarti tidak diisi. */
function angka(teks: string): number | undefined {
  const t = teks.trim().replace(",", ".");
  return t === "" ? undefined : Number(t);
}

function dariIsi(i: Isi): Isian {
  const s = i.syarat_eligibilitas;
  return {
    ipk: s?.ipk_minimum != null ? formatDesimal(s.ipk_minimum) : "",
    sks: s?.sks_lulus_minimum != null ? String(s.sks_lulus_minimum) : "",
    semester: s?.semester_minimum != null ? String(s.semester_minimum) : "",
    dokumen: (i.dokumen_wajib ?? []).join(", "),
    templat: i.templat_la ?? "",
    laporan: (i.jenis_laporan ?? []).map((l) => ({ nama: l.nama, frekuensi: l.frekuensi })),
    rubrik: (i.rubrik ?? []).map((r) => ({ nama: r.nama, bobot: String(r.bobot).replace(".", ","), penilai: r.penilai ?? "dosen" })),
  };
}

function keIsi(f: Isian): Isi {
  return {
    syarat_eligibilitas: {
      ipk_minimum: angka(f.ipk) ?? null,
      sks_lulus_minimum: angka(f.sks) ?? null,
      semester_minimum: angka(f.semester) ?? null,
    },
    dokumen_wajib: f.dokumen.split(/[,\n]/).map((d) => d.trim()).filter(Boolean),
    templat_la: f.templat.trim() || null,
    jenis_laporan: f.laporan.map((l) => ({ nama: l.nama.trim(), frekuensi: l.frekuensi })),
    rubrik: f.rubrik.map((r) => ({ nama: r.nama.trim(), bobot: angka(r.bobot) ?? 0, penilai: r.penilai })),
  };
}

const KEMBALI = (
  <Link to="/modul/program" className={kelasButton("ghost", "-ml-3 w-fit")}>
    <ArrowLeft className="size-4" aria-hidden="true" />
    Kembali ke Program
  </Link>
);

export function HalamanAturan() {
  const { id = "" } = useParams();
  const aturan = useAturan(id);
  if (aturan.isPending) {
    return (
      <p role="status" className="text-sm text-text-muted">
        Memuat Aturan Skema…
      </p>
    );
  }
  if (aturan.isError) {
    return (
      <div className="flex flex-col gap-3">
        {KEMBALI}
        <p role="alert" className="font-medium text-danger">
          {pesanGalat(aturan.error)}
        </p>
      </div>
    );
  }
  // Isian awal diambil sekali dari server; key menyegarkan formulir bila aturan berpindah.
  return <FormAturan key={aturan.data.id} id={id} data={aturan.data} />;
}

function FormAturan({ id, data }: { id: string; data: components["schemas"]["AturanDto"] }) {
  const kelola = useBolehKelolaProgram();
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [f, setF] = useState<Isian>(() => dariIsi(data.isi));

  const simpan = useMutation({
    mutationFn: async (isi: Isi) =>
      pastikan(await klien.PUT("/api/aturan-skema/{id}", { params: { path: { id } }, body: isi })),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["aturan", id] });
      await klienKueri.invalidateQueries({ queryKey: ["program"] });
      tampilkan({ judul: "Aturan Skema disimpan" });
    },
  });

  const terkunci = !!data.dikunci_pada;
  const bisaUbah = kelola && !terkunci;
  const jumlahBobot = f.rubrik.reduce((n, r) => n + (angka(r.bobot) ?? 0), 0);
  const ubah = (p: Partial<Isian>) => setF({ ...f, ...p });

  return (
    <div className="flex flex-col gap-6">
      {KEMBALI}
      <h1 className="text-2xl font-extrabold text-navy">Aturan Skema versi {data.versi}</h1>

      {terkunci && (
        <p role="status" className="flex items-start gap-2 rounded-kartu border border-border bg-card p-4 text-sm text-text">
          <Lock className="mt-0.5 size-4 shrink-0 text-text-muted" aria-hidden="true" />
          <span>
            Aturan ini dikunci pada {formatTanggalJam(data.dikunci_pada!)} karena Gate Program Readiness telah lolos, sehingga satu
            angkatan tidak punya dua versi aturan. Untuk mengubahnya, buka Program periode berikutnya dan salin aturan ini sebagai versi baru.
          </span>
        </p>
      )}

      <form
        className="flex flex-col gap-6"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          simpan.mutate(keIsi(f));
        }}
      >
        <fieldset disabled={!bisaUbah} className="contents">
          <Card aria-labelledby="judul-syarat">
            <CardHeader id="judul-syarat" judul="Syarat eligibilitas" deskripsi="Dibaca otomatis saat Kaprodi memvalidasi pendaftaran. Kosongkan bila tidak ada batas." />
            <CardBody className="grid gap-4 sm:grid-cols-3">
              <FormField label="IPK minimum" petunjuk="0 sampai 4, mis. 2,75">
                {(p) => <Input {...p} inputMode="decimal" value={f.ipk} onChange={(e) => ubah({ ipk: e.target.value })} />}
              </FormField>
              <FormField label="SKS lulus minimum" petunjuk="Hanya untuk memperketat; tidak boleh di bawah batas universitas. Kosong = memakai batas universitas.">
                {(p) => <Input {...p} inputMode="numeric" value={f.sks} onChange={(e) => ubah({ sks: e.target.value })} />}
              </FormField>
              <FormField label="Semester minimum">
                {(p) => <Input {...p} inputMode="numeric" value={f.semester} onChange={(e) => ubah({ semester: e.target.value })} />}
              </FormField>
            </CardBody>
          </Card>

          <Card aria-labelledby="judul-dokumen">
            <CardHeader id="judul-dokumen" judul="Dokumen wajib dan templat LA" />
            <CardBody className="flex flex-col gap-4">
              <FormField label="Jenis dokumen wajib" petunjuk="Pisahkan dengan koma. Huruf kecil dan garis bawah, mis. cv, portofolio, proposal_usaha">
                {(p) => <Input {...p} value={f.dokumen} onChange={(e) => ubah({ dokumen: e.target.value })} />}
              </FormField>
              <FormField label="Templat Learning Agreement">
                {(p) => <Textarea {...p} rows={5} value={f.templat} onChange={(e) => ubah({ templat: e.target.value })} />}
              </FormField>
            </CardBody>
          </Card>

          <Card aria-labelledby="judul-laporan">
            <CardHeader id="judul-laporan" judul="Jenis laporan dan frekuensi" />
            <CardBody className="flex flex-col gap-3">
              {f.laporan.length === 0 && <p className="text-sm text-text-muted">Belum ada jenis laporan.</p>}
              {f.laporan.map((l, i) => (
                <div key={i} className="grid gap-3 sm:grid-cols-[1fr_12rem_auto] sm:items-end">
                  <FormField label={`Nama laporan ${i + 1}`}>
                    {(p) => (
                      <Input {...p} value={l.nama} onChange={(e) => ubah({ laporan: f.laporan.map((x, j) => (j === i ? { ...x, nama: e.target.value } : x)) })} />
                    )}
                  </FormField>
                  <FormField label="Frekuensi">
                    {(p) => (
                      <Select {...p} value={l.frekuensi} onChange={(e) => ubah({ laporan: f.laporan.map((x, j) => (j === i ? { ...x, frekuensi: e.target.value as Frekuensi } : x)) })}>
                        {FREKUENSI.map((o) => (
                          <option key={o.nilai} value={o.nilai}>
                            {o.label}
                          </option>
                        ))}
                      </Select>
                    )}
                  </FormField>
                  <Button varian="ghost" aria-label={`Hapus laporan ${i + 1}`} onClick={() => ubah({ laporan: f.laporan.filter((_, j) => j !== i) })}>
                    <Trash2 className="size-4" aria-hidden="true" />
                  </Button>
                </div>
              ))}
              <Button varian="outline" className="w-fit" onClick={() => ubah({ laporan: [...f.laporan, { nama: "", frekuensi: "mingguan" }] })}>
                <Plus className="size-4" aria-hidden="true" />
                Tambah jenis laporan
              </Button>
            </CardBody>
          </Card>

          <Card aria-labelledby="judul-rubrik">
            <CardHeader id="judul-rubrik" judul="Rubrik dan bobot penilaian" deskripsi="Bila diisi, seluruh bobot harus berjumlah tepat 100." />
            <CardBody className="flex flex-col gap-3">
              {f.rubrik.length === 0 && <p className="text-sm text-text-muted">Belum ada komponen rubrik.</p>}
              {f.rubrik.map((r, i) => (
                <div key={i} className="grid gap-3 sm:grid-cols-[1fr_8rem_11rem_auto] sm:items-end">
                  <FormField label={`Komponen ${i + 1}`}>
                    {(p) => <Input {...p} value={r.nama} onChange={(e) => ubah({ rubrik: f.rubrik.map((x, j) => (j === i ? { ...x, nama: e.target.value } : x)) })} />}
                  </FormField>
                  <FormField label="Bobot (%)">
                    {(p) => <Input {...p} inputMode="decimal" value={r.bobot} onChange={(e) => ubah({ rubrik: f.rubrik.map((x, j) => (j === i ? { ...x, bobot: e.target.value } : x)) })} />}
                  </FormField>
                  <FormField label="Diisi oleh">
                    {(p) => (
                      <Select {...p} value={r.penilai} onChange={(e) => ubah({ rubrik: f.rubrik.map((x, j) => (j === i ? { ...x, penilai: e.target.value as "dosen" | "mentor" } : x)) })}>
                        <option value="dosen">Dosen Pembimbing</option>
                        <option value="mentor">Mentor Mitra</option>
                      </Select>
                    )}
                  </FormField>
                  <Button varian="ghost" aria-label={`Hapus komponen ${i + 1}`} onClick={() => ubah({ rubrik: f.rubrik.filter((_, j) => j !== i) })}>
                    <Trash2 className="size-4" aria-hidden="true" />
                  </Button>
                </div>
              ))}
              <div className="flex flex-wrap items-center gap-3">
                <Button varian="outline" onClick={() => ubah({ rubrik: [...f.rubrik, { nama: "", bobot: "", penilai: "dosen" as const }] })}>
                  <Plus className="size-4" aria-hidden="true" />
                  Tambah komponen
                </Button>
                {f.rubrik.length > 0 && (
                  <p className={Math.abs(jumlahBobot - 100) < 0.01 ? "text-sm font-semibold text-success" : "text-sm font-semibold text-warning"} role="status">
                    Jumlah bobot: {formatDesimal(jumlahBobot, 0 + (Number.isInteger(jumlahBobot) ? 0 : 2))} dari 100
                  </p>
                )}
              </div>
            </CardBody>
          </Card>
        </fieldset>

        {simpan.isError && (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(simpan.error)}
          </p>
        )}
        {bisaUbah && (
          <div>
            <Button type="submit" memproses={simpan.isPending}>
              Simpan Aturan Skema
            </Button>
          </div>
        )}
      </form>
    </div>
  );
}
