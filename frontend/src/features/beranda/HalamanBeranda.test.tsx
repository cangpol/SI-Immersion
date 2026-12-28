import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Layout } from "../../app/Layout";
import { ToastProvider } from "../../components/ui/Toast";
import { DASHBOARD_PERAN } from "../../lib/peran";
import { HalamanMasuk } from "../auth/HalamanMasuk";
import { HalamanModul } from "../modul/HalamanModul";
import { HalamanBeranda } from "./HalamanBeranda";

const TUGAS = {
  berkas_id: "11111111-1111-1111-1111-111111111111",
  mahasiswa: "Ani Lestari",
  nim: "2026001",
  prodi: "Informatika",
  status: "terverifikasi",
  status_label: "Terverifikasi",
  tahap: 3,
  status_sejak: "2026-11-10T03:00:00Z",
  aksi_tersedia: [
    { aksi: "setujui_eligibilitas", ke_status: "eligible", wajib_alasan: false },
    { aksi: "kembalikan", ke_status: "draf", wajib_alasan: true },
  ],
};

function inbox(tugas: unknown[] = [TUGAS]) {
  return {
    tugas,
    total: tugas.length,
    halaman: 1,
    ukuran: 10,
    per_status: tugas.length ? [{ status: "terverifikasi", status_label: "Terverifikasi", jumlah: tugas.length }] : [],
  };
}

type Peta = Record<string, (req: Request) => Response | Promise<Response>>;

function pasangServer(peta: Peta) {
  const panggilan: Array<{ metode: string; path: string; body: unknown }> = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (req: Request) => {
      const url = new URL(req.url);
      const teks = await req.clone().text();
      panggilan.push({ metode: req.method, path: url.pathname, body: teks ? JSON.parse(teks) : undefined });
      const penangan = peta[`${req.method} ${url.pathname}`];
      return penangan ? penangan(req) : new Response(JSON.stringify({ kode: "tidak_ditemukan", pesan: "Tidak ada." }), { status: 404 });
    }),
  );
  return panggilan;
}

function tampil(awal = "/") {
  const router = createMemoryRouter(
    [
      { path: "/login", element: <HalamanMasuk /> },
      {
        element: <Layout />,
        children: [
          { path: "/", element: <HalamanBeranda /> },
          { path: "/modul/:kode", element: <HalamanModul /> },
        ],
      },
    ],
    { initialEntries: [awal] },
  );
  const hasil = render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <ToastProvider>
        <RouterProvider router={router} />
      </ToastProvider>
    </QueryClientProvider>,
  );
  return { router, ...hasil };
}

