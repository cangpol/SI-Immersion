import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { klien } from "../../api/klien";
import { pastikan } from "../../lib/galat";

export const JEDA_SIMPAN_MS = 800;

export type NilaiIsian = { program_id: string | null; minat: string; motivasi: string };

/**
 * Draf formulir yang tersimpan otomatis: perubahan dikirim ke server setelah pengguna berhenti mengetik.
 * Hanya `program_id`, `minat`, dan `motivasi` yang dikirim; tidak ada data akademik di sini.
 * `simpanSekarang` dipanggil sebelum mengajukan agar yang diajukan adalah isian terbaru.
 */
export function useIsianOtomatis(berkasId: string, awal: NilaiIsian, aktif: boolean) {
  const klienKueri = useQueryClient();
  const [nilai, setNilai] = useState(awal);
  const terakhir = useRef(JSON.stringify(awal));

  const simpan = useMutation({
    mutationFn: async (n: NilaiIsian) =>
      pastikan(
        await klien.PUT("/api/berkas/{id}/isian", {
          params: { path: { id: berkasId } },
          body: { program_id: n.program_id, minat: n.minat, motivasi: n.motivasi },
        }),
      ),
    // Respons memuat eligibilitas dan dokumen wajib terbaru (mis. setelah ganti program).
    onSuccess: (data) => klienKueri.setQueryData(["berkas", "detail", berkasId], data),
  });

  useEffect(() => {
    if (!aktif) return;
    const sekarang = JSON.stringify(nilai);
    if (sekarang === terakhir.current) return;
    const t = setTimeout(() => {
      terakhir.current = sekarang;
      simpan.mutate(nilai);
    }, JEDA_SIMPAN_MS);
    return () => clearTimeout(t);
    // `simpan` sengaja tidak jadi dependensi: yang memicu penyimpanan hanya perubahan isian.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [nilai, aktif]);

  async function simpanSekarang(): Promise<void> {
    const sekarang = JSON.stringify(nilai);
    if (sekarang === terakhir.current) return;
    terakhir.current = sekarang;
    try {
      await simpan.mutateAsync(nilai);
    } catch (e) {
      terakhir.current = ""; // coba lagi pada perubahan berikutnya
      throw e;
    }
  }

  return { nilai, ubah: (sebagian: Partial<NilaiIsian>) => setNilai((n) => ({ ...n, ...sebagian })), simpan, simpanSekarang };
}
