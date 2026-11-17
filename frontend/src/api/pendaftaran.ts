import { useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";

/** Data akademik (hanya baca), program yang membuka pendaftaran, dan nomor berkas mahasiswa yang masuk. */
export function usePendaftaranSaya(aktif: boolean) {
  return useQuery({
    queryKey: ["berkas", "pendaftaran-saya"],
    queryFn: async () => pastikan(await klien.GET("/api/pendaftaran/saya")),
    enabled: aktif,
  });
}

/** Detail berkas (termasuk blok `pendaftaran`). Satu endpoint untuk mahasiswa dan peninjau. */
export function useBerkas(id: string) {
  return useQuery({
    queryKey: ["berkas", "detail", id],
    queryFn: async () => pastikan(await klien.GET("/api/berkas/{id}", { params: { path: { id } } })),
  });
}
