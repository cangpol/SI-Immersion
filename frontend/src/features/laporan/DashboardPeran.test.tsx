import { screen, within } from "@testing-library/react";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { DashboardBerkasSaya } from "./DashboardBerkasSaya";
import { DashboardBimbingan } from "./DashboardBimbingan";
import { DashboardKeuangan } from "./DashboardKeuangan";
import { DashboardMitra } from "./DashboardMitra";

const PERIODE = [{ id: "pr1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];

const BERKAS = (ubah: Record<string, unknown> = {}) => ({
  berkas: {
    berkas_id: "b1",
    periode: "Angkatan 2026",
    status: "dinilai",
    status_label: "Dinilai",
    tahap: 7,
    logbook: { draf: 0, diajukan: 1, dikonfirmasi_mentor: 1, divalidasi_pembimbing: 8 },
    nilai: [
      { semester: 1, status: "ditetapkan", nilai: 82.5, huruf: "A" },
      { semester: 2, status: "dibuka", nilai: null, huruf: null },
    ],
    sks_direkognisi: 12,
    total_sks: 40,
    keuangan: { lunas: false, belum_lunas: 1, belum_terbit: 0 },
    ...ubah,
  },
});

const BIMBINGAN = {
  mahasiswa: [
    { berkas_id: "b1", nim: "A1", mahasiswa: "Ani", status: "berjalan", status_label: "Berjalan", logbook_menunggu: 2, peringatan: ["logbook_telat"], penilaian_terbuka: [1] },
    { berkas_id: "b2", nim: "A2", mahasiswa: "Budi", status: "berjalan", status_label: "Berjalan", logbook_menunggu: 0, peringatan: [], penilaian_terbuka: [] },
  ],
  logbook_menunggu: 2,
  dengan_peringatan: 1,
};

const MITRA = (ubah: Record<string, unknown> = {}) => ({
  periode_id: "pr1",
  periode: "Angkatan 2026",
  periode_berikutnya: "Angkatan 2027",
  mitra: [
    { mitra_id: "m1", nama: "PT Alfa", kandidat_diajukan: 1, kandidat_diterima: 2, peserta: 3, kapasitas_berikutnya: 7 },
    { mitra_id: "m2", nama: "PT Beta", kandidat_diajukan: 0, kandidat_diterima: 1, peserta: 1, kapasitas_berikutnya: 0 },
  ],
  ...ubah,
});

const KEUANGAN = (ubah: Record<string, unknown> = {}) => ({
  periode_id: "pr1",
  periode: "Angkatan 2026",
  program: [{ skema: "Internship/Co-op", komponen: 1, ditagih: 2000000, lunas: 1000000, belum_lunas: 1000000, persen_lunas: 50 }],
  tertahan: [{ berkas_id: "b1", nim: "A1", mahasiswa: "Ani", belum_lunas: 1, belum_terbit: 0 }],
  ...ubah,
});

function pasang(peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/laporan/berkas-saya": () => Response.json(BERKAS()),
    "GET /api/laporan/bimbingan": () => Response.json(BIMBINGAN),
    "GET /api/laporan/mitra": () => Response.json(MITRA()),
    "GET /api/laporan/keuangan": () => Response.json(KEUANGAN()),
    ...peta,
  });
}

const tampil = (el: React.ReactElement) => tampilRute([{ path: "/", element: el }], "/");
afterEach(() => vi.unstubAllGlobals());
const AKSES = { kode: "dilarang", pesan: "Peran Anda tidak memiliki izin untuk aksi ini. Hubungi Biro IT bila seharusnya Anda memilikinya." };

