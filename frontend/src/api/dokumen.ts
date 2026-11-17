import { useMutation } from "@tanstack/react-query";
import { GalatPermintaan } from "../lib/galat";
import { klien } from "./klien";

/** Unduh dokumen lewat tautan bertanda tangan 5 menit; server memeriksa hak akses (cakupan dan jenis dokumen). */
export function useUnduhDokumen(dokumenId: string) {
  return useMutation({
    mutationFn: async () => {
      const { data, error, response } = await klien.GET("/api/dokumen/{id}/unduh", { params: { path: { id: dokumenId } } });
      if (!data) throw new GalatPermintaan(response.status, error as { kode?: string; pesan?: string });
      // Berkas diunduh (Content-Disposition: attachment); halaman tidak berpindah.
      window.location.assign(data.url);
    },
  });
}
