import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { klien } from "../../api/klien";
import { hapusSemuaDraf } from "../pelaksanaan/drafLokal";

/** Keluar: sesi diakhiri di server, lalu draf lokal dan semua data di memori dibuang. */
export function useKeluar() {
  const klienKueri = useQueryClient();
  const navigasi = useNavigate();
  return useMutation({
    mutationFn: async () => {
      await klien.POST("/api/auth/keluar");
    },
    onSettled: () => {
      hapusSemuaDraf();
      klienKueri.clear();
      navigasi("/login", { replace: true });
    },
  });
}
