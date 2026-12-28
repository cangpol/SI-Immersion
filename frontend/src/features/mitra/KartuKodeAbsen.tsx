import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { klien } from "../../api/klien";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { pastikan, pesanGalat } from "../../lib/galat";

type Detail = components["schemas"]["DetailLowongan"];

/** Apakah absen di lowongan ini meminta kode dari layar tempat magang. Hanya Staf Biro yang dapat mengubahnya. */
export function KartuKodeAbsen({ l }: { l: Detail }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [buka, setBuka] = useState(false);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  const label = l.wajib_kode_absen ? "Bebaskan kode absen" : "Wajibkan kode absen";
  const simpan = useMutation({
    mutationFn: async () => pastikan(await klien.PUT("/api/lowongan/{id}/kode-absen", { params: { path: { id: l.id } }, body: { wajib: !l.wajib_kode_absen, alasan: alasan.trim() } })),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["lowongan"] });
      tampilkan({ judul: "Pengaturan kode absen disimpan" });
      setBuka(false);
      setAlasan("");
    },
  });
  return (
    <Card aria-labelledby="judul-kode-absen">
      <CardHeader
        id="judul-kode-absen"
        judul="Kode absen"
        aksi={
          l.boleh_atur_kode_absen && (
            <Button varian="outline" onClick={() => setBuka(true)}>
              {label}
            </Button>
          )
        }
      />
      <CardBody>
        <p className="text-[15px] text-text">
          {l.wajib_kode_absen
            ? "Wajib. Mahasiswa memindai QR yang berganti di layar tempat magang; absen tanpa kode menunggu konfirmasi Mentor."
            : "Tidak wajib. Absen di dalam radius titik sah tanpa kode; sebagian tetap dipilih acak agar Mentor mengecek fotonya."}
        </p>
      </CardBody>
      <ConfirmDialog
        terbuka={buka}
        onTutup={() => {
          setBuka(false);
          setGalatAlasan(undefined);
          simpan.reset();
        }}
        judul={`${label}?`}
        deskripsi="Berlaku untuk absen berikutnya. Absen yang sudah tercatat tidak berubah."
        labelKonfirmasi={label}
        memproses={simpan.isPending}
        galat={simpan.isError ? pesanGalat(simpan.error) : null}
        onKonfirmasi={() => {
          if (!alasan.trim()) return setGalatAlasan("Tulis alasannya, mis. lokasi berpindah antar desa dan tidak ada layar.");
          setGalatAlasan(undefined);
          simpan.mutate();
        }}
      >
        <FormField label="Alasan" galat={galatAlasan}>
          {(p) => <Textarea {...p} rows={3} maxLength={500} value={alasan} onChange={(e) => setAlasan(e.target.value)} />}
        </FormField>
      </ConfirmDialog>
    </Card>
  );
}
