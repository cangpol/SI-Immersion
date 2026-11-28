import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanSinkronSiakad } from "../siakad/HalamanSinkronSiakad";
import { HalamanDetailPengguna } from "./HalamanDetailPengguna";
import { HalamanImporPengguna } from "./HalamanImporPengguna";
import { HalamanPengguna } from "./HalamanPengguna";

const RUTE = [
  { path: "/modul/pengguna", element: <HalamanPengguna /> },
  { path: "/modul/pengguna/impor", element: <HalamanImporPengguna /> },
  { path: "/modul/pengguna/:id", element: <HalamanDetailPengguna /> },
  { path: "/modul/siakad", element: <HalamanSinkronSiakad /> },
];

const PILIHAN = {
  peran: [
    { peran: "kaprodi", label: "Kaprodi", cakupan: "prodi" },
    { peran: "rektor", label: "Rektor", cakupan: "tidak" },
  ],
  prodi: [{ id: "ti", kode: "TI", nama: "Teknik Informatika" }],
  fakultas: ["Fakultas Sains"],
};

const peran = (tambahan: object = {}) => ({
  id: "pp1",
  peran: "dosen_pembimbing",
  label: "Dosen Pembimbing",
  cakupan: "Teknik Informatika",
  berlaku_mulai: "2026-11-01",
  berlaku_sampai: null,
  status: "berlaku",
  boleh_dicabut: true,
  dikelola_di: null,
  bimbingan_terdampak: 2,
  ...tambahan,
});

const detail = (tambahan: object = {}) => ({
  id: "u1",
  nama: "Ani Dosen",
  email: "ani@contoh.test",
  tipe: "kampus",
  aktif: true,
  tertaut_sso: false,
  diri_sendiri: false,
  nidn: "0099",
  boleh_diberi_peran: true,
  peran: [peran()],
  ...tambahan,
});

function server(tambahan: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json({ ...SAYA_STAF, menu: ["pengguna", "siakad"] }),
    "GET /api/pengguna": () =>
      Response.json({
        pengguna: [{ id: "u1", nama: "Ani Dosen", email: "ani@contoh.test", tipe: "kampus", aktif: true, peran: ["dosen_pembimbing"] }],
        total: 1,
        halaman: 1,
        ukuran: 20,
      }),
    "GET /api/pengguna/pilihan": () => Response.json(PILIHAN),
    "GET /api/pengguna/u1": () => Response.json(detail()),
    "POST /api/pengguna/u1/peran": () => new Response(null, { status: 204 }),
    "POST /api/pengguna/peran/pp1/cabut": () => new Response(null, { status: 204 }),
    ...tambahan,
  });
}

const periksaAksesibilitas = async (el: Element) => {
  const hasil = await axe(el, { rules: { "color-contrast": { enabled: false } } }); // jsdom tidak menghitung warna
  expect(hasil.violations).toEqual([]);
};

afterEach(() => vi.unstubAllGlobals());

