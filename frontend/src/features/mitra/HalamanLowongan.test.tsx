import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanDetailLowongan } from "./HalamanDetailLowongan";
import { HalamanLowongan } from "./HalamanLowongan";

// Peta Leaflet butuh DOM penuh (ukuran, ubin); di sini diganti tiruan yang meneruskan klik koordinat.
vi.mock("./PetaTitik", () => ({
  default: (p: { titik: { nama: string }[]; onKlik?: (la: number, lo: number) => void }) => (
    <div role="img" aria-label="Peta titik absen">
      {p.titik.length} titik di peta
      {p.onKlik && (
        <button type="button" onClick={() => p.onKlik?.(-6.2, 106.8)}>
          Klik peta
        </button>
      )}
    </div>
  ),
}));

const SAYA_BASE = { id: "u1", nama: "Pengguna", email: "u@contoh.test", tipe: "mitra", menu: ["mitra"] };
const SAYA_PIC = { ...SAYA_BASE, peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", nilai: "m1" } }] };
const SAYA_STAF = { ...SAYA_BASE, tipe: "kampus", peran: [{ peran: "staf_biro_immersion", cakupan: { jenis: "global" } }] };

const RINGKAS = { id: "l1", mitra_id: "m1", mitra: "PT Maju", skema: "Internship/Co-op", periode: "Periode 2026", judul: "Analis Data", kuota: 3, status: "draf", status_label: "Draf", jumlah_titik: 2, titik_terverifikasi: 1 };

const TITIK = { id: "t1", nama: "Gerbang", latitude: -6.2, longitude: 106.8, radius_m: 100, terverifikasi: false, diverifikasi_pada: null, aksi_tersedia: [] as string[] };
const DETAIL = {
  id: "l1",
  mitra_id: "m1",
  mitra: "PT Maju",
  program_id: "p1",
  skema: "Internship/Co-op",
  periode: "Periode 2026",
  judul: "Analis Data",
  deskripsi: "Membantu tim analitik.",
  kompetensi: "SQL",
  kuota: 3,
  lokasi: "Jakarta",
  status: "draf",
  status_label: "Draf",
  alasan_pengembalian: null,
  pks_berlaku: true,
  titik: [{ ...TITIK, aksi_tersedia: ["ubah", "hapus"] }],
  aksi_tersedia: ["ajukan"],
  boleh_ubah: true,
};

const RUTE = [
  { path: "/modul/mitra/lowongan", element: <HalamanLowongan /> },
  { path: "/modul/mitra/lowongan/:id", element: <HalamanDetailLowongan /> },
];

function dasar(saya: object, ekstra: PetaServer = {}): PetaServer {
  return { "GET /api/saya": () => Response.json(saya), ...ekstra };
}

afterEach(() => vi.unstubAllGlobals());

describe("Daftar lowongan", () => {
  it("PIC melihat lowongannya dan membuat lowongan baru lewat dialog", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan": () => Response.json({ lowongan: [RINGKAS], total: 1, halaman: 1, ukuran: 20 }),
        "GET /api/lowongan/program-tersedia": () => Response.json([{ id: "p1", skema: "Internship/Co-op", periode: "Periode 2026" }]),
        "POST /api/mitra/m1/lowongan": () => Response.json(DETAIL, { status: 201 }),
        "GET /api/lowongan/l1": () => Response.json(DETAIL),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan");
    expect(await screen.findByRole("link", { name: "Analis Data" })).toHaveAttribute("href", "/modul/mitra/lowongan/l1");
    expect(screen.getByText("Titik absen: 1 dari 2 terverifikasi")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Lowongan baru" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat lowongan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Isi judul lowongan");
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.type(within(dialog).getByLabelText("Judul lowongan"), "Analis Data");
    await userEvent.type(within(dialog).getByLabelText("Deskripsi pekerjaan atau proyek"), "Membantu tim analitik.");
    await userEvent.clear(within(dialog).getByLabelText("Kuota"));
    await userEvent.type(within(dialog).getByLabelText("Kuota"), "3");
    await userEvent.type(within(dialog).getByLabelText(/Uang saku per bulan/), "Rp2.500.000");
    expect(within(dialog).getByText(/Tertulis: Rp2\.500\.000/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat lowongan" }));
    await waitFor(() =>
      expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ program_id: "p1", judul: "Analis Data", deskripsi: "Membantu tim analitik.", kompetensi: null, kuota: 3, lokasi: null, jadwal_kerja: null, uang_saku: 2500000 }),
    );
    // Pindah ke halaman detail lowongan yang baru dibuat.
    expect(await screen.findByRole("heading", { name: "Analis Data", level: 1 })).toBeInTheDocument();
  });

  it("galat PKS dari server tampil di dialog dan menjelaskan cara memperbaiki", async () => {
    pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan": () => Response.json({ lowongan: [], total: 0, halaman: 1, ukuran: 20 }),
        "GET /api/lowongan/program-tersedia": () => Response.json([{ id: "p1", skema: "Internship/Co-op", periode: "Periode 2026" }]),
        "POST /api/mitra/m1/lowongan": () =>
          Response.json({ kode: "prasyarat_belum_terpenuhi", pesan: "Prasyarat belum terpenuhi: mitra belum memiliki PKS yang berlaku hari ini; minta Biro Kerja Sama menerbitkan atau memperpanjang PKS." }, { status: 422 }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan");
    expect(await screen.findByText("Belum ada lowongan")).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole("button", { name: "Lowongan baru" })[0]!);
    const dialog = await screen.findByRole("dialog");
    await userEvent.type(within(dialog).getByLabelText("Judul lowongan"), "X");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buat lowongan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("PKS");
  });

  it("Staf Biro hanya melihat: tanpa tombol buat, dengan empty state yang menjelaskan", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/lowongan": () => Response.json({ lowongan: [], total: 0, halaman: 1, ukuran: 20 }) }));
    tampilRute(RUTE, "/modul/mitra/lowongan");
    expect(await screen.findByText("Belum ada lowongan")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Lowongan baru" })).toBeNull();
  });
});

