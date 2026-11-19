import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, SAYA_KAPRODI, SAYA_STAF, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanAturan } from "./HalamanAturan";
import { HalamanProgram } from "./HalamanProgram";

const PERIODE = { id: "p1", nama: "Angkatan 2026", tanggal_buka: "2026-08-01", tanggal_tutup: "2027-07-31", status: "direncanakan" };
const SKEMA = [
  { id: "s1", jenis: "internship_coop", nama: "Internship/Co-op" },
  { id: "s2", jenis: "research_outreach", nama: "Research & Outreach" },
];
const PROGRAM = {
  id: "pr1",
  periode_id: "p1",
  skema_id: "s1",
  skema: "Internship/Co-op",
  skema_jenis: "internship_coop",
  kuota: 20,
  status: "draf",
  aturan_skema_id: "a1",
  aturan_versi: 1,
  aturan_terkunci: false,
};

function dasar(saya: object, ekstra: PetaServer = {}): PetaServer {
  return {
    "GET /api/saya": () => Response.json(saya),
    "GET /api/periode": () => Response.json([PERIODE]),
    "GET /api/skema": () => Response.json(SKEMA),
    "GET /api/program": () => Response.json([PROGRAM]),
    ...ekstra,
  };
}

const RUTE = [
  { path: "/modul/program", element: <HalamanProgram /> },
  { path: "/modul/program/aturan/:id", element: <HalamanAturan /> },
];

afterEach(() => vi.unstubAllGlobals());

