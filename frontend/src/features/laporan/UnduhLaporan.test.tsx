import { screen, within } from "@testing-library/react";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { DashboardIndikator } from "./DashboardIndikator";
import { DashboardMitra } from "./DashboardMitra";
import { UnduhLaporan } from "./UnduhLaporan";

const PERIODE = [{ id: "pr 1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];
const rasio = { pembilang: 0, penyebut: 0, persen: null };
const INDIKATOR = {
  periode_id: "pr 1",
  periode: "Angkatan 2026",
  cakupan: "semua",
  total_peserta: 0,
  peserta: [],
  penyelesaian: rasio,
  gate: [],
  median_hari_ke_la: { hari: null, berkas: 0 },
  logbook_tepat_waktu: rasio,
  kasus: { dibuka: 0, selesai: 0, rata_hari_selesai: null },
  rekognisi_penuh: rasio,
  kepuasan_mahasiswa: { responden: 0, minimal: 5, cukup: false, rata: null },
  kepuasan_mitra: { responden: 0, minimal: 5, cukup: false, rata: null },
  tracer: { responden: 0, minimal: 5, cukup: false, persen: null },
  tindakan: null,
};
const saya = (p: string) => ({ ...SAYA_STAF, menu: ["beranda"], peran: [{ peran: p, cakupan: { jenis: "global" } }] });

function pasang(peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/laporan/indikator": () => Response.json(INDIKATOR),
    "GET /api/laporan/mitra": () => Response.json({ periode_id: "pr 1", periode: "Angkatan 2026", periode_berikutnya: null, mitra: [] }),
    ...peta,
  });
}

afterEach(() => vi.unstubAllGlobals());
const tampil = (el: React.ReactElement) => tampilRute([{ path: "/", element: el }], "/");

describe("Unduh laporan", () => {
  it("menautkan CSV dan PDF ke endpoint ekspor dengan periode dan format, tanpa token di peramban", () => {
    tampil(<UnduhLaporan periodeId="pr 1" jenis={["rekap_periode", "mitra"]} />);
    const csv = screen.getByRole("link", { name: "Unduh Rekap periode (CSV)" });
    expect(csv).toHaveAttribute("href", "/api/laporan/ekspor/rekap_periode?periode_id=pr%201&format=csv");
    expect(csv).toHaveAttribute("download");
    expect(screen.getByRole("link", { name: "Unduh Daftar mitra (PDF)" })).toHaveAttribute("href", "/api/laporan/ekspor/mitra?periode_id=pr%201&format=pdf");
  });

  it("tanpa jenis tidak menampilkan apa pun", () => {
    tampil(<UnduhLaporan periodeId="p" jenis={[]} />);
    expect(screen.queryByRole("region", { name: "Unduh laporan" })).not.toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    const { container } = tampil(<UnduhLaporan periodeId="p" jenis={["rekap_periode", "akreditasi", "ppepp"]} />);
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Tombol unduh di dashboard", () => {
  it("LPM mendapat rekap, akreditasi, dan laporan PPEPP", async () => {
    pasang({ "GET /api/saya": () => Response.json(saya("lpm")) });
    tampil(<DashboardIndikator varian="Mutu" />);
    const bagian = await screen.findByRole("region", { name: "Unduh laporan" });
    await within(bagian).findByRole("link", { name: "Unduh Laporan PPEPP (CSV)" });
    expect(within(bagian).getAllByRole("link")).toHaveLength(6);
  });

  it("Dekan dan Kaprodi tidak ditawari laporan PPEPP yang pasti ditolak server", async () => {
    pasang({ "GET /api/saya": () => Response.json(saya("dekan")) });
    tampil(<DashboardIndikator varian="Pimpinan" />);
    const bagian = await screen.findByRole("region", { name: "Unduh laporan" });
    expect(within(bagian).getAllByRole("link")).toHaveLength(4);
    expect(within(bagian).queryByRole("link", { name: /PPEPP/ })).not.toBeInTheDocument();
  });

  it("dashboard Mitra hanya menawarkan daftar mitra", async () => {
    pasang();
    tampil(<DashboardMitra />);
    const bagian = await screen.findByRole("region", { name: "Unduh laporan" });
    expect(within(bagian).getAllByRole("link").map((a) => a.getAttribute("aria-label"))).toEqual(["Unduh Daftar mitra (CSV)", "Unduh Daftar mitra (PDF)"]);
  });
});
