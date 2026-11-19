import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanKeuangan } from "./HalamanKeuangan";

const peran = (p: string) => ({ peran: p, cakupan: { jenis: "global" } });
const orang = (nama: string, p: string, menu = ["keuangan"]) => ({ ...SAYA_STAF, nama, menu, peran: [peran(p)] });
const KEUANGAN = orang("Biro Keuangan", "biro_keuangan");
const STAF = orang("Staf Biro", "staf_biro_immersion");
const BAA = orang("BAA", "baa");

const PROGRAM = { id: "pg1", periode: "Angkatan 2026", skema: "Internship/Co-op", status: "dibuka", komponen: 1, tagihan_belum_lunas: 1, tagihan_lunas: 0 };
const tagihan = (ubah: Record<string, unknown> = {}) => ({
  id: "t1",
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  komponen: "Asuransi",
  jumlah: 500000,
  status: "belum_lunas",
  diterbitkan_pada: "2026-11-18T03:00:00Z",
  dilunasi_pada: null,
  sumber_lunas: null,
  aksi_tersedia: [],
  ...ubah,
});

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/keuangan/program": () => Response.json([PROGRAM]),
    "GET /api/keuangan/program/pg1/komponen": () => Response.json([{ id: "k1", nama: "Asuransi", jumlah: 500000 }]),
    "GET /api/keuangan/tagihan": () => Response.json([tagihan({ aksi_tersedia: saya === KEUANGAN ? ["konfirmasi_lunas"] : [] })]),
    ...peta,
  });
}

const rute = [{ path: "/modul/keuangan", element: <HalamanKeuangan /> }];

afterEach(() => vi.unstubAllGlobals());

describe("Keuangan", () => {
  it("menampilkan komponen biaya dan tagihan dengan rupiah dan status teks + ikon", async () => {
    pasang(KEUANGAN);
    tampilRute(rute, "/modul/keuangan");
    const komponen = await screen.findByRole("list", { name: "Komponen biaya" });
    expect(within(komponen).getByText("Rp 500.000")).toBeInTheDocument();
    const daftar = await screen.findByRole("list", { name: "Daftar tagihan" });
    expect(within(daftar).getByText("Belum lunas")).toBeInTheDocument();
    expect(within(daftar).getByText(/Asuransi · Rp 500\.000/)).toBeInTheDocument();
  });

  it("Biro Keuangan menambah komponen: jumlah rupiah penuh dikirim sebagai angka", async () => {
    const panggilan = pasang(KEUANGAN, { "POST /api/keuangan/program/pg1/komponen": () => Response.json({ id: "k2", nama: "Seragam", jumlah: 250000 }, { status: 201 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/keuangan");
    await user.type(await screen.findByLabelText("Nama komponen"), "Seragam");
    await user.type(screen.getByLabelText("Jumlah (rupiah)"), "250.000");
    await user.click(screen.getByRole("button", { name: "Tambah komponen" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ nama: "Seragam", jumlah: 250000 });
  });

  it("menolak jumlah tidak sah tanpa memanggil server", async () => {
    const panggilan = pasang(KEUANGAN);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/keuangan");
    await user.type(await screen.findByLabelText("Nama komponen"), "Seragam");
    await user.type(screen.getByLabelText("Jumlah (rupiah)"), "12,5");
    await user.click(screen.getByRole("button", { name: "Tambah komponen" }));
    expect(await screen.findByText(/rupiah penuh lebih dari 0/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
  });

  it("menerbitkan tagihan tanpa isian apa pun", async () => {
    const panggilan = pasang(KEUANGAN, { "POST /api/keuangan/program/pg1/tagihan": () => Response.json({ diterbitkan: 3 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/keuangan");
    await user.click(await screen.findByRole("button", { name: "Terbitkan tagihan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toBeUndefined();
    expect(await screen.findByText("3 tagihan baru.")).toBeInTheDocument();
  });

  it("konfirmasi lunas hanya dari aksi_tersedia server dan hanya mengirim aksi", async () => {
    const panggilan = pasang(KEUANGAN, { "POST /api/keuangan/tagihan/t1/aksi": () => Response.json(tagihan({ status: "lunas" })) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/keuangan");
    await user.click(await screen.findByRole("button", { name: /Konfirmasi lunas Ani Lestari Asuransi/ }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Konfirmasi lunas" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "konfirmasi_lunas" });
  });

  it("Staf dan BAA hanya membaca: tanpa formulir, tombol terbit, maupun konfirmasi", async () => {
    for (const saya of [STAF, BAA]) {
      pasang(saya);
      const { unmount } = tampilRute(rute, "/modul/keuangan");
      await screen.findByRole("list", { name: "Daftar tagihan" });
      expect(screen.queryByLabelText("Nama komponen")).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /Terbitkan tagihan|Konfirmasi lunas/ })).not.toBeInTheDocument();
      unmount();
      vi.unstubAllGlobals();
    }
  });

  it("menyaring tagihan dari server", async () => {
    const panggilan = pasang(KEUANGAN);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/keuangan");
    await user.selectOptions(await screen.findByLabelText("Tampilkan tagihan"), "lunas");
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/keuangan/tagihan" && p.query.includes("status=lunas"))).toBe(true));
  });

  it("menampilkan empty state yang menunjukkan langkah berikutnya", async () => {
    pasang(KEUANGAN, {
      "GET /api/keuangan/program/pg1/komponen": () => Response.json([]),
      "GET /api/keuangan/tagihan": () => Response.json([]),
    });
    tampilRute(rute, "/modul/keuangan");
    expect(await screen.findByText("Belum ada tagihan")).toBeInTheDocument();
    expect(screen.getByText(/Program tanpa komponen dianggap tidak ada yang harus dibayar/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Terbitkan tagihan" })).toBeDisabled();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(KEUANGAN);
    const { container } = tampilRute(rute, "/modul/keuangan");
    await screen.findByRole("list", { name: "Daftar tagihan" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