describe("Pengguna dan Peran", () => {
  it("menampilkan pengguna dan menaut ke pengelolaan perannya", async () => {
    server();
    const { container } = tampilRute(RUTE, "/modul/pengguna");
    expect(await screen.findByRole("link", { name: "Kelola peran Ani Dosen" })).toHaveAttribute("href", "/modul/pengguna/u1");
    expect(screen.getByRole("link", { name: "Impor dosen dan pejabat" })).toHaveAttribute("href", "/modul/pengguna/impor");
    await periksaAksesibilitas(container);
  });

  it("memberi peran dengan cakupan prodi; tombol aktif setelah cakupan diisi", async () => {
    const panggilan = server();
    const { container } = tampilRute(RUTE, "/modul/pengguna/u1");
    await screen.findByRole("heading", { name: "Ani Dosen", level: 1 });
    await screen.findByRole("option", { name: "Kaprodi" });
    const tombol = screen.getByRole("button", { name: "Beri peran" });
    expect(tombol).toBeDisabled();
    await userEvent.selectOptions(screen.getByLabelText("Peran"), "kaprodi");
    expect(tombol).toBeDisabled();
    await userEvent.selectOptions(screen.getByLabelText("Prodi"), "ti");
    await periksaAksesibilitas(container);
    await userEvent.click(tombol);
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ peran: "kaprodi", prodi_id: "ti" });
    expect(await screen.findByText("Peran diberikan")).toBeInTheDocument();
  });

  it("mencabut peran memperingatkan bimbingan yang terdampak dan mewajibkan alasan", async () => {
    const panggilan = server();
    tampilRute(RUTE, "/modul/pengguna/u1");
    await userEvent.click(await screen.findByRole("button", { name: "Cabut peran Dosen Pembimbing" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("Masih membimbing 2 mahasiswa");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cabut peran" }));
    expect(within(dialog).getByText(/Tulis alasan pencabutan/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
    await userEvent.type(within(dialog).getByLabelText("Alasan pencabutan"), "Tugas belajar");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cabut peran" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ alasan: "Tugas belajar" });
  });

  it("akun sendiri tidak menawarkan beri atau cabut peran", async () => {
    server({
      "GET /api/pengguna/u1": () =>
        Response.json(detail({ diri_sendiri: true, boleh_diberi_peran: false, peran: [peran({ boleh_dicabut: false })] })),
    });
    tampilRute(RUTE, "/modul/pengguna/u1");
    expect(await screen.findByText(/Peran Anda sendiri tidak dapat diubah/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Cabut peran/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Beri peran" })).not.toBeInTheDocument();
  });

  it("impor CSV: pratinjau dulu, baru terapkan; baris ditolak disertai alasan", async () => {
    const panggilan = server({
      "POST /api/pengguna/impor": (req) =>
        Response.json({
          diterapkan: new URL(req.url).searchParams.get("mode") === "terapkan",
          diterima: [{ nomor: 2, email: "baru@contoh.test", peran: "Rektor", keterangan: "Pengguna baru didaftarkan; peran ditambahkan" }],
          ditolak: [{ nomor: 3, alasan: "kode_prodi \"ZZ\" tidak dikenal" }],
        }),
    });
    const { container } = tampilRute(RUTE, "/modul/pengguna/impor");
    const pratinjau = await screen.findByRole("button", { name: "Pratinjau" });
    expect(pratinjau).toBeDisabled();
    await userEvent.upload(screen.getByLabelText("Berkas CSV"), new File(["nama,email,peran\n"], "p.csv", { type: "text/csv" }));
    await userEvent.click(pratinjau);
    expect(await screen.findByText("Pratinjau. Belum ada yang disimpan.")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Baris ditolak" })).toHaveTextContent("Baris 3: kode_prodi");
    await periksaAksesibilitas(container);
    expect(panggilan.filter((p) => p.metode === "POST").map((p) => p.query)).toEqual(["?mode=pratinjau"]);
    await userEvent.click(screen.getByRole("button", { name: "Terapkan 1 baris" }));
    expect(await screen.findByText("Sudah diterapkan.")).toBeInTheDocument();
    expect(panggilan.filter((p) => p.metode === "POST").at(-1)?.query).toBe("?mode=terapkan");
  });
});

const STATUS_SINKRON = {
  terakhir_pada: "2026-11-26T19:00:00Z",
  jumlah_mahasiswa: 12,
  jumlah_aktif: 11,
  impor_terakhir: { waktu: "2026-11-26T19:00:00Z", sumber: "siakad.csv", oleh: null, dibuat: 1, diperbarui: 2, tetap: 9, ditolak: 0 },
  sinkron_folder: false,
  boleh_unggah: true,
  alasan_tidak_bisa_unggah: null,
};

describe("Sinkron SIAKAD", () => {
  it("menampilkan waktu sinkron WIB dan pratinjau tanpa nilai akademik", async () => {
    server({
      "GET /api/siakad/sinkron": () => Response.json(STATUS_SINKRON),
      "POST /api/siakad/sinkron": () =>
        Response.json({
          diterapkan: false,
          hasil: {
            sumber: "unggahan: s.csv",
            dibuat: 0,
            diperbarui: 1,
            tetap: 0,
            ditolak: [],
            perubahan: [{ nim: "2201", nama: "Ani", jenis: "diperbarui", kolom: ["ipk", "sks_lulus"] }],
          },
        }),
    });
    const { container } = tampilRute(RUTE, "/modul/siakad");
    expect(await screen.findByText(/27 Nov 2026, 02\.00 WIB, siakad\.csv, oleh job otomatis/)).toBeInTheDocument();
    await userEvent.upload(screen.getByLabelText("Berkas CSV"), new File(["nim\n"], "s.csv", { type: "text/csv" }));
    await userEvent.click(screen.getByRole("button", { name: "Pratinjau" }));
    expect(await screen.findByRole("list", { name: "Mahasiswa yang berubah" })).toHaveTextContent("Berubah: IPK, SKS lulus");
    expect(screen.getByRole("button", { name: "Terapkan 1 baris" })).toBeEnabled();
    await periksaAksesibilitas(container);
  });

  it("menjelaskan mengapa unggahan mati saat sinkron folder aktif, dan punya empty state", async () => {
    server({
      "GET /api/siakad/sinkron": () =>
        Response.json({
          ...STATUS_SINKRON,
          terakhir_pada: null,
          impor_terakhir: null,
          sinkron_folder: true,
          boleh_unggah: false,
          alasan_tidak_bisa_unggah: "Sinkron otomatis dari folder sedang aktif.",
        }),
    });
    tampilRute(RUTE, "/modul/siakad");
    expect(await screen.findByText("Belum pernah sinkron")).toBeInTheDocument();
    expect(screen.getByText("Sinkron otomatis dari folder sedang aktif.")).toBeInTheDocument();
    expect(screen.queryByLabelText("Berkas CSV")).not.toBeInTheDocument();
  });
});
