import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { formatRupiah } from "../../lib/format";

/** "Rp2.500.000" atau "2500000" menjadi 2500000; kosong menjadi null (belum diumumkan). Batasnya diperiksa server. */
export function uangSakuDariTeks(teks: string): number | null {
  const angka = teks.replace(/\D/g, "");
  return angka ? Number(angka) : null;
}

export function FieldUangSaku({ nilai, onUbah }: { nilai: string; onUbah: (n: string) => void }) {
  const n = uangSakuDariTeks(nilai);
  return (
    <FormField
      label="Uang saku per bulan (opsional)"
      petunjuk={n == null ? "Kosongkan bila belum diumumkan, isi 0 bila tidak ada. Mahasiswa melihatnya saat memilih lowongan." : `Tertulis: ${formatRupiah(n)} per bulan`}
    >
      {(p) => <Input {...p} inputMode="numeric" maxLength={15} value={nilai} onChange={(e) => onUbah(e.target.value)} />}
    </FormField>
  );
}
