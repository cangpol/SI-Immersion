import { useState } from "react";
import { useBuatTindakan, useKetercapaianCpl } from "../../api/outcome";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

export type SumberTindakan =
  | { jenis: "ppepp"; evaluasiId: string; standar: "penetapan" | "pelaksanaan" | "evaluasi" | "pengendalian" | "peningkatan"; label: string }
  | { jenis: "survei"; instrumenId: string; label: string };

/**
 * Satu-satunya pintu membuat tindakan perbaikan: dari standar PPEPP yang sudah ditetapkan (LPM) atau dari hasil
 * survei (Biro Immersion). Yang dikirim hanya sumber, temuan, sasaran, prodi (untuk M1), dan tenggat; pemilik dan
 * periode sasaran ditentukan server.
 */
export function DialogTindakan({ sumber, periodeId, onTutup }: { sumber: SumberTindakan; periodeId: string; onTutup: () => void }) {
  const buat = useBuatTindakan();
  const { tampilkan } = useToast();
  // Prodi untuk M1 diambil dari prodi yang punya CPL pada periode ini (tidak ada daftar prodi terpisah).
  const cpl = useKetercapaianCpl(periodeId, undefined);
  const prodi = [...new Map((cpl.data?.baris ?? []).map((b) => [b.prodi_id, b.prodi])).entries()];
  const [temuan, setTemuan] = useState("");
  const [sasaran, setSasaran] = useState<"m1" | "m2">("m2");
  const [prodiId, setProdiId] = useState("");
  const [tenggat, setTenggat] = useState("");
  const [galat, setGalat] = useState<string>();

  const kirim = () => {
    if (!temuan.trim()) return setGalat("Tulis temuan yang akan diperbaiki, mis. apa yang rendah dan di mana.");
    if (sasaran === "m1" && !prodiId) return setGalat("Pilih prodi: Kaprodi prodi itu yang mengerjakan tindakan M1.");
    if (!tenggat) return setGalat("Pilih tenggat penyelesaian.");
    setGalat(undefined);
    buat.mutate(
      {
        ...(sumber.jenis === "ppepp" ? { sumber: "ppepp" as const, evaluasi_id: sumber.evaluasiId, standar: sumber.standar } : { sumber: "survei" as const, instrumen_id: sumber.instrumenId }),
        temuan: temuan.trim(),
        sasaran,
        prodi_id: sasaran === "m1" ? prodiId : null,
        tenggat,
      },
      {
        onSuccess: () => {
          tampilkan({ judul: "Tindakan perbaikan dibuat", pesan: "Pemilik sasaran akan melihatnya di daftar tindakan." });
          onTutup();
        },
      },
    );
  };

  return (
    <DialogForm judul="Jadikan tindakan perbaikan" deskripsi={`Sumber: ${sumber.label}.`} labelKirim="Buat tindakan" onTutup={onTutup} onKirim={kirim} memproses={buat.isPending} galat={galat ?? (buat.isError ? pesanGalat(buat.error) : null)}>
      <FormField label="Temuan">{(p) => <Textarea {...p} rows={3} maxLength={2000} value={temuan} onChange={(e) => setTemuan(e.target.value)} />}</FormField>
      <FormField label="Sasaran" petunjuk="M1: kurikulum dan CPL, dikerjakan Kaprodi. M2: desain program dan aturan skema, dikerjakan Biro Layanan Immersion.">
        {(p) => (
          <Select {...p} value={sasaran} onChange={(e) => setSasaran(e.target.value as "m1" | "m2")}>
            <option value="m2">M2 Desain Program dan Aturan Skema</option>
            <option value="m1">M1 Kurikulum dan Kebijakan</option>
          </Select>
        )}
      </FormField>
      {sasaran === "m1" && (
        <FormField label="Prodi pemilik" petunjuk={prodi.length === 0 ? "Belum ada prodi dengan CPL pada periode ini; pilih sasaran M2 atau isi CPL prodi lebih dulu." : undefined}>
          {(p) => (
            <Select {...p} value={prodiId} onChange={(e) => setProdiId(e.target.value)}>
              <option value="">Pilih prodi</option>
              {prodi.map(([id, nama]) => (
                <option key={id} value={id}>
                  {nama}
                </option>
              ))}
            </Select>
          )}
        </FormField>
      )}
      <FormField label="Tenggat" petunjuk="Harus setelah hari ini.">
        {(p) => <Input {...p} type="date" value={tenggat} onChange={(e) => setTenggat(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}
