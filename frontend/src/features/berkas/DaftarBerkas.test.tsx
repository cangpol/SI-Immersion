import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanLaporan } from "../laporan/HalamanLaporan";
import { HalamanPantauBerkas } from "../pelaksanaan/HalamanPantauBerkas";
import { HalamanPelaksanaan } from "../pelaksanaan/HalamanPelaksanaan";
import { TinjauLogbook } from "../pelaksanaan/TinjauLogbook";
import { HalamanPresensi } from "../presensi/HalamanPresensi";
import { HalamanBerkasSaya, HalamanDetailBerkas } from "./HalamanBerkas";

const BIRO = { ...SAYA_STAF, menu: ["berkas", "pelaksanaan", "presensi", "laporan", "program"] };
const PIC = { ...SAYA_STAF, nama: "PIC", tipe: "mitra", peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", nilai: "m1" } }], menu: ["mitra", "pelaksanaan"] };

const BARIS = (ubah: Record<string, unknown> = {}) => ({
  id: "b1",
  mahasiswa: "Ani Lestari",
  nim: "A1",
  prodi: "Informatika",
  periode: "Angkatan 2026",
  skema: "Internship/Co-op",
  status: "berjalan",
  status_label: "Berjalan",
  mitra: "PT Alfa",
  pembimbing: "Dr. Budi",
  boleh_buka_pelaksanaan: true,
  pelaksanaan: { logbook_menunggu_mentor: 2, logbook_menunggu_dosen: 1, logbook_divalidasi: 5, presensi_menunggu: 3, hari_hadir: 15, hari_wajib: 20, persen_hadir: 75 },
  ...ubah,
});
const halaman = (berkas: object[]) => ({ berkas, total: berkas.length, halaman: 1, ukuran: 20 });

const RUTE = [
  { path: "/", element: <p>Beranda</p> },
  { path: "/modul/berkas", element: <HalamanBerkasSaya /> },
  { path: "/modul/berkas/:id", element: <HalamanDetailBerkas /> },
  { path: "/modul/pelaksanaan", element: <HalamanPelaksanaan /> },
  { path: "/modul/pelaksanaan/berkas/:berkasId", element: <HalamanPantauBerkas /> },
  { path: "/modul/pelaksanaan/tinjau/logbook/:berkasId/:minggu", element: <TinjauLogbook /> },
  { path: "/modul/presensi", element: <HalamanPresensi /> },
  { path: "/modul/laporan", element: <HalamanLaporan /> },
];

function pasang(saya: object, ekstra: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/berkas": () => Response.json(halaman([BARIS()])),
    ...ekstra,
  });
}

afterEach(() => vi.unstubAllGlobals());

describe("Menu Berkas untuk Biro", () => {
  it("mendaftar berkas, menyaring tahap di server, dan kembali ke daftar dari rinciannya", async () => {
    const panggilan = pasang(BIRO);
    tampilRute(RUTE, "/modul/berkas");
    const tabel = await screen.findByRole("table", { name: "Cari berkas mahasiswa" });
    expect(await within(tabel).findByText("Ani Lestari")).toBeInTheDocument();
    expect(within(tabel).getByText("Dr. Budi")).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByLabelText("Tahap"), "pelaksanaan");
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/berkas" && p.query.includes("kelompok=pelaksanaan"))).toBe(true));

    await userEvent.click(await screen.findByRole("link", { name: "Buka berkas Ani Lestari" }));
    expect(await screen.findByRole("link", { name: "Kembali ke Berkas" })).toHaveAttribute("href", "/modul/berkas");
  });

  it("menampilkan galat server dengan tombol coba lagi", async () => {
    pasang(BIRO, { "GET /api/berkas": () => Response.json({ kode: "internal", pesan: "Server sedang sibuk. Coba lagi sebentar." }, { status: 500 }) });
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("alert")).toHaveTextContent("Server sedang sibuk");
    expect(screen.getByRole("button", { name: "Coba lagi" })).toBeInTheDocument();
  });
});

