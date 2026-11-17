import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type Panggilan } from "../../test-utils";
import { PanelMatching } from "./PanelMatching";

const REK = (id: string, judul: string, skor: number, ubah: Record<string, unknown> = {}) => ({
  lowongan_id: id,
  judul,
  mitra: "PT Alfa",
  lokasi: "Jakarta",
  kuota: 2,
  skor,
  istilah_minat: ["python", "data"],
  istilah_cpl: ["analisis"],
  urutan_pilihan: null,
  ...ubah,
});
const REKOMENDASI = {
  berkas_id: "b1",
  mahasiswa: "Ani Lestari",
  nim: "2026001",
  prodi: "Informatika",
  jumlah_preferensi: 1,
  lowongan: [REK("l1", "Analis Data", 82, { urutan_pilihan: 1 }), REK("l2", "Desainer Grafis", 12, { istilah_minat: [], istilah_cpl: [] }), REK("l3", "Peneliti Muda", 40)],
};
const PREFERENSI = { boleh_ubah: false, maks: 3, dipilih: [{ id: "l1", judul: "Analis Data", mitra: "PT Alfa", lokasi: "Jakarta", kompetensi: "Python", kuota: 2, urutan: 1 }], tersedia: [] };
const KAND = (id: string, lowonganId: string, lowongan: string, status: string, alasan: string | null = null) => ({
  id,
  lowongan_id: lowonganId,
  lowongan,
  mitra: "PT Alfa",
  status,
  alasan,
  diajukan_pada: "2026-11-12T03:00:00Z",
});

function pasang(kandidat: object[] = [], ekstra = {}) {
  return pasangServer({
    "GET /api/matching/berkas/b1/rekomendasi": () => Response.json(REKOMENDASI),
    "GET /api/berkas/b1/preferensi": () => Response.json(PREFERENSI),
    "GET /api/matching/berkas/b1/kandidat": () => Response.json({ berkas_id: "b1", kandidat }),
    "POST /api/matching/berkas/b1/kandidat": (_req, body) =>
      Response.json({ berkas_id: "b1", kandidat: (body as { lowongan_ids: string[] }).lowongan_ids.map((l, i) => KAND(`k${i}`, l, l, "diajukan")) }),
    ...ekstra,
  });
}
const tampil = () => tampilRute([{ path: "/", element: <PanelMatching berkasId="b1" /> }], "/");
const post = (p: Panggilan[]) => p.filter((x) => x.metode === "POST");

afterEach(() => vi.unstubAllGlobals());

describe("Panel Matching (Staf dan Kepala Biro)", () => {
  it("menampilkan preferensi mahasiswa, rekomendasi berskor, dan istilah yang cocok", async () => {
    pasang();
    tampil();
    const daftar = await screen.findByRole("list", { name: /Lowongan, skor kecocokan tertinggi lebih dulu/ });
    const baris = within(daftar).getAllByRole("listitem");
    expect(baris).toHaveLength(3);
    expect(baris[0]).toHaveTextContent("Analis Data");
    expect(baris[0]).toHaveTextContent("Kecocokan 82 dari 100");
    expect(baris[0]).toHaveTextContent("Cocok dengan minat atau motivasi: python, data");
    expect(baris[0]).toHaveTextContent("Cocok dengan CPL prodi: analisis");
    expect(baris[0]).toHaveTextContent("Pilihan ke-1 mahasiswa");
    expect(baris[1]).not.toHaveTextContent("Cocok dengan minat");
    // Preferensi mahasiswa tampil baca saja.
    expect(await screen.findByText("Preferensi mahasiswa")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Kirim shortlist" })).toBeDisabled();
  });

  it("memilih lowongan lalu mengirim shortlist hanya mengirim daftar id lowongan", async () => {
    const panggilan = pasang();
    tampil();
    await userEvent.click(await screen.findByRole("checkbox", { name: "Shortlist Analis Data di PT Alfa" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "Shortlist Peneliti Muda di PT Alfa" }));
    await userEvent.click(screen.getByRole("button", { name: "Kirim shortlist (2)" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]).toMatchObject({ path: "/api/matching/berkas/b1/kandidat", body: { lowongan_ids: ["l1", "l3"] } });
    expect(await screen.findByText("Shortlist terkirim")).toBeInTheDocument();
    // Pilihan dikosongkan setelah terkirim.
    expect(screen.getByRole("button", { name: "Kirim shortlist" })).toBeDisabled();
  });

  it("lowongan yang sudah dishortlist terkunci, dan keputusan mitra tampil dengan alasannya", async () => {
    pasang([KAND("k1", "l1", "Analis Data", "ditolak", "Kuota magang penuh"), KAND("k2", "l3", "Peneliti Muda", "diajukan")]);
    tampil();
    const shortlist = await screen.findByRole("list", { name: "Shortlist" });
    expect(within(shortlist).getByText("Ditolak mitra")).toBeInTheDocument();
    expect(within(shortlist).getByText("Alasan: Kuota magang penuh")).toBeInTheDocument();
    expect(within(shortlist).getByText("Menunggu keputusan mitra")).toBeInTheDocument();
    // Yang masih diajukan terkunci; yang sudah ditolak boleh dishortlist lagi.
    expect(screen.getByRole("checkbox", { name: "Shortlist Peneliti Muda di PT Alfa" })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: "Shortlist Analis Data di PT Alfa" })).toBeEnabled();
  });

  it("galat server saat mengirim shortlist ditampilkan dan pilihan tetap ada", async () => {
    pasang([], {
      "POST /api/matching/berkas/b1/kandidat": () =>
        Response.json({ kode: "data_tidak_valid", pesan: "Ada lowongan yang tidak dapat dipilih: belum dipublikasikan. Muat ulang rekomendasi lalu pilih dari lowongan yang tersedia." }, { status: 422 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("checkbox", { name: "Shortlist Analis Data di PT Alfa" }));
    await userEvent.click(screen.getByRole("button", { name: "Kirim shortlist (1)" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Muat ulang rekomendasi");
    expect(screen.getByRole("button", { name: "Kirim shortlist (1)" })).toBeEnabled();
  });

  it("tanpa lowongan untuk program: empty state yang menjelaskan", async () => {
    pasang([], { "GET /api/matching/berkas/b1/rekomendasi": () => Response.json({ ...REKOMENDASI, lowongan: [] }) });
    tampil();
    expect(await screen.findByText("Belum ada lowongan untuk program ini")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang([KAND("k1", "l1", "Analis Data", "diterima")]);
    const { container } = tampil();
    await screen.findByRole("list", { name: "Shortlist" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
