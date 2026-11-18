import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type Panggilan } from "../../test-utils";
import { KartuLa } from "./KartuLa";

const ISI = "LEARNING AGREEMENT\nAni Lestari di PT Alfa sebagai Analis Data.\nMulai 17 Nov 2026.";
const HASH = "ab12cd34ef56".repeat(5).slice(0, 64);

function la(ubah: Record<string, unknown> = {}, versi = [{ id: "la1", versi: 1, status: "draf" }]) {
  return {
    ada: true,
    berkas_id: "b1",
    versi,
    terbaru: {
      id: "la1",
      versi: 1,
      status: "draf",
      isi: ISI,
      hash_isi: HASH,
      alasan_amandemen: null,
      tanda_tangan: [] as object[],
      giliran: "mahasiswa",
      boleh_tandatangani: true,
      dibuat_pada: "2026-11-17T03:00:00Z",
      berlaku_pada: null,
      ...ubah,
    },
  };
}
const TTD_MAHASISWA = { urutan: 1, peran: "mahasiswa", nama: "Ani Lestari", waktu: "2026-11-17T04:30:00Z" };

function pasang(data: object, ekstra = {}) {
  return pasangServer({
    "GET /api/berkas/b1/la": () => Response.json(data),
    "POST /api/la/la1/tandatangani": () => Response.json({ la_id: "la1", status: "ttd_mahasiswa", status_berkas: "ditempatkan", berlaku: false }),
    ...ekstra,
  });
}
const tampil = () => tampilRute([{ path: "/", element: <KartuLa berkasId="b1" /> }], "/");
const post = (p: Panggilan[]) => p.filter((x) => x.metode === "POST");

afterEach(() => vi.unstubAllGlobals());

