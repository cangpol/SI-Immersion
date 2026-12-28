import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, SAYA_KAPRODI, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanBerkasSaya } from "./HalamanBerkas";
import { HalamanPembimbing } from "./HalamanPembimbing";

const baris = (id: string, mahasiswa: string, prodi_id = "ti", pembimbing: string | null = null) => ({
  id,
  mahasiswa,
  nim: `NIM-${id}`,
  prodi_id,
  prodi: prodi_id,
  status: "berjalan",
  status_label: "Berjalan",
  pembimbing,
});
const DOSEN = [
  { id: "d1", nama: "Ani Dosen", nidn: "1", prodi_id: "ti", bimbingan_aktif: 3 },
  { id: "d2", nama: "Budi Dosen", nidn: "2", prodi_id: "si", bimbingan_aktif: 0 },
];
const halaman = (berkas: unknown[]) => ({ berkas, total: berkas.length, halaman: 1, ukuran: 20, dosen: DOSEN });

const RUTE = [
  { path: "/modul/berkas", element: <HalamanBerkasSaya /> },
  { path: "/modul/berkas/pembimbing", element: <HalamanPembimbing /> },
];

function server(tambahan: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(SAYA_STAF),
    "GET /api/pembimbing": (req) =>
      Response.json(
        new URL(req.url).searchParams.get("daftar") === "ada"
          ? halaman([baris("3", "Citra", "ti", "Dosen Lama")])
          : halaman([baris("1", "Ani Lestari"), baris("2", "Beni", "si")]),
      ),
    "POST /api/pembimbing": () => Response.json({ jumlah: 1, dosen: "Ani Dosen" }),
    ...tambahan,
  });
}

afterEach(() => vi.unstubAllGlobals());

describe("Penunjukan Pembimbing", () => {
  it("menampilkan beban tiap dosen dan menunjuk pembimbing untuk berkas yang dicentang", async () => {
    const panggilan = server();
    const { container } = tampilRute(RUTE, "/modul/berkas/pembimbing");
    await screen.findByText("Ani Lestari");
    const beban = screen.getByRole("list", { name: "Beban bimbingan dosen" });
    expect(beban).toHaveTextContent("Ani Dosen3 bimbingan aktif");
    expect(beban).toHaveTextContent("Budi Dosen0 bimbingan aktif");
    const hasil = await axe(container, { rules: { "color-contrast": { enabled: false } } }); // jsdom tidak menghitung warna
    expect(hasil.violations).toEqual([]);

    const tombol = screen.getByRole("button", { name: "Tunjuk pembimbing" });
    expect(tombol).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Ani Lestari" }));
    // Hanya dosen yang berperan di prodi mahasiswa terpilih yang ditawarkan.
    const pilihan = screen.getByLabelText("Dosen Pembimbing");
    expect(within(pilihan).queryByRole("option", { name: /Budi Dosen/ })).not.toBeInTheDocument();
    expect(beban).not.toHaveTextContent("Budi Dosen");
    await userEvent.selectOptions(pilihan, "d1");
    await userEvent.click(tombol);

    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    // Hanya aksi yang dikirim; tidak ada status.
    expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ aksi: "tunjuk_pembimbing", berkas_ids: ["1"], dosen_id: "d1" });
    expect(await screen.findByText("Pembimbing ditunjuk")).toBeInTheDocument();
  });

  it("tidak menawarkan dosen bila pilihan melintasi prodi yang tidak dicakup satu dosen pun", async () => {
    server();
    tampilRute(RUTE, "/modul/berkas/pembimbing");
    await screen.findByText("Ani Lestari");
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih semua di halaman ini" }));
    expect(screen.getByText(/Pilih berkas dari satu prodi/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tunjuk pembimbing" })).toBeDisabled();
  });

  it("mengganti pembimbing mewajibkan alasan dan menampilkan galat server apa adanya", async () => {
    let gagal = true;
    const panggilan = server({
      "POST /api/pembimbing": () =>
        gagal
          ? Response.json({ kode: "urutan_tidak_sah", pesan: "Ani Dosen sudah menjadi pembimbing Citra." }, { status: 409 })
          : Response.json({ jumlah: 1, dosen: "Ani Dosen" }),
    });
    tampilRute(RUTE, "/modul/berkas/pembimbing");
    await screen.findByText("Ani Lestari");
    await userEvent.selectOptions(screen.getByLabelText("Tampilkan"), "ada");
    expect(await screen.findByText("Pembimbing: Dosen Lama")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Citra" }));
    await userEvent.selectOptions(screen.getByLabelText("Dosen Pembimbing"), "d1");
    await userEvent.click(screen.getByRole("button", { name: "Ganti pembimbing" }));

    const dialog = screen.getByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ganti pembimbing" }));
    expect(within(dialog).getByText(/Tulis alasan penggantian/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.type(within(dialog).getByLabelText("Alasan penggantian"), "Dosen lama cuti");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ganti pembimbing" }));
    expect(await within(dialog).findByText("Ani Dosen sudah menjadi pembimbing Citra.")).toBeInTheDocument();

    gagal = false;
    await userEvent.click(within(dialog).getByRole("button", { name: "Ganti pembimbing" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(panggilan.filter((p) => p.metode === "POST").at(-1)?.body).toEqual({
      aksi: "ganti_pembimbing",
      berkas_ids: ["3"],
      dosen_id: "d1",
      alasan: "Dosen lama cuti",
    });
  });

  it("pembimbing yang tidak lagi aktif diganti dengan alasan, dan tidak dicampur dengan berkas tanpa pembimbing", async () => {
    server({
      "GET /api/pembimbing": () =>
        Response.json(
          halaman([baris("1", "Ani Lestari"), { ...baris("4", "Dedi", "ti", "Dosen Lama"), pembimbing_nonaktif: true }]),
        ),
    });
    tampilRute(RUTE, "/modul/berkas/pembimbing");
    expect(await screen.findByText("Pembimbing: Dosen Lama (tidak lagi aktif)")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih semua di halaman ini" }));
    expect(screen.getByText(/Proses terpisah/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Ani Lestari" }));
    await userEvent.selectOptions(screen.getByLabelText("Dosen Pembimbing"), "d1");
    await userEvent.click(screen.getByRole("button", { name: "Ganti pembimbing" }));
    expect(within(screen.getByRole("dialog")).getByLabelText("Alasan penggantian")).toBeInTheDocument();
  });

  it("empty state menunjukkan langkah berikutnya", async () => {
    server({ "GET /api/pembimbing": () => Response.json(halaman([])) });
    tampilRute(RUTE, "/modul/berkas/pembimbing");
    expect(await screen.findByText("Tidak ada berkas yang menunggu pembimbing")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lihat yang sudah punya pembimbing" })).toBeInTheDocument();
  });

  it("halaman Berkas milik Staf Biro menaut ke penunjukan", async () => {
    server();
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("link", { name: "Buka Penunjukan Pembimbing" })).toHaveAttribute("href", "/modul/berkas/pembimbing");
  });

  it("Kaprodi tidak lagi ditawari penunjukan: pemilik keputusannya Biro Immersion", async () => {
    server({ "GET /api/saya": () => Response.json(SAYA_KAPRODI) });
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("heading", { name: "Cari berkas mahasiswa" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Buka Penunjukan Pembimbing" })).not.toBeInTheDocument();
  });
});
