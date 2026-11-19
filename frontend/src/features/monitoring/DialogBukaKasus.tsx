import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useBukaKasus, type JenisKasus } from "../../api/monitoring";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { LABEL_JENIS_KASUS, PENANGGUNG_JAWAB_JENIS } from "./lencana";

const MAKS_JUDUL = 120;
const MAKS_URAIAN = 2000;

/**
 * Membuka kasus untuk satu berkas. Jenis hanya usulan: Staf Biro menetapkannya dan penanggung jawabnya saat triase.
 * Satu berkas hanya punya satu kasus berjalan per jenis; pesan server menjelaskan bila sudah ada.
 */
export function DialogBukaKasus({ berkasId, mahasiswa, onTutup }: { berkasId: string; mahasiswa?: string; onTutup: () => void }) {
  const buka = useBukaKasus(berkasId);
  const { tampilkan } = useToast();
  const navigasi = useNavigate();
  const [jenis, setJenis] = useState<JenisKasus>("akademik");
  const [judul, setJudul] = useState("");
  const [uraian, setUraian] = useState("");
  const [galat, setGalat] = useState<{ judul?: string; uraian?: string }>({});

  const kirim = () => {
    const g: typeof galat = {};
    if (!judul.trim()) g.judul = "Tulis judul singkat masalahnya, misalnya \"Sering tidak masuk tanpa kabar\".";
    if (!uraian.trim()) g.uraian = "Ceritakan masalahnya: apa yang terjadi, sejak kapan, dan apa yang sudah dicoba.";
    setGalat(g);
    if (g.judul || g.uraian) return;
    buka.mutate(
      { jenis, judul: judul.trim(), uraian: uraian.trim() },
      {
        onSuccess: (hasil) => {
          tampilkan({ judul: "Kasus dibuka", pesan: "Staf Biro akan menetapkan penanggung jawabnya dalam 2 hari kerja." });
          onTutup();
          navigasi(`/modul/monitoring/kasus/${hasil.id}`);
        },
      },
    );
  };

  return (
    <DialogForm
      judul="Laporkan masalah"
      deskripsi={`${mahasiswa ? `Untuk ${mahasiswa}. ` : ""}Staf Biro Immersion menetapkan jenis dan penanggung jawabnya. Kasus yang berisi hal pribadi hanya terlihat oleh pihak yang menanganinya.`}
      labelKirim="Laporkan"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={buka.isPending}
      galat={buka.isError ? pesanGalat(buka.error) : null}
    >
      <FormField label="Jenis masalah (usulan)" petunjuk={`Penanggung jawab menurut jenisnya: ${PENANGGUNG_JAWAB_JENIS[jenis]}.`}>
        {(p) => (
          <Select {...p} value={jenis} onChange={(e) => setJenis(e.target.value as JenisKasus)}>
            {(Object.keys(LABEL_JENIS_KASUS) as JenisKasus[]).map((j) => (
              <option key={j} value={j}>
                {LABEL_JENIS_KASUS[j]}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Judul" galat={galat.judul}>
        {(p) => <Input {...p} value={judul} maxLength={MAKS_JUDUL} onChange={(e) => setJudul(e.target.value)} />}
      </FormField>
      <FormField label="Uraian" galat={galat.uraian} petunjuk={`Paling banyak ${MAKS_URAIAN} karakter.`}>
        {(p) => <Textarea {...p} rows={5} maxLength={MAKS_URAIAN} value={uraian} onChange={(e) => setUraian(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}
