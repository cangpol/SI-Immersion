import { useQuery } from "@tanstack/react-query";
import { pastikan } from "../lib/galat";
import { klien } from "./klien";
import type { components } from "./schema";
import type { ModeImpor } from "./pengguna";

export type StatusSinkron = components["schemas"]["StatusSinkron"];
export type HasilSinkron = components["schemas"]["HasilSinkron"];

export function useStatusSinkron() {
  return useQuery({
    queryKey: ["siakad", "status"],
    queryFn: async () => pastikan(await klien.GET("/api/siakad/sinkron")),
  });
}

export async function unggahSiakad(berkas: File, mode: ModeImpor): Promise<HasilSinkron> {
  return pastikan(
    await klien.POST("/api/siakad/sinkron", {
      params: { query: { mode, nama: berkas.name } },
      body: berkas as unknown as string,
      bodySerializer: (b) => b,
      headers: { "Content-Type": "text/csv" },
    }),
  );
}
