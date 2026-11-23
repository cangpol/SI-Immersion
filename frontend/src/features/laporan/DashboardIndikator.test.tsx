import { screen, within } from "@testing-library/react";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { DashboardIndikator, type VarianDashboard } from "./DashboardIndikator";

const PERIODE = [{ id: "pr1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];
const rasio = (pembilang: number, penyebut: number, persen: number | null) => ({ pembilang, penyebut, persen });
const kepuasan = (ubah: Record<string, unknown> = {}) => ({ responden: 6, minimal: 5, cukup: true, rata: 4.25, ...ubah });

const INDIKATOR = (ubah: Record<string, unknown> = {}) => ({
  periode_id: "pr1",
  periode: "Angkatan 2026",
  cakupan: "semua",
  total_peserta: 3,
  peserta: [
    { skema: "Internship/Co-op", fakultas: "Fak A", jumlah: 2 },
    { skema: "Internship/Co-op", fakultas: "Fak B", jumlah: 1 },
  ],
  penyelesaian: rasio(2, 3, 66.7),
  gate: [
    { jenis: "eligibility", paket: 1, lolos: rasio(2, 3, 66.7) },
    { jenis: "placement", paket: 0, lolos: rasio(0, 0, null) },
  ],
  median_hari_ke_la: { hari: 20, berkas: 3 },
  logbook_tepat_waktu: rasio(2, 4, 50),
  kasus: { dibuka: 3, selesai: 2, rata_hari_selesai: 5 },
  rekognisi_penuh: rasio(1, 2, 50),
  kepuasan_mahasiswa: kepuasan(),
  kepuasan_mitra: kepuasan({ responden: 4, cukup: false, rata: null }),
  tracer: { responden: 5, minimal: 5, cukup: true, persen: 80 },
  tindakan: { terbuka: 2, dikerjakan: 1, selesai: 1, ditolak: 0, lewat_tenggat: 1 },
  ...ubah,
});

function pasang(peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/laporan/indikator": () => Response.json(INDIKATOR()),
    ...peta,
  });
}

const tampil = (varian: VarianDashboard) => tampilRute([{ path: "/", element: <DashboardIndikator varian={varian} /> }], "/");
afterEach(() => vi.unstubAllGlobals());

