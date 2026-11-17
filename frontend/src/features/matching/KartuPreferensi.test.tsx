import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type Panggilan } from "../../test-utils";
import { KartuPreferensi } from "./KartuPreferensi";

const lowongan = (id: string, judul: string, mitra: string, urutan: number | null = null) => ({
  id,
  judul,
  mitra,
  lokasi: "Jakarta",
  kompetensi: "Python, SQL",
  kuota: 2,
  urutan,
});
const SEMUA = [lowongan("l1", "Analis Data", "PT Alfa"), lowongan("l2", "Desainer Grafis", "PT Alfa"), lowongan("l3", "Peneliti Muda", "PT Beta"), lowongan("l4", "Penulis Teknis", "PT Gama")];
const DATA = { boleh_ubah: true, maks: 3, dipilih: [{ ...SEMUA[0]!, urutan: 1 }], tersedia: SEMUA };

/** Server palsu yang meniru PUT: mengembalikan pilihan sesuai urutan yang dikirim. */
function pasang(data: object = DATA, ekstra = {}) {
  return pasangServer({
    "GET /api/berkas/b1/preferensi": () => Response.json(data),
    "PUT /api/berkas/b1/preferensi": (_req, body) => {
      const ids = (body as { lowongan_ids: string[] }).lowongan_ids;
      return Response.json({ ...DATA, dipilih: ids.map((id, i) => ({ ...SEMUA.find((l) => l.id === id)!, urutan: i + 1 })) });
    },
    ...ekstra,
  });
}

const tampil = () => tampilRute([{ path: "/", element: <KartuPreferensi berkasId="b1" /> }], "/");
const putTerkirim = (p: Panggilan[]) => p.filter((x) => x.metode === "PUT");

afterEach(() => vi.unstubAllGlobals());

describe("Kartu Preferensi", () => {
  it("menampilkan pilihan beruntun dan hanya lowongan yang belum dipilih sebagai tersedia", async () => {
    pasang();
    tampil();
    const pilihan = await screen.findByRole("list", { name: /Pilihan Anda/ });
    expect(within(pilihan).getByText("Analis Data")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Pilihan Anda (1 dari 3)" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Pilih Desainer Grafis" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pilih Analis Data" })).toBeNull();
    // Tombol simpan belum aktif sebelum ada perubahan.
    expect(screen.getByRole("button", { name: "Simpan preferensi" })).toBeDisabled();
  });

  it("memilih, mengurutkan, lalu menyimpan mengirim daftar id sesuai urutan", async () => {
    const panggilan = pasang();
    tampil();
    await screen.findByRole("list", { name: /Pilihan Anda/ });
    await userEvent.click(screen.getByRole("button", { name: "Pilih Desainer Grafis" }));
    await userEvent.click(screen.getByRole("button", { name: "Naikkan Desainer Grafis" }));
    await userEvent.click(screen.getByRole("button", { name: "Simpan preferensi" }));

    await waitFor(() => expect(putTerkirim(panggilan)).toHaveLength(1));
    expect(putTerkirim(panggilan)[0]).toMatchObject({ body: { lowongan_ids: ["l2", "l1"] } });
    expect(await screen.findByText("Preferensi tersimpan.")).toBeInTheDocument();
    // Pilihan tampil sesuai urutan tersimpan.
    const urutan = within(screen.getByRole("list", { name: /Pilihan Anda/ }))
      .getAllByRole("listitem")
      .map((li) => li.textContent);
    expect(urutan[0]).toContain("Desainer Grafis");
    expect(urutan[1]).toContain("Analis Data");
  });

  it("batas 3: setelah penuh tombol Pilih nonaktif dengan penjelasan, dan Hapus membukanya lagi", async () => {
    pasang();
    tampil();
    await screen.findByRole("list", { name: /Pilihan Anda/ });
    await userEvent.click(screen.getByRole("button", { name: "Pilih Desainer Grafis" }));
    await userEvent.click(screen.getByRole("button", { name: "Pilih Peneliti Muda" }));
    expect(screen.getByRole("button", { name: "Pilih Penulis Teknis" })).toBeDisabled();
    expect(screen.getByText(/sudah memilih 3 lowongan/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Hapus Peneliti Muda dari pilihan" }));
    expect(screen.getByRole("button", { name: "Pilih Penulis Teknis" })).toBeEnabled();
  });

  it("galat dari server ditampilkan apa adanya dan pilihan tidak hilang", async () => {
    pasang(DATA, {
      "PUT /api/berkas/b1/preferensi": () =>
        Response.json({ kode: "data_tidak_valid", pesan: "Ada lowongan yang tidak dapat dipilih: sudah penuh atau ditutup. Muat ulang daftar lalu pilih dari lowongan yang tersedia." }, { status: 422 }),
    });
    tampil();
    await screen.findByRole("list", { name: /Pilihan Anda/ });
    await userEvent.click(screen.getByRole("button", { name: "Pilih Desainer Grafis" }));
    await userEvent.click(screen.getByRole("button", { name: "Simpan preferensi" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Muat ulang daftar");
    expect(screen.getByRole("heading", { name: "Pilihan Anda (2 dari 3)" })).toBeInTheDocument();
  });

  it("tanpa lowongan: empty state yang menjelaskan langkah berikutnya", async () => {
    pasang({ ...DATA, dipilih: [], tersedia: [] });
    tampil();
    expect(await screen.findByText("Belum ada lowongan untuk program Anda")).toBeInTheDocument();
    expect(screen.getByText(/Belum ada pilihan/)).toBeInTheDocument();
  });

  it("bila tidak boleh diubah (mis. sudah ditempatkan): hanya tampilan baca tanpa tombol", async () => {
    pasang({ ...DATA, boleh_ubah: false, tersedia: [] });
    tampil();
    expect(await screen.findByText("Analis Data")).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang();
    const { container } = tampil();
    await screen.findByRole("list", { name: /Pilihan Anda/ });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
