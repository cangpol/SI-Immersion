import { useState } from "react";
import type { BerkasCoret, DetailPaket } from "../../api/gate";
import { DialogForm } from "../../components/ui/DialogForm";
import { Input } from "../../components/ui/Input";

type Berkas = DetailPaket["berkas"][number];

/**
 * Penetap memutuskan paket. Nama yang tidak disetujui dicoret dengan alasan tertulis; sisanya dipindahkan sekaligus
 * oleh server dalam satu transaksi. Klien hanya mengirim aksi dan daftar coret, tidak pernah status atau nomor SK.
 */
export function DialogTetapkan({
  berkas,
  memproses,
  galat,
  onTutup,
  onTetapkan,
}: {
  berkas: Berkas[];
  memproses: boolean;
  galat: string | null;
  onTutup: () => void;
  onTetapkan: (coret: BerkasCoret[]) => void;
}) {
  const [dicoret, setDicoret] = useState<Record<string, string>>({});
  const [galatLokal, setGalatLokal] = useState<string>();
  const jumlahCoret = Object.keys(dicoret).length;

  return (
    <DialogForm
      judul="Tetapkan paket gate"
      deskripsi={`Penetapan memindahkan status ${berkas.length - jumlahCoret} berkas sekaligus dan menerbitkan nomor SK. Centang nama yang dicoret dan tulis alasannya; keputusan tidak dapat diubah setelah ditetapkan.`}
      labelKirim="Tetapkan paket"
      onTutup={onTutup}
      memproses={memproses}
      galat={galatLokal ?? galat}
      onKirim={() => {
        const tanpaAlasan = Object.entries(dicoret).find(([, alasan]) => alasan.trim() === "");
        if (tanpaAlasan) {
          const nama = berkas.find((b) => b.berkas_id === tanpaAlasan[0])?.mahasiswa ?? "berkas ini";
          setGalatLokal(`Tulis alasan pencoretan untuk ${nama}. Alasan tercatat di riwayat berkas.`);
          return;
        }
        setGalatLokal(undefined);
        onTetapkan(Object.entries(dicoret).map(([berkas_id, alasan]) => ({ berkas_id, alasan: alasan.trim() })));
      }}
    >
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-semibold text-text">Coret dari keputusan (opsional)</legend>
        <ul className="flex max-h-72 flex-col gap-2 overflow-y-auto" aria-label="Berkas dalam paket">
          {berkas.map((b) => {
            const dicentang = b.berkas_id in dicoret;
            return (
              <li key={b.berkas_id} className="rounded-lg border border-border p-2">
                <label className="flex min-h-11 cursor-pointer items-center gap-3 text-[15px] text-text">
                  <input
                    type="checkbox"
                    className="size-5 shrink-0 accent-primary"
                    checked={dicentang}
                    onChange={(e) =>
                      setDicoret((d) => {
                        const baru = { ...d };
                        if (e.target.checked) baru[b.berkas_id] = "";
                        else delete baru[b.berkas_id];
                        return baru;
                      })
                    }
                  />
                  <span>
                    Coret {b.mahasiswa} <span className="text-text-muted">({b.nim})</span>
                  </span>
                </label>
                {dicentang && (
                  <Input
                    className="mt-2"
                    aria-label={`Alasan pencoretan ${b.mahasiswa}`}
                    placeholder="Alasan pencoretan"
                    maxLength={1000}
                    value={dicoret[b.berkas_id] ?? ""}
                    onChange={(e) => setDicoret((d) => ({ ...d, [b.berkas_id]: e.target.value }))}
                  />
                )}
              </li>
            );
          })}
        </ul>
      </fieldset>
    </DialogForm>
  );
}
