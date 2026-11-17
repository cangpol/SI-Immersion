import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type Panggilan } from "../../test-utils";
import { KartuPenempatan } from "./KartuPenempatan";

const LOWONGAN = { judul: "Analis Data", mitra: "PT Alfa", kompetensi: "Python, SQL", deskripsi: "Menganalisis data penjualan.", lokasi: "Jakarta" };
const BELUM = { lowongan: LOWONGAN, ada: false, sesuai: null, catatan: null, diperbarui_pada: null };
const SESUAI = { lowongan: LOWONGAN, ada: true, sesuai: true, catatan: "Sesuai CPL-1.", diperbarui_pada: "2026-11-13T03:00:00Z" };
const TIDAK = { lowongan: LOWONGAN, ada: true, sesuai: false, catatan: "Tidak relevan dengan CPL.", diperbarui_pada: "2026-11-13T03:00:00Z" };

function pasang(data: object, ekstra = {}) {
  return pasangServer({
    "GET /api/matching/berkas/b1/catatan-cpl": () => Response.json(data),
    "PUT /api/matching/berkas/b1/catatan-cpl": (_req, body) => Response.json({ ...BELUM, ada: true, ...(body as object), diperbarui_pada: "2026-11-14T03:00:00Z" }),
    "POST /api/matching/berkas/b1/penempatan": () =>
      Response.json({ penempatan_id: "p1", berkas_id: "b1", lowongan_id: "l1", tanggal_mulai: "2027-01-11", tanggal_selesai: "2028-01-07", status_berkas: "ditempatkan", lowongan_penuh: false }),
    ...ekstra,
  });
}
const tampil = (kaprodi: boolean, kepala: boolean) => tampilRute([{ path: "/", element: <KartuPenempatan berkasId="b1" kaprodi={kaprodi} kepala={kepala} /> }], "/");
const kirim = (p: Panggilan[], metode: string) => p.filter((x) => x.metode === metode);

afterEach(() => vi.unstubAllGlobals());

