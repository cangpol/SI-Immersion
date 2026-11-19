import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useAjukanKoreksi, type SemesterPenilaian } from "../../api/asesmen";
import { Button } from "../../components/ui/Button";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { angka } from "./lencana";

type Baris = { kunci: string; skor: string };

/**
 * Kaprodi mengajukan perubahan skor pada nilai yang sudah terposting. Yang dikirim hanya semester, komponen, skor yang
 * seharusnya, dan alasan; nilai berbobot dan dampak ke nilai akhir dihitung server dan tampil di halaman koreksi.
 */
export function DialogAjukanKoreksi({ berkasId, semester, onTutup }: { berkasId: string; semester: SemesterPenilaian[]; onTutup: () => void }) {
  const ajukan = useAjukanKoreksi(berkasId);
  const navigasi = useNavigate();
  const { tampilkan } = useToast();
  const pilihan = semester.flatMap((s) => s.komponen.map((k) => ({ kunci: `${s.semester}|${k.nama}`, label: `Semester ${s.semester} · ${k.nama} (skor sekarang ${angka(k.skor)})` })));
  const [alasan, setAlasan] = useState("");
  const [baris, setBaris] = useState<Baris[]>([{ kunci: pilihan[0]?.kunci ?? "", skor: "" }]);
  const [galat, setGalat] = useState<string>();

  const kirim = () => {
    if (!alasan.trim()) return setGalat("Tulis alasan koreksi, mis. kesalahan input skor beserta buktinya.");
    const perubahan = [];
    for (const b of baris) {
      const n = Number(b.skor.trim().replace(",", "."));
      if (!b.kunci || b.skor.trim() === "" || !Number.isFinite(n) || n < 0 || n > 100) {
        return setGalat("Setiap perubahan butuh komponen dan skor yang seharusnya, angka 0 sampai 100.");
      }
      const [s, komponen] = b.kunci.split("|");
      perubahan.push({ semester: Number(s), komponen: komponen ?? "", skor: n });
    }
    setGalat(undefined);
    ajukan.mutate(
      { alasan: alasan.trim(), perubahan },
      {
        onSuccess: (k) => {
          tampilkan({ judul: "Koreksi diajukan", pesan: "Menunggu keputusan BAA." });
          onTutup();
          navigasi(`/modul/asesmen/koreksi/${k.id}`);
        },
      },
    );
  };

  return (
    <DialogForm
      judul="Ajukan Koreksi Nilai"
      deskripsi="Nilai sudah terposting ke SIAKAD. Sebut skor yang seharusnya; BAA yang memutus. Nilai akhir baru dihitung otomatis."
      labelKirim="Ajukan koreksi"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={ajukan.isPending}
      galat={galat ?? (ajukan.isError ? pesanGalat(ajukan.error) : null)}
    >
      <FormField label="Alasan koreksi">{(p) => <Textarea {...p} rows={3} maxLength={2000} value={alasan} onChange={(e) => setAlasan(e.target.value)} />}</FormField>
      {baris.map((b, i) => (
        <div key={i} className="flex flex-col gap-2 rounded-lg border border-border p-3">
          <FormField label={`Komponen ${i + 1}`}>
            {(p) => (
              <Select {...p} value={b.kunci} onChange={(e) => setBaris(baris.map((x, j) => (j === i ? { ...x, kunci: e.target.value } : x)))}>
                {pilihan.map((o) => (
                  <option key={o.kunci} value={o.kunci}>
                    {o.label}
                  </option>
                ))}
              </Select>
            )}
          </FormField>
          <FormField label={`Skor yang seharusnya, komponen ${i + 1}`}>
            {(p) => <Input {...p} inputMode="decimal" value={b.skor} onChange={(e) => setBaris(baris.map((x, j) => (j === i ? { ...x, skor: e.target.value } : x)))} />}
          </FormField>
          {baris.length > 1 && (
            <Button varian="ghost" onClick={() => setBaris(baris.filter((_, j) => j !== i))}>
              Hapus komponen {i + 1}
            </Button>
          )}
        </div>
      ))}
      <Button varian="outline" onClick={() => setBaris([...baris, { kunci: pilihan[0]?.kunci ?? "", skor: "" }])}>
        Tambah komponen
      </Button>
    </DialogForm>
  );
}