describe("Menu Pelaksanaan untuk pemantau", () => {
  it("Biro melihat jumlah logbook dan membuka daftar minggunya, lalu kembali ke daftar itu", async () => {
    pasang(BIRO, {
      "GET /api/berkas/b1": () => Response.json({ id: "b1", mahasiswa: "Ani Lestari", nim: "A1", prodi: "Informatika" }),
      "GET /api/pelaksanaan/berkas/b1/logbook": () =>
        Response.json({
          berkas_id: "b1",
          boleh_mengisi: false,
          minggu: [
            { minggu_mulai: "2026-11-09", minggu_selesai: "2026-11-15", nomor: 2, logbook_id: null, status: "belum_diisi", status_label: "Belum diisi", tenggat: "2026-11-16T16:59:59Z", terlambat: true, jumlah_hari_terisi: 0, bisa_diisi: false },
            { minggu_mulai: "2026-11-02", minggu_selesai: "2026-11-08", nomor: 1, logbook_id: "l1", status: "diajukan", status_label: "Diajukan", tenggat: "2026-11-09T16:59:59Z", terlambat: false, jumlah_hari_terisi: 5, bisa_diisi: false },
          ],
        }),
      "GET /api/pelaksanaan/berkas/b1/laporan": () => Response.json({ berkas_id: "b1", slot: [] }),
    });
    const { container } = tampilRute(RUTE, "/modul/pelaksanaan");
    expect(await screen.findByText("2 menunggu Mentor")).toBeInTheDocument();
    expect(screen.getByText("75,0%")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("link", { name: "Buka logbook Ani Lestari" }));

    expect(await screen.findByRole("heading", { name: "Ani Lestari" })).toBeInTheDocument();
    const daftar = await screen.findByRole("list", { name: "Daftar logbook" });
    // Minggu yang belum diisi tidak punya isi untuk dibaca.
    expect(within(daftar).getAllByRole("link")).toHaveLength(1);
    expect(await screen.findByText("Belum ada laporan yang diminta program ini.")).toBeInTheDocument();
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
    await userEvent.click(within(daftar).getByRole("link", { name: "Baca logbook minggu ke-1" }));
    expect(await screen.findByRole("link", { name: "Kembali ke daftar logbook" })).toHaveAttribute("href", "/modul/pelaksanaan/berkas/b1");
  });

  it("PIC Mitra hanya melihat jumlahnya, tanpa tautan ke isi logbook", async () => {
    pasang(PIC, { "GET /api/berkas": () => Response.json(halaman([BARIS({ boleh_buka_pelaksanaan: false })])) });
    tampilRute(RUTE, "/modul/pelaksanaan");
    expect(await screen.findByText("5 divalidasi")).toBeInTheDocument();
    expect(screen.getByText("Ringkasan saja")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /Buka logbook/ })).not.toBeInTheDocument();
  });
});

describe("Menu Presensi", () => {
  it("Biro melihat persentase per program dan per mahasiswa; tanpa data tampil sebagai belum ada data, bukan 0%", async () => {
    pasang(BIRO, {
      "GET /api/berkas": () => Response.json(halaman([BARIS(), BARIS({ id: "b2", mahasiswa: "Budi", pelaksanaan: { ...BARIS().pelaksanaan, hari_hadir: 0, hari_wajib: 0, persen_hadir: null } })])),
      "GET /api/presensi/ringkasan": () => Response.json([{ program_id: "p1", skema: "Internship/Co-op", periode: "Angkatan 2026", peserta: 2, hari_hadir: 15, hari_wajib: 20, persen_hadir: 75 }]),
    });
    tampilRute(RUTE, "/modul/presensi");
    expect(await screen.findByText("75,0% (2 peserta)")).toBeInTheDocument();
    expect(await screen.findByText("15 dari 20 hari")).toBeInTheDocument();
    expect(screen.getByText("Belum ada data")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Buka kehadiran Ani Lestari" })).toHaveAttribute("href", "/modul/pelaksanaan/kehadiran/b1");
  });

  it("mahasiswa langsung mendapat tab Presensi yang sama dengan modul Pelaksanaan", async () => {
    pasang(
      { ...SAYA_STAF, peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas", "pelaksanaan", "presensi"] },
      { "GET /api/pendaftaran/saya": () => Response.json({ berkas_id: "b1", mahasiswa: {}, program_tersedia: [] }) },
    );
    tampilRute(RUTE, "/modul/presensi");
    expect(await screen.findByRole("tab", { name: "Presensi" })).toHaveAttribute("aria-selected", "true");
  });

  it("Mentor tidak meminta ringkasan program yang akan ditolak server", async () => {
    const panggilan = pasang({ ...SAYA_STAF, peran: [{ peran: "mentor_mitra", cakupan: { jenis: "mitra", nilai: "m1" } }], menu: ["pelaksanaan", "presensi"] });
    tampilRute(RUTE, "/modul/presensi");
    expect(await screen.findByText("Ani Lestari")).toBeInTheDocument();
    expect(panggilan.some((p) => p.path === "/api/presensi/ringkasan")).toBe(false);
  });
});

describe("Menu Laporan", () => {
  it("menawarkan unduhan periode, dan menolak peran tanpa menu Laporan", async () => {
    pasang(BIRO, { "GET /api/periode": () => Response.json([{ id: "pr1", nama: "Angkatan 2026" }]) });
    const { unmount } = tampilRute(RUTE, "/modul/laporan");
    expect(await screen.findByRole("link", { name: "Unduh Rekap periode (PDF)" })).toHaveAttribute("href", "/api/laporan/ekspor/rekap_periode?periode_id=pr1&format=pdf");
    unmount();
    pasang(PIC);
    tampilRute(RUTE, "/modul/laporan");
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
  });
});
