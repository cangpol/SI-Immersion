import { useState } from "react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";

export type AksiUtama = { label: string; judulDialog: string; deskripsi: string };

type Props = {
  /** Aksi maju (konfirmasi, validasi, periksa, terima); kosong bila Anda tidak punya giliran maju. */
  utama?: AksiUtama;
  bolehKembalikan: boolean;
  memproses: boolean;
  galat?: string;
  onUtama: () => Promise<void>;
  onKembalikan: (alasan: string) => Promise<void>;
  /** Penjelasan bila tidak ada tindakan untuk Anda. */
  tanpaTindakan: string;
};

/**
 * Tombol pemeriksa: satu aksi utama (primary) dan Kembalikan dengan alasan wajib. Tombol hanya muncul bila server
 * mengizinkan (flag `boleh_*`), tetapi server tetap memeriksa peran, urutan, dan cakupan di setiap permintaan.
 */
export function PanelAksiPemeriksa({ utama, bolehKembalikan, memproses, galat, onUtama, onKembalikan, tanpaTindakan }: Props) {
  const [dialogUtama, setDialogUtama] = useState(false);
  const [dialogKembali, setDialogKembali] = useState(false);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();

  if (!utama && !bolehKembalikan) {
    return (
      <Card className="p-4">
        <p className="text-sm text-text-muted">{tanpaTindakan}</p>
      </Card>
    );
  }

  const kirimKembali = async () => {
    if (alasan.trim() === "") {
      setGalatAlasan("Tulis alasan pengembalian agar mahasiswa tahu bagian mana yang perlu diperbaiki.");
      return;
    }
    setGalatAlasan(undefined);
    await onKembalikan(alasan.trim());
    setDialogKembali(false);
  };

  return (
    <Card className="p-4">
      <div className="flex flex-col gap-2 sm:flex-row sm:justify-end">
        {bolehKembalikan && (
          <Button
            varian="outline"
            onClick={() => {
              setAlasan("");
              setGalatAlasan(undefined);
              setDialogKembali(true);
            }}
          >
            Kembalikan ke mahasiswa
          </Button>
        )}
        {utama && <Button onClick={() => setDialogUtama(true)}>{utama.label}</Button>}
      </div>
      {galat && !dialogUtama && !dialogKembali && (
        <p role="alert" className="mt-3 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {galat}
        </p>
      )}
      {utama && (
        <ConfirmDialog
          terbuka={dialogUtama}
          onTutup={() => setDialogUtama(false)}
          judul={utama.judulDialog}
          deskripsi={utama.deskripsi}
          labelKonfirmasi={utama.label}
          memproses={memproses}
          galat={galat}
          onKonfirmasi={() =>
            void onUtama()
              .then(() => setDialogUtama(false))
              .catch(() => undefined)
          }
        />
      )}
      <ConfirmDialog
        terbuka={dialogKembali}
        onTutup={() => setDialogKembali(false)}
        judul="Kembalikan ke mahasiswa?"
        deskripsi="Mahasiswa akan merevisi lalu mengajukan ulang, dan pemeriksaan dimulai lagi dari Mentor Mitra. Alasan Anda ditampilkan kepada mahasiswa."
        labelKonfirmasi="Kembalikan"
        memproses={memproses}
        galat={galat}
        onKonfirmasi={() => void kirimKembali().catch(() => undefined)}
      >
        <FormField label="Alasan pengembalian" galat={galatAlasan}>
          {(p) => <Textarea {...p} value={alasan} maxLength={1000} onChange={(e) => setAlasan(e.target.value)} />}
        </FormField>
      </ConfirmDialog>
    </Card>
  );
}