describe("Halaman Program", () => {
  it("Staf Biro melihat tombol pengelolaan dan Aturan Skema yang dapat diatur", async () => {
    pasangServer(dasar(SAYA_STAF));
    tampilRute(RUTE, "/modul/program");
    expect(await screen.findByText("Internship/Co-op")).toBeInTheDocument();
    expect(screen.getByText("Versi 1 · Dapat diubah")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Periode baru" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buka Program" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Atur aturan Internship/Co-op" })).toHaveAttribute("href", "/modul/program/aturan/a1");
  });

  it("Kaprodi hanya melihat: tanpa tombol kelola", async () => {
    pasangServer(dasar(SAYA_KAPRODI));
    tampilRute(RUTE, "/modul/program");
    expect(await screen.findByText("Internship/Co-op")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Periode baru" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Buka Program" })).toBeNull();
    expect(screen.getByRole("link", { name: "Lihat aturan Internship/Co-op" })).toBeInTheDocument();
  });

  it("Aturan terkunci ditandai dengan teks dan ikon, bukan hanya warna", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/program": () => Response.json([{ ...PROGRAM, aturan_terkunci: true }]) }));
    tampilRute(RUTE, "/modul/program");
    expect(await screen.findByText("Versi 1 · Terkunci")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Lihat aturan Internship/Co-op" })).toBeInTheDocument();
  });

  it("belum ada periode: empty state menunjukkan langkah berikutnya", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/periode": () => Response.json([]) }));
    tampilRute(RUTE, "/modul/program");
    expect(await screen.findByText("Belum ada periode")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buat periode" })).toBeInTheDocument();
  });

  it("membuka Program mengirim periode, skema, dan kuota ke satu endpoint", async () => {
    const panggilan = pasangServer(dasar(SAYA_STAF, { "POST /api/program": () => Response.json(PROGRAM, { status: 201 }) }));
    tampilRute(RUTE, "/modul/program");
    await userEvent.click(await screen.findByRole("button", { name: "Buka Program" }));
    const dialog = await screen.findByRole("dialog");

    // Validasi lokal dulu: tidak ada request.
    await userEvent.click(within(dialog).getByRole("button", { name: "Buka Program" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Pilih skema");
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.selectOptions(within(dialog).getByLabelText("Skema"), "s2");
    await userEvent.type(within(dialog).getByLabelText("Kuota peserta"), "15");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buka Program" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ periode_id: "p1", skema_id: "s2", kuota: 15 });
  });

  it("pesan galat server ditampilkan di dalam dialog", async () => {
    pasangServer(
      dasar(SAYA_STAF, {
        "POST /api/program": () => Response.json({ kode: "konflik", pesan: "Skema ini sudah punya Program di periode tersebut." }, { status: 409 }),
      }),
    );
    tampilRute(RUTE, "/modul/program");
    await userEvent.click(await screen.findByRole("button", { name: "Buka Program" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.selectOptions(within(dialog).getByLabelText("Skema"), "s1");
    await userEvent.type(within(dialog).getByLabelText("Kuota peserta"), "5");
    await userEvent.click(within(dialog).getByRole("button", { name: "Buka Program" }));
    expect(await within(dialog).findByText("Skema ini sudah punya Program di periode tersebut.")).toBeInTheDocument();
  });
});

const ATURAN = {
  id: "a1",
  skema_id: "s1",
  periode_id: "p1",
  versi: 1,
  dikunci_pada: null,
  isi: {
    syarat_eligibilitas: { ipk_minimum: 2.75, sks_lulus_minimum: 100, semester_minimum: null },
    dokumen_wajib: ["cv", "portofolio"],
    templat_la: null,
    jenis_laporan: [{ nama: "Logbook", frekuensi: "mingguan" }],
    rubrik: [{ nama: "Nilai mitra", bobot: 60 }, { nama: "Nilai dosen", bobot: 40 }],
  },
};

describe("Halaman Aturan Skema", () => {
  it("menampilkan isi dengan desimal koma dan menyimpan angka sebagai angka", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/aturan-skema/a1": () => Response.json(ATURAN),
        "PUT /api/aturan-skema/a1": () => Response.json(ATURAN),
      }),
    );
    tampilRute(RUTE, "/modul/program/aturan/a1");
    const ipk = await screen.findByLabelText("IPK minimum");
    await waitFor(() => expect(ipk).toBeEnabled());
    expect(ipk).toHaveValue("2,75");
    expect(screen.getByText("Jumlah bobot: 100 dari 100")).toBeInTheDocument();

    await userEvent.clear(ipk);
    await userEvent.type(ipk, "3,1");
    await userEvent.click(screen.getByRole("button", { name: "Simpan Aturan Skema" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    const body = panggilan.find((p) => p.metode === "PUT")?.body as { syarat_eligibilitas: { ipk_minimum: number }; dokumen_wajib: string[]; rubrik: { bobot: number }[] };
    expect(body.syarat_eligibilitas.ipk_minimum).toBe(3.1);
    expect(body.dokumen_wajib).toEqual(["cv", "portofolio"]);
    expect(body.rubrik.map((r) => r.bobot)).toEqual([60, 40]);
  });

  it("memilih siapa yang mengisi tiap komponen rubrik; aturan lama tanpa penilai dianggap Dosen Pembimbing", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/aturan-skema/a1": () => Response.json(ATURAN),
        "PUT /api/aturan-skema/a1": () => Response.json(ATURAN),
      }),
    );
    tampilRute(RUTE, "/modul/program/aturan/a1");
    const pilih = await screen.findAllByLabelText("Diisi oleh");
    await waitFor(() => expect(pilih[0]).toBeEnabled());
    expect(pilih.map((p) => (p as HTMLSelectElement).value)).toEqual(["dosen", "dosen"]);
    await userEvent.selectOptions(pilih[0]!, "mentor");
    await userEvent.click(screen.getByRole("button", { name: "Simpan Aturan Skema" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    const body = panggilan.find((p) => p.metode === "PUT")?.body as { rubrik: { nama: string; penilai: string }[] };
    expect(body.rubrik.map((r) => [r.nama, r.penilai])).toEqual([
      ["Nilai mitra", "mentor"],
      ["Nilai dosen", "dosen"],
    ]);
  });

  it("jumlah bobot yang salah ditandai dan galat server ditampilkan apa adanya", async () => {
    pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/aturan-skema/a1": () => Response.json(ATURAN),
        "PUT /api/aturan-skema/a1": () =>
          Response.json({ kode: "data_tidak_valid", pesan: "Aturan Skema belum sah: bobot rubrik berjumlah 90, harus tepat 100." }, { status: 422 }),
      }),
    );
    tampilRute(RUTE, "/modul/program/aturan/a1");
    const bobot = (await screen.findAllByLabelText("Bobot (%)"))[1]!;
    await waitFor(() => expect(bobot).toBeEnabled());
    await userEvent.clear(bobot);
    await userEvent.type(bobot, "30");
    expect(screen.getByText("Jumlah bobot: 90 dari 100")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Simpan Aturan Skema" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("bobot rubrik berjumlah 90, harus tepat 100");
  });

  it("aturan terkunci: hanya baca, ada penjelasan, tanpa tombol simpan", async () => {
    pasangServer(
      dasar(SAYA_STAF, { "GET /api/aturan-skema/a1": () => Response.json({ ...ATURAN, dikunci_pada: "2026-11-17T03:00:00Z" }) }),
    );
    tampilRute(RUTE, "/modul/program/aturan/a1");
    expect(await screen.findByText(/dikunci pada 17 Nov 2026, 10\.00 WIB/)).toBeInTheDocument();
    expect(screen.getByText(/salin aturan ini sebagai versi baru/)).toBeInTheDocument();
    expect(screen.getByLabelText("IPK minimum")).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Simpan Aturan Skema" })).toBeNull();
  });

  it("Kaprodi dapat membaca tetapi tidak menyimpan", async () => {
    pasangServer(dasar(SAYA_KAPRODI, { "GET /api/aturan-skema/a1": () => Response.json(ATURAN) }));
    tampilRute(RUTE, "/modul/program/aturan/a1");
    expect(await screen.findByLabelText("IPK minimum")).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Simpan Aturan Skema" })).toBeNull();
  });
});
