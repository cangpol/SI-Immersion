import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { LowonganBursa } from "../../api/matching";
import { pasangServer, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanBursa } from "./HalamanBursa";
import { LowonganCocok } from "./LowonganCocok";

vi.mock("../mitra/PetaTitik", () => ({ default: ({ titik }: { titik: { nama: string }[] }) => <div data-testid="peta">{titik.map((t) => t.nama).join(",")}</div> }));

const MAHASISWA = { ...SAYA_STAF, nama: "Ani", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas", "lowongan"] };

const lowongan = (id: string, judul: string, ubah: Partial<LowonganBursa> = {}): LowonganBursa => ({
  id,
  judul,
  mitra: "PT Alfa",
  program_id: "p1",
  skema: "Internship/Co-op",
  periode: "Periode 2026",
  lokasi: "Solo",
  deskripsi: `Deskripsi ${judul}`,
  kompetensi: "Python",
  kuota: 2,
  sisa_kuota: 1,
  uang_saku: 2_500_000,
  jadwal_kerja: [{ hari: 1, mulai: "08:00", selesai: "16:00" }],
  titik: [{ nama: "Gerbang", latitude: -7.5, longitude: 110.8, radius_m: 100 }],
  skor: 80,
  istilah_minat: ["python"],
  istilah_cpl: [],
  alasan_belum_bisa: null,
  ...ubah,
});

const SEMUA = [lowongan("l1", "Analis Data"), lowongan("l2", "Desainer Grafis", { uang_saku: null, titik: [], skor: 10, istilah_minat: [] })];
const halamanBursa = (l: LowonganBursa[] = SEMUA, ubah = {}) => ({
  lowongan: l,
  total: l.length,
  halaman: 1,
  ukuran: 10,
  pilihan_program: [{ id: "p1", skema: "Internship/Co-op", periode: "Periode 2026" }],
  pilihan_lokasi: ["Solo"],
  berkas_id: "b1",
  masih_memilih: true,
  minat_terisi: true,
  ...ubah,
});

function pasang(dipilihAwal: string[] = [], ekstra: PetaServer = {}) {
  let dipilih = dipilihAwal;
  const preferensi = () => ({
    boleh_ubah: true,
    maks: 3,
    dipilih: dipilih.map((id, i) => ({ id, judul: SEMUA.find((l) => l.id === id)?.judul ?? `Lowongan ${id}`, mitra: "PT Alfa", lokasi: null, kompetensi: null, kuota: 2, urutan: i + 1 })),
    tersedia: [],
  });
  return pasangServer({
    "GET /api/saya": () => Response.json(MAHASISWA),
    "GET /api/lowongan/bursa": () => Response.json(halamanBursa()),
    "GET /api/berkas/b1/preferensi": () => Response.json(preferensi()),
    "PUT /api/berkas/b1/preferensi": (_req, body) => {
      dipilih = (body as { lowongan_ids: string[] }).lowongan_ids;
      return Response.json(preferensi());
    },
    ...ekstra,
  });
}

const tampil = (awal = "/modul/lowongan") =>
  tampilRute(
    [
      { path: "/modul/lowongan", element: <HalamanBursa /> },
      { path: "/modul/berkas", element: <h1>Berkas Saya</h1> },
      { path: "/", element: <LowonganCocok /> },
    ],
    awal,
  );

afterEach(() => vi.unstubAllGlobals());

describe("Cari Magang", () => {
  it("membuka rincian dan menambah preferensi di urutan terakhir lewat endpoint preferensi", async () => {
    const panggilan = pasang(["l9"]);
    const { container } = tampil();
    await userEvent.click(await screen.findByRole("button", { name: /Desainer Grafis/ }));
    const rincian = screen.getByRole("region", { name: "Desainer Grafis" });
    expect(within(rincian).getByRole("heading", { name: "Desainer Grafis" })).toHaveFocus();
    expect(within(rincian).getByText("Uang saku belum diumumkan")).toBeInTheDocument();
    expect(within(rincian).getByText(/Belum ada titik absen yang diverifikasi/)).toBeInTheDocument();
    await userEvent.click(await within(rincian).findByRole("button", { name: "Jadikan preferensi (2 dari 3)" }));
    expect(await within(rincian).findByText("Preferensi ke-2 Anda")).toBeInTheDocument();
    expect(panggilan.find((p) => p.metode === "PUT")?.body).toEqual({ lowongan_ids: ["l9", "l2"] });
    expect(screen.getByRole("heading", { name: "Preferensi Anda: 2 dari 3" })).toBeInTheDocument();

    await userEvent.click(within(rincian).getByRole("button", { name: "Hapus dari preferensi" }));
    expect(await within(rincian).findByRole("button", { name: "Jadikan preferensi (2 dari 3)" })).toBeEnabled();
    expect((await axe(container)).violations).toEqual([]);
  });

  it("menampilkan uang saku, jadwal, titik absen, dan alasan kecocokan", async () => {
    pasang();
    tampil("/modul/lowongan?pilih=l1");
    const rincian = await screen.findByRole("region", { name: "Analis Data" });
    expect(within(rincian).getByText("Rp2.500.000 per bulan")).toBeInTheDocument();
    expect(within(rincian).getByText("Senin 08.00-16.00")).toBeInTheDocument();
    expect(within(rincian).getByText("Sesuai minat dan motivasi Anda: python")).toBeInTheDocument();
    expect(await within(rincian).findByTestId("peta")).toHaveTextContent("Gerbang");
  });

  it("preferensi penuh: tombol mati dan menjelaskan langkahnya", async () => {
    pasang(["l7", "l8", "l9"]);
    tampil("/modul/lowongan?pilih=l1");
    expect(await screen.findByRole("button", { name: "Jadikan preferensi (sudah 3 dari 3)" })).toBeDisabled();
    expect(screen.getByText(/Hapus satu preferensi bila ingin menggantinya/)).toBeInTheDocument();
  });

  it("belum mendaftar: alasan dari server dan tautan mulai pendaftaran, tanpa tombol preferensi", async () => {
    const alasan = "Mulai pendaftaran di Berkas Saya lebih dulu.";
    pasang([], { "GET /api/lowongan/bursa": () => Response.json(halamanBursa([lowongan("l1", "Analis Data", { alasan_belum_bisa: alasan })], { berkas_id: null })) });
    tampil();
    expect(await screen.findByText(alasan)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Mulai pendaftaran" })).toHaveAttribute("href", "/modul/berkas");
    expect(screen.queryByRole("button", { name: /Jadikan preferensi/ })).toBeNull();
  });

  it("pencarian dan saringan dikirim ke server; hasil kosong bisa dibersihkan", async () => {
    const panggilan = pasang([], {
      "GET /api/lowongan/bursa": (req) => Response.json(new URL(req.url).searchParams.get("cari") === "koki" ? halamanBursa([]) : halamanBursa()),
    });
    const { router } = tampil();
    await screen.findByRole("heading", { name: "2 lowongan" });
    await userEvent.selectOptions(screen.getByLabelText("Urutkan"), "uang_saku");
    await userEvent.click(screen.getByLabelText("Ada uang saku"));
    await userEvent.type(screen.getByLabelText("Cari posisi, mitra, atau keahlian"), "koki");
    expect(await screen.findByText("Tidak ada lowongan yang sesuai pencarian")).toBeInTheDocument();
    const terakhir = new URLSearchParams(panggilan.filter((p) => p.path === "/api/lowongan/bursa").at(-1)!.query);
    expect(Object.fromEntries(terakhir)).toEqual({ halaman: "1", ukuran: "10", urut: "uang_saku", cari: "koki", ada_uang_saku: "true" });
    await userEvent.click(screen.getByRole("button", { name: "Hapus semua saringan" }));
    expect(await screen.findByRole("heading", { name: "2 lowongan" })).toBeInTheDocument();
    expect(router.state.location.search).toBe("");
  });

  it("peran tanpa menu ini tidak memanggil bursa", async () => {
    const panggilan = pasang([], { "GET /api/saya": () => Response.json(SAYA_STAF) });
    tampil();
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/saya")).toBe(true));
    expect(screen.queryByRole("heading", { name: "Cari Magang" })).toBeNull();
    expect(panggilan.some((p) => p.path === "/api/lowongan/bursa")).toBe(false);
  });
});

describe("Lowongan cocok di Beranda", () => {
  it("menautkan langsung ke rincian lowongannya", async () => {
    const panggilan = pasang();
    tampil("/");
    expect(await screen.findByRole("link", { name: /Analis Data/ })).toHaveAttribute("href", "/modul/lowongan?pilih=l1");
    expect(panggilan[0]!.query).toBe("?ukuran=3");
  });

  it("hilang setelah mahasiswa ditempatkan", async () => {
    pasang([], { "GET /api/lowongan/bursa": () => Response.json(halamanBursa(SEMUA, { masih_memilih: false })) });
    tampil("/");
    await screen.findByText("Memuat lowongan…");
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Lowongan yang cocok untuk Anda" })).toBeNull());
  });
});
