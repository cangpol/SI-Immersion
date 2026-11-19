import { ChartColumn } from "lucide-react";
import { useState } from "react";
import { useRekapSurvei, type InstrumenDto } from "../../api/outcome";
import { Button } from "../../components/ui/Button";
import { DialogTindakan } from "./DialogTindakan";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "./TabelBatang";

const koma = (n: number) => n.toLocaleString("id-ID", { maximumFractionDigits: 2 });

/**
 * Hasil agregat satu instrumen. Server menyembunyikan angka bila respondennya kurang dari minimal (pagar anonimitas);
 * di sini hanya ditampilkan apa adanya, lengkap dengan alasannya.
 */
export function HasilSurvei({ instrumen, bolehTindakan = false }: { instrumen: InstrumenDto; bolehTindakan?: boolean }) {
  const [dialog, setDialog] = useState(false);
  const [buka, setBuka] = useState(false);
  const rekap = useRekapSurvei(instrumen.id, buka);
  return (
    <div className="flex flex-col gap-3">
      <div>
        <Button varian="outline" aria-expanded={buka} onClick={() => setBuka((b) => !b)}>
          <ChartColumn className="size-4" aria-hidden="true" />
          {buka ? "Sembunyikan hasil" : "Lihat hasil"}
        </Button>
        {bolehTindakan && (
          <Button varian="outline" className="ml-2" onClick={() => setDialog(true)}>
            Jadikan tindakan perbaikan
          </Button>
        )}
      </div>
      {dialog && <DialogTindakan sumber={{ jenis: "survei", instrumenId: instrumen.id, label: `${instrumen.judul} (${instrumen.periode})` }} periodeId={instrumen.periode_id} onTutup={() => setDialog(false)} />}
      {buka &&
        (rekap.isPending ? (
          <p className="text-sm text-text-muted">Memuat hasil…</p>
        ) : rekap.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(rekap.error)}
          </p>
        ) : !rekap.data.cukup ? (
          <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text">
            Belum cukup responden: {rekap.data.responden} dari minimal {rekap.data.minimal}. Hasil disembunyikan agar jawaban seseorang tidak dapat ditebak.
          </p>
        ) : (
          <div className="flex flex-col gap-4" aria-label={`Hasil ${instrumen.judul}`} role="group">
            <p className="text-sm text-text-muted">{rekap.data.responden} responden.</p>
            {rekap.data.pertanyaan.map((p) => (
              <section key={p.id} aria-label={`Hasil pertanyaan ${p.urutan}`}>
                <h4 className="mb-1 text-[15px] font-semibold text-text">
                  {p.urutan}. {p.teks}
                </h4>
                {!p.cukup ? (
                  <p className="text-sm text-text-muted">
                    Dijawab {p.jumlah} orang; disembunyikan karena kurang dari {rekap.data.minimal}.
                  </p>
                ) : p.tipe === "teks" ? (
                  <p className="text-sm text-text-muted">{p.jumlah} jawaban teks. Isinya tidak ditampilkan untuk menjaga kerahasiaan responden.</p>
                ) : (
                  <>
                    {p.rata != null && <p className="mb-1 text-sm text-text-muted">Rata-rata {koma(p.rata)} dari 5 ({p.jumlah} jawaban).</p>}
                    {p.persen_positif != null && <p className="mb-1 text-sm font-semibold text-text">{koma(p.persen_positif)}% bekerja atau melanjutkan studi.</p>}
                    <TabelBatang
                      keterangan={`Sebaran jawaban pertanyaan ${p.urutan}`}
                      kolomLabel={p.tipe === "skala" ? "Skor" : "Pilihan"}
                      kolomNilai="Jawaban"
                      maks={Math.max(1, ...p.sebaran.map((s) => s.jumlah))}
                      baris={p.sebaran.map((s) => ({ label: s.label, nilai: s.jumlah, teks: `${s.jumlah} (${koma((s.jumlah * 100) / p.jumlah)}%)` }))}
                    />
                  </>
                )}
              </section>
            ))}
          </div>
        ))}
    </div>
  );
}
