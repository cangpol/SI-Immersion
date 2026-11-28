import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { klien } from "../../api/klien";
import type { components } from "../../api/schema";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { aksiBerbahaya, labelAksi, type Aksi } from "../../lib/aksi";
import { GalatPermintaan, pesanGalat } from "../../lib/galat";

/** Hanya bagian berkas yang dipakai dialog; dipenuhi oleh baris Inbox maupun halaman detail berkas. */
export type BerkasDialog = { berkas_id: string; mahasiswa: string; nim: string; status_label: string };
type AksiTersedia = components["schemas"]["AksiTersedia"];

/**
 * Mengirim SATU aksi ke satu-satunya pintu masuknya (POST /api/berkas/{id}/aksi). Frontend tidak pernah
 * mengirim status; server memutuskan sah atau tidaknya dan galatnya ditampilkan apa adanya.
 */
export function DialogAksi({ tugas, aksi, onTutup }: { tugas: BerkasDialog; aksi: AksiTersedia | null; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();

  const kirim = useMutation({
    mutationFn: async (a: AksiTersedia) => {
      const { error, response } = await klien.POST("/api/berkas/{id}/aksi", {
        params: { path: { id: tugas.berkas_id } },
        // `aksi` dari server adalah salah satu nilai enum Aksi.
        body: { aksi: a.aksi as Aksi, alasan: a.wajib_alasan ? alasan.trim() : undefined },
      });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: async (_, a) => {
      await klienKueri.invalidateQueries({ queryKey: ["inbox"] });
      await klienKueri.invalidateQueries({ queryKey: ["berkas"] });
      tampilkan({ judul: `${labelAksi(a.aksi)} berhasil`, pesan: `Berkas ${tugas.mahasiswa} diperbarui.` });
      setAlasan("");
      onTutup();
    },
  });

  if (!aksi) return null;
  const tutup = () => {
    setAlasan("");
    setGalatAlasan(undefined);
    kirim.reset();
    onTutup();
  };
  const konfirmasi = () => {
    if (aksi.wajib_alasan && alasan.trim() === "") {
      setGalatAlasan("Tulis alasan singkat agar pihak terkait tahu apa yang harus dilakukan.");
      return;
    }
    setGalatAlasan(undefined);
    kirim.mutate(aksi);
  };

  return (
    <ConfirmDialog
      terbuka
      onTutup={tutup}
      judul={`${labelAksi(aksi.aksi)}?`}
      deskripsi={`Berkas ${tugas.mahasiswa} (${tugas.nim}) berstatus ${tugas.status_label}.`}
      labelKonfirmasi={labelAksi(aksi.aksi)}
      bahaya={aksiBerbahaya(aksi.aksi)}
      memproses={kirim.isPending}
      onKonfirmasi={konfirmasi}
      galat={kirim.isError ? pesanGalat(kirim.error) : null}
    >
      {aksi.aksi === "tolak" && (
        <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-text">
          <strong>Hanya untuk masalah yang tidak bisa diperbaiki,</strong> misalnya dokumen palsu atau prodi tidak membuka skema ini. Berkas
          berakhir sebagai Tidak Lolos untuk periode ini. Bila masih bisa diperbaiki, pilih Kembalikan untuk revisi. Alasan Anda dikirim ke
          mahasiswa.
        </p>
      )}
      {aksi.wajib_alasan && (
        <FormField label="Alasan" galat={galatAlasan}>
          {(p) => <Textarea {...p} value={alasan} onChange={(e) => setAlasan(e.target.value)} maxLength={1000} />}
        </FormField>
      )}
    </ConfirmDialog>
  );
}
