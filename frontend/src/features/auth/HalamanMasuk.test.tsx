import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HalamanMasuk } from "./HalamanMasuk";

function pasangServer(penangan: (metode: string, path: string, body: unknown) => Response) {
  const panggilan: Array<{ path: string; body: unknown }> = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (req: Request) => {
      const url = new URL(req.url);
      const teks = await req.clone().text();
      const body = teks ? JSON.parse(teks) : undefined;
      panggilan.push({ path: url.pathname, body });
      return penangan(req.method, url.pathname, body);
    }),
  );
  return panggilan;
}

function tampil(awal = "/masuk") {
  const router = createMemoryRouter([{ path: "/masuk", element: <HalamanMasuk /> }, { path: "/", element: <p>Beranda</p> }], { initialEntries: [awal] });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

const BELUM_MASUK = () => Response.json({ kode: "belum_masuk", pesan: "Masuk dulu." }, { status: 401 });

afterEach(() => vi.unstubAllGlobals());

describe("Halaman masuk", () => {
  it("menawarkan SSO dan akun mitra, dapat dipilih dengan keyboard", async () => {
    pasangServer(BELUM_MASUK);
    tampil();
    expect(await screen.findByRole("link", { name: "Masuk dengan SSO Kampus" })).toBeInTheDocument();
    const tabMitra = screen.getByRole("tab", { name: "Akun Mitra" });
    tabMitra.focus();
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByLabelText("Kata sandi")).toBeInTheDocument();
  });

  it("validasi: pesan galat menjelaskan cara memperbaiki dan tidak mengirim request", async () => {
    const panggilan = pasangServer(BELUM_MASUK);
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Akun Mitra" }));
    await userEvent.type(screen.getByLabelText("Email"), "bukan-email");
    await userEvent.click(screen.getByRole("button", { name: "Lanjut" }));
    expect(await screen.findByText(/Email belum benar/)).toBeInTheDocument();
    expect(screen.getByText("Isi kata sandi Anda.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.path === "/api/auth/mitra/masuk")).toBe(false);
  });

  it("alur mitra: kata sandi lalu OTP, lalu masuk ke Beranda", async () => {
    let masukSudah = false;
    const panggilan = pasangServer((_m, path) => {
      if (path === "/api/auth/mitra/masuk") return Response.json({ langkah: "otp", tantangan_id: "44444444-4444-4444-4444-444444444444", berlaku_detik: 300 });
      if (path === "/api/auth/mitra/otp") {
        masukSudah = true;
        return Response.json({ ok: true });
      }
      if (path === "/api/saya" && masukSudah) return Response.json({ id: "x", nama: "PIC", email: "pic@mitra.test", tipe: "mitra", peran: [], menu: [] });
      return BELUM_MASUK();
    });
    const router = tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Akun Mitra" }));
    await userEvent.type(screen.getByLabelText("Email"), "pic@mitra.test");
    await userEvent.type(screen.getByLabelText("Kata sandi"), "rahasia-sekali");
    await userEvent.click(screen.getByRole("button", { name: "Lanjut" }));

    await userEvent.type(await screen.findByLabelText("Kode dari email"), "123456");
    await userEvent.click(screen.getByRole("button", { name: "Verifikasi dan masuk" }));

    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
    expect(panggilan.find((p) => p.path === "/api/auth/mitra/otp")?.body).toEqual({ tantangan_id: "44444444-4444-4444-4444-444444444444", kode: "123456" });
  });

  it("menampilkan pesan galat server saat kata sandi salah", async () => {
    pasangServer((_m, path) =>
      path === "/api/auth/mitra/masuk" ? Response.json({ kode: "kredensial_salah", pesan: "Email atau kata sandi salah. Periksa lalu coba lagi." }, { status: 401 }) : BELUM_MASUK(),
    );
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Akun Mitra" }));
    await userEvent.type(screen.getByLabelText("Email"), "pic@mitra.test");
    await userEvent.type(screen.getByLabelText("Kata sandi"), "salah");
    await userEvent.click(screen.getByRole("button", { name: "Lanjut" }));
    expect(await screen.findByText("Email atau kata sandi salah. Periksa lalu coba lagi.")).toBeInTheDocument();
  });

  it("galat dari SSO (?galat=) ditampilkan", async () => {
    pasangServer(BELUM_MASUK);
    tampil("/masuk?galat=oidc_gagal");
    expect(await screen.findByText(/kode: oidc_gagal/)).toBeInTheDocument();
  });
});