describe("Kartu Learning Agreement", () => {
  it("mahasiswa: isi terbuka untuk dibaca, giliran jelas, lencana status berupa teks + ikon", async () => {
    pasang(la());
    tampil();
    expect(await screen.findByRole("heading", { name: "Learning Agreement" })).toBeInTheDocument();
    expect(screen.getByText("Draf")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Isi Learning Agreement" })).toHaveTextContent("Ani Lestari di PT Alfa");
    const urutan = within(screen.getByRole("list", { name: "Penandatangan" })).getAllByRole("listitem");
    expect(urutan.map((li) => li.textContent)).toEqual([
      expect.stringContaining("1. Mahasiswa"),
      expect.stringContaining("2. PIC Mitra"),
      expect.stringContaining("3. Kaprodi"),
    ]);
    expect(urutan[0]).toHaveTextContent("Menunggu tanda tangan");
    expect(urutan[1]).toHaveTextContent("Belum giliran");
    expect(screen.getByText(/Sidik isi \(SHA-256\)/)).toBeInTheDocument();
  });

  it("mahasiswa wajib mencentang persetujuan data pribadi; tanpa itu tidak ada permintaan ke server", async () => {
    const panggilan = pasang(la());
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tanda tangani" }));
    const dialog = await screen.findByRole("dialog", { name: "Tanda tangani Learning Agreement" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Tanda tangani" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Centang persetujuan pemrosesan data pribadi");
    expect(post(panggilan)).toHaveLength(0);

    await userEvent.click(within(dialog).getByRole("checkbox", { name: /menyetujui pemrosesan data pribadi/ }));
    await userEvent.click(within(dialog).getByRole("button", { name: "Tanda tangani" }));
    // Persetujuan lokasi terpisah dan juga wajib.
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Centang persetujuan lokasi");
    expect(post(panggilan)).toHaveLength(0);

    await userEvent.click(within(dialog).getByRole("checkbox", { name: /menyetujui lokasi saya diambil/ }));
    await userEvent.click(within(dialog).getByRole("button", { name: "Tanda tangani" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    // Hanya persetujuan yang dikirim; status tidak pernah dikirim dari klien.
    expect(post(panggilan)[0]).toMatchObject({ path: "/api/la/la1/tandatangani", body: { setuju_data_pribadi: true, setuju_lokasi: true } });
    expect(await screen.findByText("Learning Agreement ditandatangani")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("PIC Mitra pada gilirannya: tanpa kotak persetujuan, hanya tanda tangan; tanda tangan mahasiswa tampil", async () => {
    const panggilan = pasang(la({ status: "ttd_mahasiswa", giliran: "pic_mitra", tanda_tangan: [TTD_MAHASISWA] }));
    tampil();
    expect(await screen.findByText("Ditandatangani mahasiswa")).toBeInTheDocument();
    expect(screen.getByText(/Ani Lestari · 17 Nov 2026, 11\.30 WIB/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tanda tangani" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).queryByRole("checkbox")).toBeNull();
    expect(within(dialog).getByText(/sebagai PIC Mitra/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Tanda tangani" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]!.body).toEqual({});
  });

  it("bukan giliran Anda: tidak ada tombol, dan jelas siapa yang ditunggu", async () => {
    pasang(la({ boleh_tandatangani: false, giliran: "kaprodi", status: "ttd_mitra" }));
    tampil();
    expect(await screen.findByText("Menunggu tanda tangan Kaprodi.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Tanda tangani" })).toBeNull();
    // Isi tetap bisa dibaca, tertutup sampai diminta.
    expect(screen.queryByRole("region", { name: "Isi Learning Agreement" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Baca isi Learning Agreement" }));
    expect(screen.getByRole("region", { name: "Isi Learning Agreement" })).toBeInTheDocument();
  });

  it("LA berlaku: lencana Berlaku, waktu berlaku, versi lain, tanpa tombol tanda tangan", async () => {
    pasang(
      la(
        { status: "berlaku", giliran: null, boleh_tandatangani: false, berlaku_pada: "2026-11-18T02:00:00Z", versi: 2, alasan_amandemen: "Ganti mentor" },
        [
          { id: "la1", versi: 2, status: "berlaku" },
          { id: "la0", versi: 1, status: "diarsipkan" },
        ],
      ),
    );
    tampil();
    expect(await screen.findByText("Berlaku")).toBeInTheDocument();
    expect(screen.getByText(/berlaku sejak 18 Nov 2026/)).toBeInTheDocument();
    expect(screen.getByText(/Ganti mentor/)).toBeInTheDocument();
    expect(screen.getByText(/v1 \(diarsipkan\)/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Tanda tangani" })).toBeNull();
  });

  it("galat server (bukan giliran) tampil di dialog dengan pesan yang menjelaskan", async () => {
    pasang(la(), {
      "POST /api/la/la1/tandatangani": () =>
        Response.json({ kode: "urutan_tidak_sah", pesan: "Belum giliran Anda atau Anda sudah menandatangani. Saat ini LA menunggu tanda tangan PIC Mitra." }, { status: 409 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tanda tangani" }));
    const dialog = await screen.findByRole("dialog");
    for (const kotak of within(dialog).getAllByRole("checkbox")) await userEvent.click(kotak);
    await userEvent.click(within(dialog).getByRole("button", { name: "Tanda tangani" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("menunggu tanda tangan PIC Mitra");
  });

  it("belum ada LA: tidak menampilkan apa pun", async () => {
    pasang({ ada: false, berkas_id: "b1", terbaru: null, versi: [] });
    const { container } = tampil();
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(container.querySelector("section")).toBeNull();
  });

  it("tidak melanggar aksesibilitas, termasuk dialog tanda tangan", async () => {
    pasang(la());
    const { container } = tampil();
    await screen.findByRole("heading", { name: "Learning Agreement" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
    await userEvent.click(screen.getByRole("button", { name: "Tanda tangani" }));
    const dialog = await screen.findByRole("dialog");
    expect((await axe(dialog, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});

describe("Kartu Learning Agreement: amandemen (Staf Biro)", () => {
  const BERLAKU = () => la({ status: "berlaku", giliran: null, boleh_tandatangani: false, berlaku_pada: "2026-11-18T02:00:00Z", tanda_tangan: [TTD_MAHASISWA] });
  const tampilAmandemen = (boleh: boolean) => tampilRute([{ path: "/", element: <KartuLa berkasId="b1" bolehAmandemen={boleh} /> }], "/");

  it("LA berlaku: tombol amandemen berupa outline; alasan wajib dan hanya alasan yang dikirim", async () => {
    const panggilan = pasang(BERLAKU(), {
      "POST /api/berkas/b1/la/amandemen": () => Response.json({ la_id: "la2", versi: 2, status: "draf" }),
    });
    tampilAmandemen(true);
    await userEvent.click(await screen.findByRole("button", { name: "Buat amandemen" }));
    const dialog = await screen.findByRole("dialog", { name: "Buat amandemen Learning Agreement" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat amandemen" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Alasan amandemen wajib diisi");
    expect(post(panggilan)).toHaveLength(0);

    await userEvent.type(within(dialog).getByRole("textbox", { name: "Alasan amandemen" }), "Ganti mentor");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat amandemen" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]).toMatchObject({ path: "/api/berkas/b1/la/amandemen", body: { alasan: "Ganti mentor" } });
    expect(await screen.findByText("Amandemen versi 2 dibuat")).toBeInTheDocument();
  });

  it("tanpa hak amandemen, atau LA belum berlaku: tombol tidak ada", async () => {
    pasang(BERLAKU());
    tampilAmandemen(false);
    await screen.findByRole("heading", { name: "Learning Agreement" });
    expect(screen.queryByRole("button", { name: "Buat amandemen" })).toBeNull();
  });

  it("LA masih berjalan (draf): tidak menawarkan amandemen walau Staf", async () => {
    pasang(la());
    tampilAmandemen(true);
    await screen.findByRole("heading", { name: "Learning Agreement" });
    expect(screen.queryByRole("button", { name: "Buat amandemen" })).toBeNull();
  });

  it("galat server pada amandemen tampil di dialog", async () => {
    pasang(BERLAKU(), {
      "POST /api/berkas/b1/la/amandemen": () =>
        Response.json({ kode: "urutan_tidak_sah", pesan: "Masih ada amandemen yang sedang ditandatangani. Selesaikan versi itu sebelum membuat amandemen baru." }, { status: 409 }),
    });
    tampilAmandemen(true);
    await userEvent.click(await screen.findByRole("button", { name: "Buat amandemen" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.type(within(dialog).getByRole("textbox"), "Ubah jadwal");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat amandemen" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Masih ada amandemen");
  });
});