describe("Dashboard Pimpinan", () => {
  it("menampilkan indikator dari server dengan desimal koma, dan meminta periode terpilih", async () => {
    const panggilan = pasang();
    tampil("Pimpinan");
    expect(await screen.findByText("66,7%", { selector: "dd > span" })).toBeInTheDocument();
    expect(screen.getByText("20,0 hari")).toBeInTheDocument();
    expect(screen.getByText("3 dibuka")).toBeInTheDocument();
    expect(screen.getByText("4,25 dari 5")).toBeInTheDocument();
    expect(screen.getByText("80,0%", { selector: "dd > span" })).toBeInTheDocument();
    expect(panggilan.find((p) => p.path === "/api/laporan/indikator")!.query).toBe("?periode_id=pr1");
  });

  it("menyembunyikan survei yang kurang responden dan menjelaskan alasannya", async () => {
    pasang();
    tampil("Pimpinan");
    expect(await screen.findByText(/Belum cukup responden \(4 dari minimal 5\)/)).toBeInTheDocument();
  });

  it("gate tanpa paket tampil Belum ada data, bukan 0%", async () => {
    pasang();
    tampil("Pimpinan");
    const tabel = await screen.findByRole("table", { name: /Persentase berkas yang lolos tiap gate/ });
    const baris = within(tabel).getByRole("row", { name: /Gate Placement/ });
    expect(within(baris).getByText("Belum ada data")).toBeInTheDocument();
    expect(within(tabel).getByText(/66,7% \(2 dari 3, 1 paket\)/)).toBeInTheDocument();
  });

  it("menampilkan peserta per skema dan fakultas sebagai tabel data", async () => {
    pasang();
    tampil("Pimpinan");
    const tabel = await screen.findByRole("table", { name: "Jumlah peserta per skema dan fakultas" });
    expect(within(tabel).getByRole("row", { name: /Internship\/Co-op · Fak A/ })).toHaveTextContent("2");
    expect(within(tabel).getByRole("row", { name: /Internship\/Co-op · Fak B/ })).toHaveTextContent("1");
  });

  it("periode tanpa data memakai teks kosong dan penjelasan tindakan berikutnya", async () => {
    pasang({
      "GET /api/laporan/indikator": () =>
        Response.json(
          INDIKATOR({
            total_peserta: 0,
            peserta: [],
            penyelesaian: rasio(0, 0, null),
            logbook_tepat_waktu: rasio(0, 0, null),
            rekognisi_penuh: rasio(0, 0, null),
            median_hari_ke_la: { hari: null, berkas: 0 },
            kasus: { dibuka: 0, selesai: 0, rata_hari_selesai: null },
            tracer: { responden: 0, minimal: 5, cukup: false, persen: null },
            kepuasan_mahasiswa: kepuasan({ responden: 0, cukup: false, rata: null }),
          }),
        ),
    });
    tampil("Pimpinan");
    expect(await screen.findByText(/Belum ada peserta yang menjalani pelaksanaan/)).toBeInTheDocument();
    expect(screen.queryByText("0,0%")).not.toBeInTheDocument();
    expect(screen.getAllByText("Belum ada data").length).toBeGreaterThanOrEqual(5);
  });

  it("cakupan terbatas diberi tahu kepada pengguna", async () => {
    pasang({ "GET /api/laporan/indikator": () => Response.json(INDIKATOR({ cakupan: "terbatas", tindakan: null })) });
    tampil("Pimpinan");
    expect(await screen.findByText(/hanya untuk prodi atau fakultas Anda/)).toBeInTheDocument();
  });

  it("galat server ditampilkan dengan cara memperbaikinya", async () => {
    pasang({ "GET /api/laporan/indikator": () => Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin melihat indikator periode. Hubungi Biro IT bila seharusnya Anda memilikinya." }, { status: 403 }) });
    tampil("Pimpinan");
    expect(await screen.findByRole("alert")).toHaveTextContent(/Hubungi Biro IT/);
  });

  it("belum ada periode: empty state menunjukkan langkah berikutnya", async () => {
    pasang({ "GET /api/periode": () => Response.json([]) });
    tampil("Pimpinan");
    expect(await screen.findByText("Belum ada periode")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil("Pimpinan");
    await screen.findByRole("table", { name: "Jumlah peserta per skema dan fakultas" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Dashboard Mutu", () => {
  it("menampilkan status tindakan perbaikan dan tautan ke halaman Outcome, tanpa tabel gate", async () => {
    pasang();
    tampil("Mutu");
    const tabel = await screen.findByRole("table", { name: "Jumlah tindakan perbaikan per status" });
    expect(within(tabel).getByRole("row", { name: /Terbuka/ })).toHaveTextContent("2");
    expect(within(tabel).getByRole("row", { name: /Lewat tenggat/ })).toHaveTextContent("1");
    expect(screen.getByRole("link", { name: "Buka halaman Outcome" })).toHaveAttribute("href", "/modul/outcome");
    expect(screen.queryByText("Berkas lolos tiap gate")).not.toBeInTheDocument();
    expect(screen.queryByText("Peserta per skema dan fakultas")).not.toBeInTheDocument();
  });

  it("tanpa tindakan: menunjukkan siapa yang membuatnya", async () => {
    pasang({ "GET /api/laporan/indikator": () => Response.json(INDIKATOR({ tindakan: { terbuka: 0, dikerjakan: 0, selesai: 0, ditolak: 0, lewat_tenggat: 0 } })) });
    tampil("Mutu");
    expect(await screen.findByText(/Belum ada tindakan perbaikan/)).toBeInTheDocument();
  });
});