describe("Kartu Penempatan", () => {
  it("menampilkan lowongan yang diterima mitra sebagai bahan penilaian CPL", async () => {
    pasang(BELUM);
    tampil(true, false);
    expect(await screen.findByText("Lowongan yang diterima mitra")).toBeInTheDocument();
    expect(screen.getByText("Analis Data")).toBeInTheDocument();
    expect(screen.getByText("Python, SQL")).toBeInTheDocument();
    expect(screen.getByText("Menganalisis data penjualan.")).toBeInTheDocument();
    expect(screen.getByText(/PT Alfa · Jakarta/)).toBeInTheDocument();
  });

  it("Kaprodi: tidak sesuai wajib dijelaskan (tanpa permintaan), lalu catatan terkirim dan tersimpan", async () => {
    const panggilan = pasang(BELUM);
    tampil(true, false);
    await screen.findByText("Lowongan yang diterima mitra");
    // Tanpa memilih apa pun.
    await userEvent.click(screen.getByRole("button", { name: "Simpan catatan" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Pilih Sesuai atau Tidak sesuai");
    // Tidak sesuai tanpa catatan.
    await userEvent.click(screen.getByRole("radio", { name: "Tidak sesuai" }));
    await userEvent.click(screen.getByRole("button", { name: "Simpan catatan" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Jelaskan apa yang tidak sesuai");
    expect(kirim(panggilan, "PUT")).toHaveLength(0);

    await userEvent.type(screen.getByRole("textbox", { name: /Catatan/ }), "Tidak relevan dengan CPL.");
    await userEvent.click(screen.getByRole("button", { name: "Simpan catatan" }));
    await waitFor(() => expect(kirim(panggilan, "PUT")).toHaveLength(1));
    expect(kirim(panggilan, "PUT")[0]).toMatchObject({ body: { sesuai: false, catatan: "Tidak relevan dengan CPL." } });
    expect(await screen.findByText("Catatan tersimpan.")).toBeInTheDocument();
  });

  it("Kaprodi: memilih Sesuai tanpa catatan boleh, dan catatan yang ada dimuat untuk diperbarui", async () => {
    const panggilan = pasang(TIDAK);
    tampil(true, false);
    expect(await screen.findByRole("radio", { name: "Tidak sesuai" })).toBeChecked();
    expect(screen.getByRole("textbox", { name: /Catatan/ })).toHaveValue("Tidak relevan dengan CPL.");
    await userEvent.click(screen.getByRole("radio", { name: "Sesuai" }));
    await userEvent.clear(screen.getByRole("textbox", { name: /Catatan/ }));
    await userEvent.click(screen.getByRole("button", { name: "Simpan catatan" }));
    await waitFor(() => expect(kirim(panggilan, "PUT")).toHaveLength(1));
    expect(kirim(panggilan, "PUT")[0]).toMatchObject({ body: { sesuai: true, catatan: null } });
  });

  it("Staf hanya membaca: tanpa formulir dan tanpa tombol tetapkan", async () => {
    pasang(SESUAI);
    tampil(false, false);
    expect(await screen.findByText("CPL sesuai")).toBeInTheDocument();
    expect(screen.getByText("Sesuai CPL-1.")).toBeInTheDocument();
    expect(screen.queryByRole("radio")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("Kepala: belum ada catatan atau tidak sesuai membuat tombol nonaktif dengan alasannya", async () => {
    pasang(BELUM);
    tampil(false, true);
    const tombol = await screen.findByRole("button", { name: "Tetapkan penempatan" });
    expect(tombol).toBeDisabled();
    expect(screen.getByText("Menunggu catatan CPL dari Kaprodi sebelum penempatan dapat ditetapkan.")).toBeInTheDocument();
  });

  it("Kepala: catatan tidak sesuai menjelaskan pilihan berikutnya", async () => {
    pasang(TIDAK);
    tampil(false, true);
    expect(await screen.findByRole("button", { name: "Tetapkan penempatan" })).toBeDisabled();
    expect(screen.getByText(/tidak sesuai CPL\. Hubungi Kaprodi atau cari kandidat lain/)).toBeInTheDocument();
    expect(screen.getByText("Tidak relevan dengan CPL.")).toBeInTheDocument();
  });

  it("Kepala: menetapkan lewat konfirmasi, tanpa mengirim status atau tanggal", async () => {
    const panggilan = pasang(SESUAI);
    tampil(false, true);
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan penempatan" }));
    const dialog = await screen.findByRole("dialog", { name: "Tetapkan penempatan?" });
    expect(kirim(panggilan, "POST")).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan penempatan" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]).toMatchObject({ path: "/api/matching/berkas/b1/penempatan" });
    expect(kirim(panggilan, "POST")[0]!.body).toBeUndefined();
    expect(await screen.findByText("Penempatan ditetapkan")).toBeInTheDocument();
  });

  it("Kepala: syarat yang belum terpenuhi dijawab server dengan pesan yang menjelaskan", async () => {
    pasang(SESUAI, {
      "POST /api/matching/berkas/b1/penempatan": () =>
        Response.json({ kode: "data_tidak_valid", pesan: "Aturan Skema program ini belum memiliki templat Learning Agreement. Minta Biro Immersion melengkapinya di modul Program." }, { status: 422 }),
    });
    tampil(false, true);
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan penempatan" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan penempatan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("templat Learning Agreement");
  });

  it("belum ada kandidat yang diterima: pesan yang jelas, tanpa formulir", async () => {
    pasang({ lowongan: null, ada: false, sesuai: null, catatan: null, diperbarui_pada: null });
    tampil(true, true);
    expect(await screen.findByText("Belum ada kandidat yang diterima mitra untuk berkas ini.")).toBeInTheDocument();
    expect(screen.queryByRole("radio")).toBeNull();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(BELUM);
    const { container } = tampil(true, false);
    await screen.findByRole("radio", { name: "Sesuai" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
