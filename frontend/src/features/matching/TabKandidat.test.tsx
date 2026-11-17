import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type Panggilan } from "../../test-utils";
import { TabKandidat } from "./TabKandidat";

const KAND = (ubah: Record<string, unknown> = {}) => ({
  id: "k1",
  lowongan_id: "l1",
  lowongan: "Analis Data",
  status: "diajukan",
  alasan: null,
  mahasiswa: "Ani Lestari",
  prodi: "Informatika",
  minat: "analisis data",
  motivasi: "Ingin belajar dari praktisi.",
  dokumen: [
    { id: "d1", jenis: "cv", nama: "cv-ani.pdf" },
    { id: "d2", jenis: "portofolio", nama: "porto.pdf" },
  ],
  diajukan_pada: "2026-11-12T03:00:00Z",
  ...ubah,
});

function pasang(kandidat: object[], ekstra = {}) {
  return pasangServer({
    "GET /api/matching/kandidat": () => Response.json({ kandidat }),
    "POST /api/kandidat/k1/aksi": (_req, body) =>
      Response.json({ kandidat_id: "k1", status: (body as { aksi: string }).aksi === "terima" ? "diterima" : "ditolak", status_berkas: "diterima_mitra" }),
    ...ekstra,
  });
}
const tampil = () => tampilRute([{ path: "/", element: <TabKandidat /> }], "/");
const post = (p: Panggilan[]) => p.filter((x) => x.metode === "POST");

afterEach(() => vi.unstubAllGlobals());

describe("Tab Kandidat (PIC Mitra)", () => {
  it("menampilkan minat, motivasi, dan dokumen; tidak ada IPK, SKS, nilai, atau NIM", async () => {
    pasang([KAND()]);
    const { container } = tampil();
    const kartu = await screen.findByRole("region", { name: "Kandidat Ani Lestari untuk Analis Data" });
    expect(within(kartu).getByText("analisis data")).toBeInTheDocument();
    expect(within(kartu).getByText("Ingin belajar dari praktisi.")).toBeInTheDocument();
    expect(within(kartu).getByText("Menunggu keputusan mitra")).toBeInTheDocument();
    expect(within(kartu).getByRole("button", { name: "Unduh CV cv-ani.pdf" })).toBeInTheDocument();
    expect(within(kartu).getByRole("button", { name: "Unduh Portofolio porto.pdf" })).toBeInTheDocument();
    expect(screen.getByText("1 kandidat menunggu keputusan Anda.")).toBeInTheDocument();
    expect(container.textContent ?? "").not.toMatch(/IPK|SKS|NIM|Nilai/i);
  });

  it("menerima: konfirmasi dulu, lalu hanya aksi yang dikirim (bukan status)", async () => {
    const panggilan = pasang([KAND()]);
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Terima Ani Lestari" }));
    const dialog = await screen.findByRole("dialog", { name: "Terima Ani Lestari?" });
    expect(post(panggilan)).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole("button", { name: "Terima kandidat" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]).toMatchObject({ path: "/api/kandidat/k1/aksi", body: { aksi: "terima", alasan: null } });
    expect(await screen.findByText("Ani Lestari diterima")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("menolak wajib beralasan: tanpa alasan tidak ada permintaan, dengan alasan terkirim", async () => {
    const panggilan = pasang([KAND()]);
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tolak" }));
    const dialog = await screen.findByRole("dialog", { name: "Tolak Ani Lestari?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak kandidat" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Alasan wajib diisi");
    expect(post(panggilan)).toHaveLength(0);

    await userEvent.type(within(dialog).getByRole("textbox", { name: "Alasan penolakan" }), "Kuota magang penuh");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak kandidat" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]).toMatchObject({ body: { aksi: "tolak", alasan: "Kuota magang penuh" } });
  });

  it("kandidat yang sudah diputuskan: status dan alasan tampil, tanpa tombol keputusan dan tanpa dokumen", async () => {
    pasang([KAND({ status: "ditolak", alasan: "Kuota magang penuh", dokumen: [] })]);
    tampil();
    expect(await screen.findByText("Ditolak mitra")).toBeInTheDocument();
    expect(screen.getByText(/Kuota magang penuh/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Terima|Tolak/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Unduh/ })).toBeNull();
    expect(screen.getByText("Semua kandidat sudah Anda putuskan.")).toBeInTheDocument();
  });

  it("galat server pada keputusan tampil di dialog dengan pesan yang menjelaskan", async () => {
    pasang([KAND()], {
      "POST /api/kandidat/k1/aksi": () => Response.json({ kode: "urutan_tidak_sah", pesan: "Kandidat ini sudah diputuskan atau ditarik. Muat ulang daftar kandidat." }, { status: 409 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Terima Ani Lestari" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Terima kandidat" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Muat ulang daftar kandidat");
  });

  it("unduh yang ditolak server (bukan dokumen kandidat Anda) menampilkan pesan, bukan diam", async () => {
    const panggilan = pasang([KAND()], {
      "GET /api/dokumen/d1/unduh": () => Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin melihat dokumen pendaftaran mahasiswa." }, { status: 403 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Unduh CV cv-ani.pdf" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("tidak memiliki izin");
    expect(panggilan.some((p) => p.path === "/api/dokumen/d1/unduh")).toBe(true);
  });

  it("tanpa kandidat: empty state dengan langkah berikutnya", async () => {
    pasang([]);
    tampil();
    expect(await screen.findByText("Belum ada kandidat untuk lowongan Anda")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Lihat lowongan saya" })).toHaveAttribute("href", "/modul/mitra/lowongan");
  });

  it("tidak melanggar aksesibilitas, termasuk dialog tolak", async () => {
    pasang([KAND()]);
    const { container } = tampil();
    await screen.findByRole("region", { name: /Kandidat Ani Lestari/ });
    const aturan = { rules: { "color-contrast": { enabled: false } } }; // kontras dicek di kontras.test.ts
    expect((await axe(container, aturan)).violations).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Tolak" }));
    expect((await axe(await screen.findByRole("dialog"), aturan)).violations).toEqual([]);
  });
});