describe("Pemilih periode dashboard", () => {
  it("periode gagal dimuat: menampilkan pesan server, bukan Belum ada periode", async () => {
    pasang({ "GET /api/periode": () => Response.json(AKSES, { status: 403 }) });
    tampil(<DashboardMitra />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Hubungi Biro IT");
    expect(screen.queryByText("Belum ada periode")).not.toBeInTheDocument();
  });

  it("tanpa periode: tautan ke modul Program hanya bagi yang menunya punya", async () => {
    const kosong = { "GET /api/periode": () => Response.json([]) };
    pasang({ ...kosong, "GET /api/saya": () => Response.json({ ...SAYA_STAF, menu: ["keuangan"] }) });
    const { unmount } = tampil(<DashboardKeuangan />);
    expect(await screen.findByText("Belum ada periode")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Buka modul Program" })).not.toBeInTheDocument();
    unmount();
    pasang({ ...kosong, "GET /api/saya": () => Response.json(SAYA_STAF) });
    tampil(<DashboardKeuangan />);
    expect(await screen.findByRole("link", { name: "Buka modul Program" })).toBeInTheDocument();
  });
});

describe("Dashboard Berkas Saya", () => {
  it("menampilkan logbook, SKS, nilai semester, dan administrasi dari server", async () => {
    pasang();
    tampil(<DashboardBerkasSaya />);
    expect(await screen.findByText("12 dari 40")).toBeInTheDocument();
    expect(screen.getByText("2 menunggu konfirmasi atau validasi")).toBeInTheDocument();
    expect(screen.getByText("1 tagihan belum lunas")).toBeInTheDocument();
    const tabel = screen.getByRole("table", { name: "Nilai per semester" });
    expect(within(tabel).getByRole("row", { name: /Semester 1/ })).toHaveTextContent("82,50 (A)");
    expect(within(tabel).getByRole("row", { name: /Semester 2/ })).toHaveTextContent("Belum ada");
  });

  it("administrasi lunas ditandai dengan teks dan ikon, tanpa pesan penahan", async () => {
    pasang({ "GET /api/laporan/berkas-saya": () => Response.json(BERKAS({ keuangan: { lunas: true, belum_lunas: 0, belum_terbit: 0 } })) });
    tampil(<DashboardBerkasSaya />);
    expect(await screen.findByText("Lunas")).toBeInTheDocument();
    expect(screen.queryByText(/Rekognisi baru dapat diposting/)).not.toBeInTheDocument();
  });

  it("belum punya berkas: empty state menjelaskan cara memulai", async () => {
    pasang({ "GET /api/laporan/berkas-saya": () => Response.json({ berkas: null }) });
    tampil(<DashboardBerkasSaya />);
    expect(await screen.findByText("Anda belum punya berkas Immersion")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardBerkasSaya />);
    await screen.findByRole("table", { name: "Nilai per semester" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Dashboard Bimbingan", () => {
  it("menampilkan mahasiswa, logbook menunggu, dan peringatan dini dengan teks", async () => {
    pasang();
    tampil(<DashboardBimbingan />);
    const daftar = await screen.findByRole("list", { name: "Mahasiswa bimbingan" });
    const ani = within(daftar).getAllByRole("listitem")[0]!;
    expect(ani).toHaveTextContent("2 logbook menunggu Anda");
    expect(ani).toHaveTextContent("semester 1");
    expect(within(ani).getByText("Logbook telat")).toBeInTheDocument();
    const budi = within(daftar).getAllByRole("listitem")[1]!;
    expect(budi).toHaveTextContent("Tidak ada logbook menunggu");
    expect(within(budi).queryByText("Logbook telat")).not.toBeInTheDocument();
  });

  it("tanpa mahasiswa: empty state menjelaskan kapan mahasiswa muncul", async () => {
    pasang({ "GET /api/laporan/bimbingan": () => Response.json({ mahasiswa: [], logbook_menunggu: 0, dengan_peringatan: 0 }) });
    tampil(<DashboardBimbingan />);
    expect(await screen.findByText("Belum ada mahasiswa bimbingan")).toBeInTheDocument();
  });

  it("galat 403 menjelaskan cara memperbaikinya", async () => {
    pasang({ "GET /api/laporan/bimbingan": () => Response.json(AKSES, { status: 403 }) });
    tampil(<DashboardBimbingan />);
    expect(await screen.findByRole("alert")).toHaveTextContent(/Hubungi Biro IT/);
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardBimbingan />);
    await screen.findByRole("list", { name: "Mahasiswa bimbingan" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Dashboard Mitra", () => {
  it("menampilkan kandidat, peserta, dan kapasitas periode berikutnya per mitra", async () => {
    const panggilan = pasang();
    tampil(<DashboardMitra />);
    const tabel = await screen.findByRole("table", { name: "Kandidat, peserta, dan kapasitas per mitra" });
    expect(within(tabel).getByRole("columnheader", { name: "Kapasitas Angkatan 2027" })).toBeInTheDocument();
    const alfa = within(tabel).getByRole("row", { name: /PT Alfa/ });
    expect(alfa).toHaveTextContent("1237");
    expect(panggilan.find((p) => p.path === "/api/laporan/mitra")!.query).toBe("?periode_id=pr1");
  });

  it("periode berikutnya belum dijadwalkan dijelaskan", async () => {
    pasang({ "GET /api/laporan/mitra": () => Response.json(MITRA({ periode_berikutnya: null })) });
    tampil(<DashboardMitra />);
    expect(await screen.findByText(/Periode berikutnya belum dijadwalkan/)).toBeInTheDocument();
  });

  it("tanpa mitra aktif: empty state menunjukkan siapa yang memverifikasi", async () => {
    pasang({ "GET /api/laporan/mitra": () => Response.json(MITRA({ mitra: [] })) });
    tampil(<DashboardMitra />);
    expect(await screen.findByText("Belum ada mitra aktif")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardMitra />);
    await screen.findByRole("table", { name: "Kandidat, peserta, dan kapasitas per mitra" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Dashboard Keuangan", () => {
  it("menampilkan pelunasan per program dalam rupiah dan berkas tertahan", async () => {
    pasang();
    tampil(<DashboardKeuangan />);
    const tabel = await screen.findByRole("table", { name: "Persentase tagihan yang sudah lunas per program" });
    expect(within(tabel).getByRole("row", { name: /Internship\/Co-op/ })).toHaveTextContent(/50,0%/);
    expect(within(tabel).getByText(/Rp\s?1\.000\.000 dari Rp\s?2\.000\.000/)).toBeInTheDocument();
    const daftar = screen.getByRole("list", { name: "Daftar berkas tertahan" });
    expect(daftar).toHaveTextContent("Ani");
    expect(daftar).toHaveTextContent("1 tagihan belum lunas");
    expect(screen.getByRole("link", { name: "Buka modul Keuangan" })).toHaveAttribute("href", "/modul/keuangan");
  });

  it("tanpa tagihan: persen kosong tampil Belum ada data, bukan 0%", async () => {
    pasang({ "GET /api/laporan/keuangan": () => Response.json(KEUANGAN({ program: [{ skema: "Riset", komponen: 0, ditagih: 0, lunas: 0, belum_lunas: 0, persen_lunas: null }], tertahan: [] })) });
    tampil(<DashboardKeuangan />);
    const tabel = await screen.findByRole("table", { name: "Persentase tagihan yang sudah lunas per program" });
    expect(within(tabel).getByText("Belum ada data")).toBeInTheDocument();
    expect(screen.getByText(/Tidak ada berkas yang tertahan/)).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil(<DashboardKeuangan />);
    await screen.findByRole("list", { name: "Daftar berkas tertahan" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