describe("Detail lowongan", () => {
  it("PIC menambah titik dengan klik peta: koordinat terisi, radius bawaan 100 m", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan/l1": () => Response.json(DETAIL),
        "POST /api/lowongan/l1/titik": () => Response.json(DETAIL, { status: 201 }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Klik peta" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByLabelText("Lintang")).toHaveValue("-6.2");
    expect(within(dialog).getByLabelText("Radius (meter)")).toHaveValue(100);

    await userEvent.click(within(dialog).getByRole("button", { name: "Simpan titik" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Isi nama titik");
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.type(within(dialog).getByLabelText("Nama titik"), "Kantor pusat");
    await userEvent.click(within(dialog).getByRole("button", { name: "Simpan titik" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ nama: "Kantor pusat", latitude: -6.2, longitude: 106.8, radius_m: 100 }));
  });

  it("PIC mengisi jadwal kerja: baris hari dan jam dikirim pada simpan; menyimpan tanpa menyentuh jadwal tidak menghapusnya", async () => {
    const jadwal = [{ hari: 2, mulai: "09:00", selesai: "15:00" }];
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan/l1": () => Response.json({ ...DETAIL, jadwal_kerja: jadwal }),
        "PUT /api/lowongan/l1": () => Response.json(DETAIL),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Simpan isi lowongan" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "PUT")?.body).toMatchObject({ jadwal_kerja: jadwal }));

    // Tambah jam kerja baru dan ubah harinya; preset Senin sampai Jumat mengganti isi.
    await userEvent.click(screen.getByRole("button", { name: "Tambah jam kerja" }));
    await userEvent.selectOptions(screen.getByLabelText("Hari jam kerja 2"), "5");
    await userEvent.click(screen.getByRole("button", { name: "Simpan isi lowongan" }));
    await waitFor(() => expect(panggilan.filter((p) => p.metode === "PUT")).toHaveLength(2));
    expect(panggilan.filter((p) => p.metode === "PUT")[1]?.body).toMatchObject({
      jadwal_kerja: [jadwal[0], { hari: 5, mulai: "08:00", selesai: "17:00" }],
    });
    await userEvent.click(screen.getByRole("button", { name: "Isi Senin sampai Jumat 08.00-17.00" }));
    expect(screen.getAllByLabelText(/^Jam mulai/)).toHaveLength(5);
    await userEvent.click(screen.getByRole("button", { name: "Hapus jam kerja 1" }));
    expect(screen.getAllByLabelText(/^Jam mulai/)).toHaveLength(4);
  });

  it("jadwal kosong dikirim null (belum ditetapkan) dan galat validasi server ditampilkan", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan/l1": () => Response.json(DETAIL),
        "PUT /api/lowongan/l1": () =>
          Response.json({ kode: "data_tidak_valid", pesan: "Jam selesai harus sesudah jam mulai pada hari yang sama." }, { status: 422 }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Simpan isi lowongan" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "PUT")?.body).toMatchObject({ jadwal_kerja: null }));
    expect(await screen.findByText("Jam selesai harus sesudah jam mulai pada hari yang sama.")).toBeInTheDocument();
    expect(screen.getByText("Belum ada jam kerja.")).toBeInTheDocument();
  });

  it("jadwal pada ringkasan lowongan (bukan Draf) ditulis per hari", async () => {
    pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/lowongan/l1": () =>
          Response.json({
            ...DETAIL,
            boleh_ubah: false,
            jadwal_kerja: [
              { hari: 2, mulai: "13:00", selesai: "17:00" },
              { hari: 1, mulai: "08:00", selesai: "17:00" },
              { hari: 2, mulai: "08:00", selesai: "12:00" },
            ],
          }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    expect(await screen.findByText("Senin 08.00-17.00 · Selasa 08.00-12.00, 13.00-17.00")).toBeInTheDocument();
  });

  it("PIC mengajukan lewat aksi, bukan mengirim status", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan/l1": () => Response.json(DETAIL),
        "POST /api/lowongan/l1/aksi": () => Response.json({ ...DETAIL, status: "diajukan" }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Ajukan ke Biro Immersion" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan ke Biro Immersion" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ aksi: "ajukan", alasan: null }));
  });

  it("alasan pengembalian dan peringatan PKS tampil dengan teks dan ikon", async () => {
    pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/lowongan/l1": () => Response.json({ ...DETAIL, alasan_pengembalian: "Titik terlalu jauh dari kantor.", pks_berlaku: false }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    expect(await screen.findByText(/Titik terlalu jauh dari kantor/)).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("belum memiliki PKS yang berlaku");
  });

  const DIAJUKAN = {
    ...DETAIL,
    status: "diajukan",
    status_label: "Diajukan",
    boleh_ubah: false,
    titik: [{ ...TITIK, aksi_tersedia: ["verifikasi"] }],
    aksi_tersedia: ["publikasikan", "kembalikan"],
  };

  it("Staf Biro memverifikasi titik dan tidak melihat tombol ubah atau hapus", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/lowongan/l1": () => Response.json(DIAJUKAN),
        "POST /api/titik-absen/t1/verifikasi": () => Response.json(DIAJUKAN),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");
    expect(await screen.findByRole("button", { name: "Verifikasi titik Gerbang" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Ubah titik|Hapus titik/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Klik peta" })).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Verifikasi titik Gerbang" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Verifikasi" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST" && p.path === "/api/titik-absen/t1/verifikasi")).toBe(true));
  });

  it("mengembalikan lowongan mengirim alasan; galat prasyarat publikasi tampil di dialog", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/lowongan/l1": () => Response.json(DIAJUKAN),
        "POST /api/lowongan/l1/aksi": (_r, b) =>
          (b as { aksi: string }).aksi === "publikasikan"
            ? Response.json({ kode: "prasyarat_belum_terpenuhi", pesan: "Prasyarat belum terpenuhi: 1 titik absen belum diverifikasi; verifikasi semua titik dulu." }, { status: 422 })
            : Response.json({ ...DETAIL, status: "draf" }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/lowongan/l1");

    await userEvent.click(await screen.findByRole("button", { name: "Publikasikan" }));
    let dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Publikasikan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("belum diverifikasi");
    await userEvent.click(within(dialog).getByRole("button", { name: "Batal" }));

    await userEvent.click(screen.getByRole("button", { name: "Kembalikan ke PIC" }));
    dialog = await screen.findByRole("dialog");
    await userEvent.type(within(dialog).getByLabelText("Alasan pengembalian"), "Titik terlalu jauh.");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan ke PIC" }));
    await waitFor(() => expect(panggilan.filter((p) => p.metode === "POST").at(-1)?.body).toEqual({ aksi: "kembalikan", alasan: "Titik terlalu jauh." }));
  });

  it("lowongan mitra lain: pesan server tampil dengan tombol kembali", async () => {
    pasangServer(dasar(SAYA_PIC, { "GET /api/lowongan/l9": () => Response.json({ kode: "dilarang", pesan: "Mitra ini di luar cakupan akses Anda." }, { status: 403 }) }));
    tampilRute(RUTE, "/modul/mitra/lowongan/l9");
    expect(await screen.findByRole("alert")).toHaveTextContent("di luar cakupan akses Anda");
    expect(screen.getByRole("link", { name: "Kembali ke Lowongan" })).toBeInTheDocument();
  });
});
