import { screen, within } from "@testing-library/react";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_KAPRODI, SAYA_STAF } from "../../test-utils";
import { HalamanMatching } from "./HalamanMatching";

const SAYA_PIC = { ...SAYA_STAF, nama: "PIC Alfa", peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", mitra_id: "m1" } }], menu: ["mitra", "matching", "pelaksanaan"] };
const SAYA_MHS = { ...SAYA_STAF, nama: "Ani", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas"] };
const KAPRODI = { ...SAYA_KAPRODI, menu: ["berkas", "program", "matching"] };

function berkas(ubah: Record<string, unknown> = {}) {
  return {
    id: "b1",
    mahasiswa: "Ani Lestari",
    nim: "2026001",
    prodi: "Informatika",
    skema: "Internship/Co-op",
    jumlah_preferensi: 2,
    status_sejak: "2026-11-10T03:00:00Z",
    lowongan: "Analis Data",
    mitra: "PT Alfa",
    catatan_cpl: true,
    la_status: "ttd_mitra",
    la_giliran: "kaprodi",
    ...ubah,
  };
}
const HALAMAN = (b: object[]) => ({ berkas: b, total: b.length, halaman: 1, ukuran: 20 });

function pasang(saya: object, antrean: object | Response) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/matching/berkas": () => (antrean instanceof Response ? antrean : Response.json(antrean)),
  });
}
const tampil = () =>
  tampilRute(
    [
      { path: "/", element: <p>Beranda</p> },
      { path: "/modul/matching", element: <HalamanMatching /> },
    ],
    "/modul/matching",
  );

afterEach(() => vi.unstubAllGlobals());

describe("Halaman Matching", () => {
  it("Kaprodi: meminta tahap LA, menandai giliran sendiri, dan menautkan ke berkas", async () => {
    const panggilan = pasang(KAPRODI, HALAMAN([berkas(), berkas({ id: "b2", mahasiswa: "Budi Hartono", la_status: "draf", la_giliran: "mahasiswa" })]));
    tampil();

    expect(await screen.findByRole("heading", { level: 1, name: "Matching" })).toBeInTheDocument();
    const daftar = await screen.findByRole("list", { name: "Learning Agreement menunggu tanda tangan" });
    const baris = within(daftar).getAllByRole("listitem");
    expect(baris).toHaveLength(2);
    expect(within(baris[0]!).getByText("Ani Lestari")).toBeInTheDocument();
    expect(within(baris[0]!).getByText(/Analis Data di PT Alfa/)).toBeInTheDocument();
    expect(within(baris[0]!).getByText("Ditandatangani mitra")).toBeInTheDocument();
    expect(within(baris[0]!).getByText("Giliran Anda menandatangani")).toBeInTheDocument();
    expect(within(baris[0]!).getByRole("link", { name: "Tanda tangani LA Ani Lestari" })).toHaveAttribute("href", "/modul/berkas/b1");
    // Berkas yang gilirannya mahasiswa: hanya melihat.
    expect(within(baris[1]!).getByText("Menunggu tanda tangan Mahasiswa")).toBeInTheDocument();
    expect(within(baris[1]!).getByRole("link", { name: "Buka berkas Budi Hartono" })).toBeInTheDocument();

    expect(panggilan.find((p) => p.path === "/api/matching/berkas")!.query).toContain("tahap=la");
  });

  it("PIC Mitra melihat daftar yang sama tersaring server, dan gilirannya sendiri", async () => {
    pasang(SAYA_PIC, HALAMAN([berkas({ la_status: "ttd_mahasiswa", la_giliran: "pic_mitra" })]));
    tampil();
    expect(await screen.findByText("Giliran Anda menandatangani")).toBeInTheDocument();
  });

  it("tanpa berkas: empty state dengan langkah berikutnya", async () => {
    pasang(KAPRODI, HALAMAN([]));
    tampil();
    expect(await screen.findByText("Tidak ada Learning Agreement yang menunggu")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kembali ke Beranda" })).toHaveAttribute("href", "/");
  });

  it("peran tanpa modul Matching: halaman tidak tersedia, tanpa memanggil antrean", async () => {
    const panggilan = pasang(SAYA_MHS, HALAMAN([]));
    tampil();
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
    expect(panggilan.some((p) => p.path === "/api/matching/berkas")).toBe(false);
  });

  it("galat server ditampilkan apa adanya", async () => {
    pasang(KAPRODI, Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin untuk aksi ini. Hubungi Biro IT bila seharusnya Anda memilikinya." }, { status: 403 }));
    tampil();
    expect(await screen.findByRole("alert")).toHaveTextContent("Hubungi Biro IT");
  });

  it("paginasi muncul bila berkas melebihi satu halaman", async () => {
    pasang(KAPRODI, { berkas: [berkas()], total: 45, halaman: 1, ukuran: 20 });
    tampil();
    expect(await screen.findByText("Halaman 1 dari 3 · 45 berkas")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Halaman sebelumnya" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Halaman berikutnya" })).toBeEnabled();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(KAPRODI, HALAMAN([berkas()]));
    const { container } = tampil();
    await screen.findByText("Ani Lestari");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
