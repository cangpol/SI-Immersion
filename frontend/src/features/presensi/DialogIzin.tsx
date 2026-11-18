import { lazy, Suspense, useState } from "react";
import { useIzinBukti, useIzinLokasi } from "../../api/presensi";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

const PetaTitik = lazy(() => import("../mitra/PetaTitik"));

type Jenis = "lokasi_lain" | "sakit" | "izin";

const angka = (t: string): number | null => {
  const n = Number(t.trim().replace(",", "."));
  return t.trim() !== "" && Number.isFinite(n) ? n : null;
};

/**
 * Pengajuan izin. Izin Lokasi Lain diajukan SEBELUM hari kerjanya dan membawa lokasi pembanding; Sakit dan Izin membawa
 * bukti. Aturan tanggalnya ditegakkan server dan pesannya ditampilkan apa adanya. Keputusannya hanya di Mentor Mitra.
 */
export function DialogIzin({ berkasId, onTutup }: { berkasId: string; onTutup: () => void }) {
  const { tampilkan } = useToast();
  const lokasiLain = useIzinLokasi(berkasId);
  const bukti = useIzinBukti(berkasId);
  const [jenis, setJenis] = useState<Jenis>("lokasi_lain");
  const [tanggal, setTanggal] = useState("");
  const [keterangan, setKeterangan] = useState("");
  const [lokasiNama, setLokasiNama] = useState("");
  const [lat, setLat] = useState("");
  const [lng, setLng] = useState("");
  const [radius, setRadius] = useState("100");
  const [berkas, setBerkas] = useState<File | null>(null);
  const [galat, setGalat] = useState<string>();

  const proses = jenis === "lokasi_lain" ? lokasiLain : bukti;
  const latitude = angka(lat);
  const longitude = angka(lng);
  const adaKoordinat = latitude !== null && longitude !== null && Math.abs(latitude) <= 90 && Math.abs(longitude) <= 180;

  const kirim = () => {
    if (!tanggal) return setGalat("Pilih tanggalnya.");
    if (!keterangan.trim()) return setGalat("Isi keterangan singkat keperluan izin.");
    const selesai = () => {
      tampilkan({ judul: "Izin diajukan", pesan: "Mentor Mitra akan memutuskannya." });
      onTutup();
    };
    if (jenis === "lokasi_lain") {
      if (!lokasiNama.trim()) return setGalat("Isi nama tempat kerja Anda hari itu, misalnya nama kantor klien.");
      if (!adaKoordinat) return setGalat("Tandai lokasinya di peta atau isi garis lintang dan bujur dengan benar.");
      const r = angka(radius);
      if (r === null || !Number.isInteger(r)) return setGalat("Radius ditulis dalam meter, antara 10 dan 5000.");
      setGalat(undefined);
      lokasiLain.mutate(
        { tanggal, keterangan: keterangan.trim(), lokasi_nama: lokasiNama.trim(), latitude: latitude!, longitude: longitude!, radius_m: r },
        { onSuccess: selesai },
      );
      return;
    }
    if (!berkas) return setGalat("Lampirkan buktinya (surat dokter atau bukti lain, PDF, PNG, atau JPEG).");
    setGalat(undefined);
    bukti.mutate({ jenis, tanggal, keterangan: keterangan.trim(), bukti: berkas }, { onSuccess: selesai });
  };

  return (
    <DialogForm
      judul="Ajukan izin"
      deskripsi="Izin diputuskan Mentor Mitra. Tidak ada absen susulan lewat jalur lain, jadi ajukan izin pada jalurnya."
      labelKirim="Ajukan izin"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={proses.isPending}
      galat={galat ?? (proses.isError ? pesanGalat(proses.error) : null)}
    >
      <FormField label="Jenis izin">
        {(p) => (
          <Select {...p} value={jenis} onChange={(e) => setJenis(e.target.value as Jenis)}>
            <option value="lokasi_lain">Izin lokasi lain (bekerja di tempat lain)</option>
            <option value="sakit">Sakit</option>
            <option value="izin">Izin</option>
          </Select>
        )}
      </FormField>
      <FormField
        label="Tanggal"
        petunjuk={
          jenis === "lokasi_lain"
            ? "Diajukan sebelum hari kerjanya: pilih tanggal sesudah hari ini."
            : "Hari ini, atau paling jauh 3 hari ke belakang."
        }
      >
        {(p) => <Input {...p} type="date" value={tanggal} onChange={(e) => setTanggal(e.target.value)} />}
      </FormField>
      <FormField label="Keterangan">
        {(p) => <Textarea {...p} rows={2} maxLength={500} value={keterangan} onChange={(e) => setKeterangan(e.target.value)} />}
      </FormField>
      {jenis === "lokasi_lain" ? (
        <>
          <FormField label="Nama tempat kerja">{(p) => <Input {...p} value={lokasiNama} maxLength={150} onChange={(e) => setLokasiNama(e.target.value)} />}</FormField>
          <div className="grid grid-cols-2 gap-3">
            <FormField label="Garis lintang">{(p) => <Input {...p} inputMode="decimal" value={lat} onChange={(e) => setLat(e.target.value)} />}</FormField>
            <FormField label="Garis bujur">{(p) => <Input {...p} inputMode="decimal" value={lng} onChange={(e) => setLng(e.target.value)} />}</FormField>
          </div>
          <FormField label="Radius (meter)" petunjuk="Antara 10 dan 5000. Absen hari itu dibandingkan dengan lokasi ini.">
            {(p) => <Input {...p} inputMode="numeric" value={radius} onChange={(e) => setRadius(e.target.value)} />}
          </FormField>
          <div className="flex flex-col gap-1.5">
            <p className="text-sm text-text-muted">Atau ketuk lokasinya di peta. Peta tidak bisa dipakai dengan papan ketik; isi koordinat di atas bila perlu.</p>
            <Suspense fallback={<p className="text-sm text-text-muted">Memuat peta…</p>}>
              <PetaTitik
                titik={
                  adaKoordinat
                    ? [{ id: "izin", nama: lokasiNama || "Lokasi izin", latitude: latitude!, longitude: longitude!, radius_m: angka(radius) ?? 100, terverifikasi: true }]
                    : []
                }
                onKlik={(a, b) => {
                  setLat(String(a));
                  setLng(String(b));
                }}
                tinggi="h-56"
              />
            </Suspense>
          </div>
        </>
      ) : (
        <FormField label="Bukti" petunjuk="Surat dokter atau bukti lain. PDF, PNG, atau JPEG, maksimal 5 MB. Bukti hanya dilihat Mentor, Dosen Pembimbing, dan Biro Immersion.">
          {(p) => <Input {...p} type="file" accept="application/pdf,image/png,image/jpeg" onChange={(e) => setBerkas(e.target.files?.[0] ?? null)} />}
        </FormField>
      )}
    </DialogForm>
  );
}
