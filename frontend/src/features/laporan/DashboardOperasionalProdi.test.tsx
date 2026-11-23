import { screen, within } from "@testing-library/react";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { DashboardOperasional } from "./DashboardOperasional";
import { DashboardProdi } from "./DashboardProdi";

const PERIODE = [{ id: "pr1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];
const corong = (n: number[]) => ["daftar:Mendaftar", "eligible:Eligible", "ditempatkan:Ditempatkan", "berjalan:Berjalan", "selesai:Selesai", "direkognisi:Direkognisi"].map((x, i) => ({ kunci: x.split(":")[0], label: x.split(":")[1], jumlah: n[i] ?? 0 }));

const OPERASIONAL = (ubah: Record<string, unknown> = {}) => ({
  periode_id: "pr1",
  periode: "Angkatan 2026",
  corong: corong([8, 6, 4, 3, 2, 1]),
  kasus: { terbuka: 3, eskalasi: 1, belum_ditriase: 2 },
  program: [{ skema: "Internship/Co-op", kuota: 8, terisi: 4, persen: 50 }],
  gate: [
    { jenis: "eligibility", siap_disusun: 1, paket_berjalan: 1, paket_ditetapkan: 0 },
    { jenis: "placement", siap_disusun: 2, paket_berjalan: 0, paket_ditetapkan: 1 },
  ],
  ...ubah,
});

const PRODI = (ubah: Record<string, unknown> = {}) => ({
  periode_id: "pr1",
  periode: "Angkatan 2026",
  corong: corong([6, 4, 3, 2, 1, 1]),
  per_tahap: [
    { tahap: 3, jumlah: 4 },
    { tahap: 5, jumlah: 1 },
  ],
  validasi_menunggu: 2,
  skema: [{ nama: "Internship/Co-op", jumlah: 6 }],
  mitra: [{ nama: "PT Alfa", jumlah: 2 }],
  ...ubah,
});

function pasang(peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/laporan/operasional": () => Response.json(OPERASIONAL()),
    "GET /api/laporan/prodi": () => Response.json(PRODI()),
    ...peta,
  });
}

const tampil = (el: React.ReactElement) => tampilRute([{ path: "/", element: el }], "/");
afterEach(() => vi.unstubAllGlobals());

describe("Dashboard Operasional", () => {
  it("menampilkan corong, keterisian program, kesiapan gate, dan kasus dari server", async () => {
    const panggilan = pasang();
    tampil(<DashboardOperasional />);
    const corongTabel = await screen.findByRole("table", { name: /Jumlah berkas yang mencapai tiap tahap/ });
    expect(within(corongTabel).getByRole("row", { name: /Mendaftar/ })).toHaveTextContent("8");
    expect(within(corongTabel).getByRole("row", { name: /Direkognisi/ })).toHaveTextContent("1");
    expect(screen.getByText(/50,0% \(4 dari kuota 8\)/)).toBeInTheDocument();
    const gate = screen.getByRole("table", { name: "Berkas siap disusun dan paket gate per jenis" });
    expect(within(gate).getByRole("row", { name: /Gate Placement/ })).toHaveTextContent("2");
    expect(screen.getByText("Belum ditriase").nextElementSibling).toHaveTextContent("2");
    expect(screen.getByText("Dieskalasi ke tingkat 2").nextElementSibling).toHaveTextContent("1");
    expect(screen.getByRole("link", { name: "Susun paket di modul Gate" })).toHaveAttribute("href", "/modul/gate");
    expect(panggilan.find((p) => p.path === "/api/laporan/operasional")!.query).toBe("?periode_id=pr1");
  });

  it("program belum ada: menunjukkan langkah berikutnya", async () => {
    pasang({ "GET /api/laporan/operasional": () => Response.json(OPERASIONAL({ program: [] })) });
    tampil(<DashboardOperasional />);
    expect(await screen.findByText(/Belum ada program pada periode ini/)).toBeInTheDocument();
  });

  it("galat 403 ditampilkan dengan cara memperbaikinya", async () => {
    pasang({ "GET /api/laporan/operasional": () => Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin untuk aksi ini. Hubungi Biro IT bila seharusnya Anda memilikinya." }, { status: 403 }) });
    tampil(<DashboardOperasional />);
    expect(await screen.findByRole("alert")).toHaveTextContent(/Hubungi Biro IT/);
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardOperasional />);
    await screen.findByRole("table", { name: "Berkas siap disusun dan paket gate per jenis" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Dashboard Prodi", () => {
  it("menampilkan validasi yang menunggu, posisi berkas, serta sebaran skema dan mitra", async () => {
    pasang();
    tampil(<DashboardProdi />);
    expect(await screen.findByText(/berkas menunggu validasi akademik Anda/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Buka Inbox" })).toBeInTheDocument();
    const tahap = screen.getByRole("table", { name: "Jumlah berkas prodi per tahap saat ini" });
    expect(within(tahap).getByRole("row", { name: /3 Kesiapan mahasiswa/ })).toHaveTextContent("4");
    expect(within(tahap).getByRole("row", { name: /5 Pelaksanaan/ })).toHaveTextContent("1");
    expect(within(screen.getByRole("table", { name: "Jumlah mahasiswa prodi per mitra" })).getByRole("row", { name: /PT Alfa/ })).toHaveTextContent("2");
    expect(screen.getByRole("link", { name: "Buka halaman Outcome" })).toHaveAttribute("href", "/modul/outcome");
  });

  it("tanpa berkas: empty state menjelaskan langkah berikutnya, tanpa tautan Inbox", async () => {
    pasang({ "GET /api/laporan/prodi": () => Response.json(PRODI({ per_tahap: [], validasi_menunggu: 0, skema: [], mitra: [], corong: corong([]) })) });
    tampil(<DashboardProdi />);
    expect(await screen.findByText(/Belum ada berkas prodi Anda pada periode ini/)).toBeInTheDocument();
    expect(screen.getByText(/Belum ada mahasiswa prodi Anda yang ditempatkan di mitra/)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Buka Inbox" })).not.toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardProdi />);
    await screen.findByRole("table", { name: "Jumlah mahasiswa prodi per mitra" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