const KAPRODI = {
  id: "22222222-2222-2222-2222-222222222222",
  nama: "Dr. Budi Santoso",
  email: "kaprodi@contoh.upitra.test",
  tipe: "kampus",
  peran: [{ peran: "kaprodi", cakupan: { jenis: "prodi", prodi_id: "33333333-3333-3333-3333-333333333333" } }],
  menu: ["berkas", "program", "laporan"],
};
const MAHASISWA = { ...KAPRODI, nama: "Ani Lestari", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas", "pelaksanaan", "presensi", "outcome"] };

afterEach(() => vi.unstubAllGlobals());

describe("Beranda", () => {
  it("menampilkan nama dan peran, menu hanya dari /api/saya, dan Inbox di atas ringkasan", async () => {
    pasangServer({ "GET /api/saya": () => Response.json(KAPRODI), "GET /api/inbox": () => Response.json(inbox()) });
    tampil();

    expect(await screen.findByText("Halo, Dr. Budi Santoso")).toBeInTheDocument();
    expect(screen.getAllByText("Kaprodi").length).toBeGreaterThan(0);

    const menu = within(screen.getByRole("navigation", { name: "Menu" }));
    expect(menu.getByRole("link", { name: "Beranda" })).toBeInTheDocument();
    expect(menu.getByRole("link", { name: "Program" })).toBeInTheDocument();
    expect(menu.queryByRole("link", { name: "Keuangan" })).toBeNull();
    expect(menu.queryByRole("link", { name: "Gate" })).toBeNull();

    expect(await screen.findByText("Ani Lestari")).toBeInTheDocument();
    const judul = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(judul.indexOf("Selesaikan tugas yang menunggu Anda")).toBeLessThan(judul.indexOf("Lihat ringkasan tugas"));
    expect(judul).toContain("Validasi berkas dan pantau mahasiswa prodi Anda");
  });

  it("mengirim AKSI (tanpa status) ke satu-satunya endpoint dan menyegarkan Inbox", async () => {
    let sudahDiproses = false;
    const panggilan = pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json(inbox(sudahDiproses ? [] : [TUGAS])),
      "POST /api/berkas/11111111-1111-1111-1111-111111111111/aksi": () => {
        sudahDiproses = true;
        return Response.json({ id: TUGAS.berkas_id });
      },
    });
    tampil();

    await userEvent.click(await screen.findByRole("button", { name: "Setujui eligibilitas: Ani Lestari" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Setujui eligibilitas" }));

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    const kirim = panggilan.find((p) => p.metode === "POST")!;
    expect(kirim.body).toEqual({ aksi: "setujui_eligibilitas" });
    expect(kirim.body).not.toHaveProperty("status");
    expect(await screen.findByText("Tidak ada tugas yang menunggu Anda")).toBeInTheDocument();
    expect(screen.getByText("Setujui eligibilitas berhasil")).toBeInTheDocument();
  });

  it("aksi yang wajib alasan tidak dikirim sebelum alasan diisi", async () => {
    const panggilan = pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json(inbox()),
      "POST /api/berkas/11111111-1111-1111-1111-111111111111/aksi": () => Response.json({}),
    });
    tampil();

    await userEvent.click(await screen.findByRole("button", { name: "Kembalikan untuk revisi: Ani Lestari" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan untuk revisi" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Tulis alasan singkat");
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.type(within(dialog).getByLabelText("Alasan"), "Dokumen CV belum jelas");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan untuk revisi" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ aksi: "kembalikan", alasan: "Dokumen CV belum jelas" }));
  });

  it("menampilkan pesan galat server apa adanya di dalam dialog", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json(inbox()),
      "POST /api/berkas/11111111-1111-1111-1111-111111111111/aksi": () =>
        Response.json({ kode: "prasyarat_belum_terpenuhi", pesan: "IPK 2,50 kurang dari minimum 2,75" }, { status: 422 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Setujui eligibilitas: Ani Lestari" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Setujui eligibilitas" }));
    expect(await within(dialog).findByText("IPK 2,50 kurang dari minimum 2,75")).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("mahasiswa mendapat bottom navigation dan Stepper berkasnya", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(MAHASISWA),
      "GET /api/inbox": () => Response.json(inbox([{ ...TUGAS, mahasiswa: "Ani Lestari", status: "draf", status_label: "Draf", tahap: 3 }])),
    });
    tampil();
    expect(await screen.findByText("Halo, Ani Lestari")).toBeInTheDocument();
    const bawah = screen.getByRole("navigation", { name: "Menu mahasiswa" });
    expect(within(bawah).getByRole("link", { name: "Berkas Saya" })).toBeInTheDocument();
    expect(within(bawah).getAllByRole("link")).toHaveLength(5);
    expect(await screen.findByRole("navigation", { name: "Posisi berkas pada 8 tahap" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 2, name: "Pantau perjalanan Berkas Anda" })).toBeInTheDocument();
  });

  it("belum masuk: alamat utama menampilkan halaman depan publik dengan tombol ke /login", async () => {
    pasangServer({ "GET /api/saya": () => Response.json({ kode: "belum_masuk", pesan: "Masuk dulu." }, { status: 401 }) });
    const { router } = tampil();
    expect(await screen.findByRole("heading", { level: 1, name: /Belajar langsung di dunia industri/ })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/");
    for (const tombol of screen.getAllByRole("link", { name: /^Masuk( ke portal)?$/ })) expect(tombol).toHaveAttribute("href", "/login");
    expect(screen.getByRole("list", { name: "Delapan tahap Immersion" }).querySelectorAll(":scope > li")).toHaveLength(8);
  });

  it("belum masuk: alamat selain utama diarahkan ke /login", async () => {
    pasangServer({ "GET /api/saya": () => Response.json({ kode: "belum_masuk", pesan: "Masuk dulu." }, { status: 401 }) });
    const { router } = tampil("/modul/berkas");
    await waitFor(() => expect(router.state.location.pathname).toBe("/login"));
    expect(await screen.findByRole("link", { name: "Masuk dengan SSO Kampus" })).toHaveAttribute("href", "/api/auth/oidc/masuk");
  });

  it("modul yang tidak diizinkan peran tidak dibuka", async () => {
    pasangServer({ "GET /api/saya": () => Response.json(KAPRODI) });
    tampil("/modul/keuangan");
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
  });

  it("modul yang diizinkan tetapi belum dibangun menjelaskan keadaannya", async () => {
    pasangServer({ "GET /api/saya": () => Response.json(KAPRODI) });
    tampil("/modul/program");
    expect(await screen.findByText("Modul Program belum dibuka")).toBeInTheDocument();
  });

  it("tidak memiliki pelanggaran aksesibilitas", async () => {
    pasangServer({ "GET /api/saya": () => Response.json(KAPRODI), "GET /api/inbox": () => Response.json(inbox()) });
    const { container } = tampil();
    await screen.findByText("Ani Lestari");
    const hasil = await axe(container, { rules: { "color-contrast": { enabled: false } } }); // jsdom tidak dapat menghitung warna; dicek di kontras.test.ts
    expect(hasil.violations).toEqual([]);
  });
});

