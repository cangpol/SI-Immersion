import { Plus, Trash2 } from "lucide-react";
import type { SlotJadwal } from "../../api/presensi";
import { Button } from "../../components/ui/Button";
import { Input } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";

const NAMA_HARI = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];

/** Jadwal kerja untuk ringkasan: `Senin 08.00-17.00 · Selasa 08.00-12.00, 13.00-17.00`. */
export function ringkasJadwal(jadwal: SlotJadwal[] | null | undefined): string {
  if (!jadwal?.length) return "Belum ditetapkan";
  const perHari = new Map<number, string[]>();
  for (const s of [...jadwal].sort((a, b) => a.hari - b.hari || a.mulai.localeCompare(b.mulai))) {
    perHari.set(s.hari, [...(perHari.get(s.hari) ?? []), `${s.mulai.replace(":", ".")}-${s.selesai.replace(":", ".")}`]);
  }
  return [...perHari].map(([hari, jam]) => `${NAMA_HARI[hari - 1]} ${jam.join(", ")}`).join(" · ");
}

const SENIN_JUMAT: SlotJadwal[] = [1, 2, 3, 4, 5].map((hari) => ({ hari, mulai: "08:00", selesai: "17:00" }));

type Props = {
  nilai: SlotJadwal[];
  onUbah: (nilai: SlotJadwal[]) => void;
};

/**
 * Hari dan jam kerja (WIB) tempat mahasiswa boleh absen. Disalin beku ke Learning Agreement saat LA dibuat; mengubahnya
 * sesudah itu hanya lewat amandemen LA. Validasi akhir (jam, tumpang tindih) ada di server dan pesannya ditampilkan.
 */
export function JadwalKerja({ nilai, onUbah }: Props) {
  const ubah = (i: number, bagian: Partial<SlotJadwal>) => onUbah(nilai.map((s, n) => (n === i ? { ...s, ...bagian } : s)));
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="text-sm font-semibold text-text">Jadwal kerja (WIB)</legend>
      <p className="text-sm text-text-muted">
        Tombol absen mahasiswa hanya aktif pada hari dan jam ini. Kosongkan bila belum ditetapkan; tanpa jadwal, mahasiswa belum bisa absen.
      </p>
      {nilai.length === 0 ? (
        <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text-muted">Belum ada jam kerja.</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {nilai.map((s, i) => (
            <li key={i} className="grid grid-cols-[1fr_1fr_auto] items-end gap-2 sm:grid-cols-[1.3fr_1fr_1fr_auto]">
              <label className="col-span-3 flex flex-col gap-1 text-sm font-medium text-text sm:col-span-1">
                Hari
                <Select value={s.hari} aria-label={`Hari jam kerja ${i + 1}`} onChange={(e) => ubah(i, { hari: Number(e.target.value) })}>
                  {NAMA_HARI.map((n, h) => (
                    <option key={n} value={h + 1}>
                      {n}
                    </option>
                  ))}
                </Select>
              </label>
              <label className="flex flex-col gap-1 text-sm font-medium text-text">
                Mulai
                <Input type="time" value={s.mulai} aria-label={`Jam mulai ${i + 1}`} onChange={(e) => ubah(i, { mulai: e.target.value })} />
              </label>
              <label className="flex flex-col gap-1 text-sm font-medium text-text">
                Selesai
                <Input type="time" value={s.selesai} aria-label={`Jam selesai ${i + 1}`} onChange={(e) => ubah(i, { selesai: e.target.value })} />
              </label>
              <Button varian="ghost" aria-label={`Hapus jam kerja ${i + 1}`} onClick={() => onUbah(nilai.filter((_, n) => n !== i))}>
                <Trash2 className="size-4" aria-hidden="true" />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="flex flex-wrap gap-2">
        <Button varian="outline" onClick={() => onUbah([...nilai, { hari: 1, mulai: "08:00", selesai: "17:00" }])}>
          <Plus className="size-4" aria-hidden="true" />
          Tambah jam kerja
        </Button>
        <Button varian="ghost" onClick={() => onUbah(SENIN_JUMAT)}>
          Isi Senin sampai Jumat 08.00-17.00
        </Button>
      </div>
    </fieldset>
  );
}
