import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import { createMemoryRouter, RouterProvider, type RouteObject } from "react-router-dom";
import { vi } from "vitest";
import { ToastProvider } from "./components/ui/Toast";

type Penangan = (req: Request, body: unknown) => Response | Promise<Response>;
export type PetaServer = Record<string, Penangan>;
export type Panggilan = { metode: string; path: string; query: string; body: unknown };

/** Mengganti fetch global dengan server palsu: kunci "METODE /path". Mengembalikan daftar panggilan. */
export function pasangServer(peta: PetaServer): Panggilan[] {
  const panggilan: Panggilan[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (req: Request) => {
      const url = new URL(req.url);
      const teks = await req.clone().text();
      let body: unknown = undefined;
      if (teks) {
        try {
          body = JSON.parse(teks);
        } catch {
          body = teks; // isi mentah (mis. unggah berkas), bukan JSON
        }
      }
      panggilan.push({ metode: req.method, path: url.pathname, query: url.search, body });
      const penangan = peta[`${req.method} ${url.pathname}`];
      return penangan
        ? penangan(req, body)
        : Response.json({ kode: "tidak_ditemukan", pesan: "Tidak ada." }, { status: 404 });
    }),
  );
  return panggilan;
}

/** Merender rute di dalam provider yang sama dengan aplikasi (kueri + toast + router). */
export function tampilRute(rute: RouteObject[], awal: string) {
  const router = createMemoryRouter(rute, { initialEntries: [awal] });
  const hasil = render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <ToastProvider>
        <RouterProvider router={router} />
      </ToastProvider>
    </QueryClientProvider>,
  );
  return { router, ...hasil };
}

export const SAYA_STAF = {
  id: "00000000-0000-0000-0000-000000000001",
  nama: "Staf Biro",
  email: "staf@contoh.test",
  tipe: "kampus",
  peran: [{ peran: "staf_biro_immersion", cakupan: { jenis: "global" } }],
  menu: ["berkas", "program", "mitra"],
};

export const SAYA_KAPRODI = {
  ...SAYA_STAF,
  nama: "Kaprodi TI",
  peran: [{ peran: "kaprodi", cakupan: { jenis: "prodi", prodi_id: "00000000-0000-0000-0000-0000000000aa" } }],
  menu: ["berkas", "program"],
};