describe("dashboard peran di Beranda", () => {
  it.each(Object.entries(DASHBOARD_PERAN))("%s melihat dashboard %s tanpa kartu \"belum tersedia\"", async (peran) => {
    pasangServer({
      "GET /api/saya": () => Response.json({ ...KAPRODI, peran: [{ ...KAPRODI.peran[0], peran }] }),
      "GET /api/inbox": () => Response.json(inbox([])),
    });
    const { container } = tampil();
    await screen.findByText("Tidak ada tugas yang menunggu Anda");
    expect(container.querySelectorAll("#judul-dashboard")).toHaveLength(1);
    expect(screen.queryByText("Dashboard belum tersedia")).not.toBeInTheDocument();
  });
});

describe("Keluar", () => {
  it("menghapus draf logbook di perangkat dan kembali ke halaman masuk", async () => {
    window.localStorage.setItem("pelaksanaan:draf:b1:2026-11-16", JSON.stringify({ versiDasar: null, kegiatan: {}, cplId: [], kendala: "Rahasia", refleksi: "" }));
    let sudahKeluar = false;
    const panggilan = pasangServer({
      "GET /api/saya": () => (sudahKeluar ? Response.json({ kode: "belum_masuk", pesan: "Masuk dulu." }, { status: 401 }) : Response.json(MAHASISWA)),
      "GET /api/inbox": () => Response.json(inbox([])),
      "POST /api/auth/keluar": () => {
        sudahKeluar = true;
        return new Response(null, { status: 204 });
      },
    });
    const user = userEvent.setup();
    const { router } = tampil("/");
    await user.click(await screen.findByRole("button", { name: "Keluar" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/login"));
    expect(panggilan.some((p) => p.metode === "POST" && p.path === "/api/auth/keluar")).toBe(true);
    expect(window.localStorage.getItem("pelaksanaan:draf:b1:2026-11-16")).toBeNull();
  });
});

describe("peringatan pembimbing di Inbox", () => {
  it("menampilkan jumlah berkas berjalan tanpa pembimbing beserta tautan penunjukan", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json({ ...inbox([]), berjalan_tanpa_pembimbing: 2 }),
    });
    tampil();
    expect(await screen.findByText("2 berkas berjalan belum punya Dosen Pembimbing.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Tunjuk pembimbing" })).toHaveAttribute("href", "/modul/berkas/pembimbing");
  });

  it("tidak tampil bila semua sudah punya pembimbing", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json({ ...inbox([]), berjalan_tanpa_pembimbing: 0 }),
    });
    tampil();
    await screen.findByText("Tidak ada tugas yang menunggu Anda");
    expect(screen.queryByRole("link", { name: "Tunjuk pembimbing" })).not.toBeInTheDocument();
  });
});

describe("tenggat pemeriksa di Inbox", () => {
  const pasang = (tambahan: object) =>
    pasangServer({
      "GET /api/saya": () => Response.json(KAPRODI),
      "GET /api/inbox": () => Response.json({ ...inbox([{ ...TUGAS, ...tambahan }]), berjalan_tanpa_pembimbing: 0 }),
    });

  it("menampilkan tanggal tenggat dari server", async () => {
    pasang({ tenggat: "2026-12-03", lewat_tenggat: false });
    tampil();
    expect((await screen.findAllByText("Tenggat 3 Des 2026")).length).toBeGreaterThan(0);
    expect(screen.queryByText(/Lewat tenggat/)).not.toBeInTheDocument();
  });

  it("menandai yang lewat tenggat dengan teks", async () => {
    pasang({ tenggat: "2026-11-20", lewat_tenggat: true });
    tampil();
    expect((await screen.findAllByText("Lewat tenggat 20 Nov 2026")).length).toBeGreaterThan(0);
  });
});
