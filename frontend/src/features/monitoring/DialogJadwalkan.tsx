import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useDaftarMitra } from "../../api/mitra";
import { useCalonPetugas, useJadwalkanKunjungan } from "../../api/monitoring";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

const LABEL_PERAN_PETUGAS: Record<string, string> = {
  staf_biro_immersion: "Staf Biro",
  dosen_pembimbing: "Dosen Pembimbing berkas",
};

/**
 * Menjadwalkan kunjungan, hanya Staf Biro. Tujuannya satu berkas (`berkasId` diberikan dari konteks) atau satu mitra
 * (dipilih dari daftar mitra). Petugas dipilih dari calon yang disediakan server; ubah jadwal berarti batalkan lalu buat baru.
 */
export function DialogJadwalkan({ berkasId, nama, onTutup }: { berkasId?: string; nama?: string; onTutup: () => void }) {
  const jadwalkan = useJadwalkanKunjungan();
  const { tampilkan } = useToast();
  const navigasi = useNavigate();
  const mitra = useDaftarMitra({ halaman: 1, ukuran: 100, cari: "" });
  const calon = useCalonPetugas(berkasId, true);
  const [mitraId, setMitraId] = useState("");
  const [petugasId, setPetugasId] = useState("");
  const [tanggal, setTanggal] = useState("");
  const [tujuan, setTujuan] = useState("");
  const [galat, setGalat] = useState<Record<string, string>>({});

  const kirim = () => {
    const g: Record<string, string> = {};
    if (!berkasId && !mitraId) g.mitra = "Pilih mitra yang akan dikunjungi.";
    if (!tanggal) g.tanggal = "Pilih tanggal kunjungan, hari ini atau sesudahnya.";
    if (!petugasId) g.petugas = "Pilih petugas yang akan melakukan kunjungan.";
    if (!tujuan.trim()) g.tujuan = "Tulis tujuan kunjungan secara singkat.";
    setGalat(g);
    if (Object.keys(g).length) return;
    jadwalkan.mutate(
      { berkas_id: berkasId ?? null, mitra_id: berkasId ? null : mitraId, tanggal, petugas_id: petugasId, tujuan: tujuan.trim() },
      {
        onSuccess: (k) => {
          tampilkan({ judul: "Kunjungan dijadwalkan", pesan: "Petugas dan pihak yang dikunjungi diberi tahu." });
          onTutup();
          navigasi(`/modul/monitoring/kunjungan/${k.id}`);
        },
      },
    );
  };

  return (
    <DialogForm
      judul="Jadwalkan kunjungan"
      deskripsi={berkasId ? `Kunjungan ke mahasiswa${nama ? ` ${nama}` : ""}.` : "Kunjungan ke mitra. Mentor dan PIC mitra itu diberi tahu jadwalnya."}
      labelKirim="Jadwalkan"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={jadwalkan.isPending}
      galat={jadwalkan.isError ? pesanGalat(jadwalkan.error) : calon.isError ? pesanGalat(calon.error) : null}
    >
      {!berkasId && (
        <FormField label="Mitra" galat={galat.mitra}>
          {(p) => (
            <Select {...p} value={mitraId} onChange={(e) => setMitraId(e.target.value)}>
              <option value="">Pilih mitra</option>
              {mitra.data?.mitra.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.nama}
                </option>
              ))}
            </Select>
          )}
        </FormField>
      )}
      <FormField label="Tanggal" galat={galat.tanggal} petunjuk="Hari ini atau sesudahnya (menurut jam server).">
        {(p) => <Input {...p} type="date" value={tanggal} onChange={(e) => setTanggal(e.target.value)} />}
      </FormField>
      <FormField label="Petugas" galat={galat.petugas} petunjuk="Yang menyelesaikan kunjungan dan mengisi berita acara.">
        {(p) => (
          <Select {...p} value={petugasId} onChange={(e) => setPetugasId(e.target.value)} disabled={calon.isPending}>
            <option value="">{calon.isPending ? "Memuat petugas…" : "Pilih petugas"}</option>
            {calon.data?.map((c) => (
              <option key={c.id} value={c.id}>
                {c.nama} ({LABEL_PERAN_PETUGAS[c.peran] ?? c.peran})
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Tujuan" galat={galat.tujuan}>
        {(p) => <Textarea {...p} rows={3} maxLength={500} value={tujuan} onChange={(e) => setTujuan(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}
