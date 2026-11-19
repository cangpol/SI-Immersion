import { CircleCheck, ClipboardCheck, Hourglass } from "lucide-react";
import { useState } from "react";
import { useKirimJawaban, useTugasSurvei, LABEL_JENIS, type ButirJawaban, type TugasSurvei } from "../../api/outcome";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { Lencana } from "../../components/ui/Lencana";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

type Isian = Record<string, { skala?: number; pilihan?: string; teks?: string }>;

function Pilihan({ nama, nilai, label, dipilih, onPilih }: { nama: string; nilai: string; label: string; dipilih: boolean; onPilih: () => void }) {
  return (
    <label className="flex min-h-11 cursor-pointer items-center gap-2 rounded-lg border border-border px-3 text-[15px] text-text has-[:checked]:border-primary has-[:checked]:bg-surface">
      <input type="radio" name={nama} value={nilai} checked={dipilih} onChange={onPilih} className="size-4 accent-primary" />
      {label}
    </label>
  );
}

function DialogIsi({ tugas, onTutup }: { tugas: TugasSurvei; onTutup: () => void }) {
  const kirim = useKirimJawaban(tugas.instrumen_id, tugas.berkas_id);
  const { tampilkan } = useToast();
  const [isi, setIsi] = useState<Isian>({});
  const [galat, setGalat] = useState<string | null>(null);

  const ubah = (id: string, bagian: Isian[string]) => setIsi((s) => ({ ...s, [id]: bagian }));
  const proses = () => {
    const butir: ButirJawaban[] = [];
    for (const q of tugas.pertanyaan) {
      const j = isi[q.id] ?? {};
      const teks = j.teks?.trim();
      const terisi = q.tipe === "skala" ? j.skala !== undefined : q.tipe === "pilihan" ? !!j.pilihan : !!teks;
      if (!terisi) {
        if (q.wajib) {
          setGalat(`Jawab dulu pertanyaan wajib: "${q.teks}"`);
          return;
        }
        continue;
      }
      butir.push({ pertanyaan_id: q.id, skala: q.tipe === "skala" ? j.skala : undefined, pilihan: q.tipe === "pilihan" ? j.pilihan : undefined, teks: q.tipe === "teks" ? teks : undefined });
    }
    setGalat(null);
    kirim.mutate(butir, {
      onSuccess: () => {
        tampilkan({ judul: "Jawaban terkirim", pesan: "Terima kasih. Jawaban tidak dapat diubah setelah dikirim." });
        onTutup();
      },
    });
  };
  return (
    <DialogForm
      judul={tugas.judul}
      deskripsi={`Untuk ${tugas.mahasiswa} (${tugas.nim}). Jawaban dikirim sekali dan tidak dapat diubah.`}
      labelKirim="Kirim jawaban"
      onTutup={onTutup}
      onKirim={proses}
      memproses={kirim.isPending}
      galat={galat ?? (kirim.isError ? pesanGalat(kirim.error) : null)}
    >
      {tugas.pertanyaan.map((q) => (
        <fieldset key={q.id} className="flex flex-col gap-2">
          <legend className="mb-1 text-sm font-semibold text-text">
            {q.urutan}. {q.teks}
            {q.wajib ? <span className="text-danger"> *</span> : <span className="font-normal text-text-muted"> (opsional)</span>}
          </legend>
          {q.tipe === "skala" && (
            <div className="grid grid-cols-5 gap-2" role="radiogroup" aria-label={q.teks}>
              {[1, 2, 3, 4, 5].map((n) => (
                <Pilihan key={n} nama={q.id} nilai={String(n)} label={String(n)} dipilih={isi[q.id]?.skala === n} onPilih={() => ubah(q.id, { skala: n })} />
              ))}
              <p className="col-span-5 text-xs text-text-muted">1 = sangat tidak puas, 5 = sangat puas</p>
            </div>
          )}
          {q.tipe === "pilihan" &&
            q.opsi.map((o) => <Pilihan key={o} nama={q.id} nilai={o} label={o} dipilih={isi[q.id]?.pilihan === o} onPilih={() => ubah(q.id, { pilihan: o })} />)}
          {q.tipe === "teks" && (
            <Textarea aria-label={q.teks} maxLength={2000} value={isi[q.id]?.teks ?? ""} onChange={(e) => ubah(q.id, { teks: e.target.value })} />
          )}
        </fieldset>
      ))}
    </DialogForm>
  );
}

/** Survei yang menunggu pengguna ini (mahasiswa: survei dan tracer; PIC Mitra: survei mitra). */
export function PanelResponden() {
  const tugas = useTugasSurvei();
  const [dibuka, setDibuka] = useState<TugasSurvei | null>(null);
  return (
    <Card aria-labelledby="judul-survei-saya">
      <CardHeader id="judul-survei-saya" judul="Survei untuk Anda" deskripsi="Pendapat Anda dipakai untuk memperbaiki program Immersion periode berikutnya." />
      <CardBody>
        {tugas.isPending ? (
          <p className="text-sm text-text-muted">Memuat survei…</p>
        ) : tugas.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(tugas.error)}
          </p>
        ) : tugas.data.length === 0 ? (
          <EmptyState ikon={ClipboardCheck} judul="Belum ada survei untuk Anda" deskripsi="Survei dibuka setelah pelaksanaan Immersion selesai, dan tracer study setelah nilai direkognisi. Undangannya dikirim lewat email." />
        ) : (
          <ul className="flex flex-col gap-2" aria-label="Daftar survei">
            {tugas.data.map((t) => (
              <li key={`${t.instrumen_id}-${t.berkas_id}`} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border px-3 py-2">
                <div>
                  <p className="text-[15px] font-semibold text-text">{t.judul}</p>
                  <p className="text-sm text-text-muted">
                    {LABEL_JENIS[t.jenis] ?? t.jenis} · {t.mahasiswa} ({t.nim})
                  </p>
                </div>
                {t.sudah_diisi ? (
                  <Lencana ikon={CircleCheck} nada="sukses">
                    Sudah diisi
                  </Lencana>
                ) : (
                  <div className="flex flex-wrap items-center gap-2">
                    <Lencana ikon={Hourglass} nada="peringatan">
                      Menunggu jawaban
                    </Lencana>
                    <Button aria-label={`Isi survei ${t.judul} ${t.mahasiswa}`} onClick={() => setDibuka(t)}>
                      Isi survei
                    </Button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
      </CardBody>
      {dibuka && <DialogIsi tugas={dibuka} onTutup={() => setDibuka(null)} />}
    </Card>
  );
}
