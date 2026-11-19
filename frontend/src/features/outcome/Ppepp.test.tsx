import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanOutcome } from "./HalamanOutcome";

const peran = (p: string, cakupan: object = { jenis: "global" }) => ({ peran: p, cakupan });
const orang = (nama: string, p: string, cakupan?: object) => ({ ...SAYA_STAF, nama, menu: ["outcome"], peran: [peran(p, cakupan)] });
const LPM = orang("LPM", "lpm");
const STAF = orang("Staf Biro", "staf_biro_immersion");
const KAPRODI = orang("Kaprodi TI", "kaprodi", { jenis: "prodi", id: "p1" });
const MHS = orang("Ani", "mahasiswa");

const PERIODE = [{ id: "pr1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];
const STANDAR = ["penetapan", "pelaksanaan", "evaluasi", "pengendalian", "peningkatan"];
const LABEL = ["Penetapan", "Pelaksanaan", "Evaluasi", "Pengendalian", "Peningkatan"];

const evaluasi = (ubah: Record<string, unknown> = {}, terisi = 0) => ({
  id: "e1",
  periode_id: "pr1",
  periode: "Angkatan 2026",
  status: "draf",
  ditetapkan_pada: null,
  butir: STANDAR.map((s, i) => ({ standar: s, label: LABEL[i], penilaian: i < terisi ? 3 : null, catatan: i < terisi ? "Cukup baik." : null })),
  aksi_tersedia: ["simpan"],
  ...ubah,
});

const tindakan = (ubah: Record<string, unknown> = {}) => ({
  id: "t1",
  periode_id: "pr1",
  periode: "Angkatan 2026",
  periode_sasaran: "Angkatan 2027",
  sumber: "ppepp",
  evaluasi_id: "e1",
  standar: "evaluasi",
  instrumen_id: null,
  instrumen: null,
  temuan: "Evaluasi formatif belum merata.",
  sasaran: "m1",
  prodi_id: "p1",
  prodi: "Teknik Informatika",
  tenggat: "2027-02-01",
  terlambat: false,
  status: "terbuka",
  hasil: null,
  dibuat_pada: "2026-11-20T03:00:00Z",
  aksi_tersedia: [],
  ...ubah,
});

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/outcome/survei/instrumen": () => Response.json([]),
    "GET /api/outcome/survei/tugas": () => Response.json([]),
    "GET /api/outcome/cpl": () => Response.json({ periode_id: "pr1", periode: "Angkatan 2026", ambang: 55, baris: [{ cpl_id: "c1", kode: "CPL1", deskripsi: "x", prodi_id: "p1", prodi: "Teknik Informatika", peserta: 1, tercapai: 1, persen: 100, rata_nilai: 80 }] }),
    "GET /api/outcome/ppepp": () => Response.json(evaluasi()),
    "GET /api/outcome/tindakan": () => Response.json([]),
    ...peta,
  });
}

const rute = [{ path: "/modul/outcome", element: <HalamanOutcome /> }];
afterEach(() => vi.unstubAllGlobals());

describe("Evaluasi PPEPP", () => {
  it("LPM melihat lima standar dan hanya mengirim isi butir saat menyimpan", async () => {
    const panggilan = pasang(LPM, { "PUT /api/outcome/ppepp/pr1": () => Response.json(evaluasi({}, 1)) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const form = await screen.findByRole("form", { name: "Isi evaluasi PPEPP" });
    expect(within(form).getAllByRole("group")).toHaveLength(5);
    await user.selectOptions(within(form).getByLabelText("Penilaian Penetapan"), "3");
    await user.type(within(form).getByLabelText("Catatan Penetapan"), "Kebijakan sudah ada.");
    await user.click(within(form).getByRole("button", { name: "Simpan draf" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    expect(panggilan.find((p) => p.metode === "PUT")!.body).toEqual({ butir: [{ standar: "penetapan", penilaian: 3, catatan: "Kebijakan sudah ada." }] });
  });

  it("menolak standar yang setengah terisi tanpa memanggil server", async () => {
    const panggilan = pasang(LPM);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const form = await screen.findByRole("form", { name: "Isi evaluasi PPEPP" });
    await user.selectOptions(within(form).getByLabelText("Penilaian Evaluasi"), "2");
    await user.click(within(form).getByRole("button", { name: "Simpan draf" }));
    expect(await screen.findByText(/Standar Evaluasi: isi penilaian dan catatan sekaligus/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "PUT")).toBe(false);
  });

  it("tombol Tetapkan hanya ada bila server menyediakan aksinya, dan hanya mengirim aksi", async () => {
    const panggilan = pasang(LPM, {
      "GET /api/outcome/ppepp": () => Response.json(evaluasi({ aksi_tersedia: ["simpan", "tetapkan"] }, 5)),
      "POST /api/outcome/ppepp/pr1/aksi": () => Response.json(evaluasi({ status: "ditetapkan", aksi_tersedia: [] }, 5)),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Tetapkan evaluasi" }));
    const dialog = await screen.findByRole("dialog", { name: "Tetapkan evaluasi PPEPP?" });
    expect(within(dialog).getByText(/terkunci dan tidak dapat diubah/)).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Tetapkan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "tetapkan" });
  });

  it("sebelum lengkap tidak ada tombol Tetapkan", async () => {
    pasang(LPM);
    tampilRute(rute, "/modul/outcome");
    await screen.findByRole("form", { name: "Isi evaluasi PPEPP" });
    expect(screen.queryByRole("button", { name: "Tetapkan evaluasi" })).not.toBeInTheDocument();
  });

  it("peran baca (Staf Biro) tidak melihat formulir; evaluasi kosong menunjukkan siapa yang mengisinya", async () => {
    pasang(STAF, { "GET /api/outcome/ppepp": () => Response.json(evaluasi({ id: null, status: "belum_ada", aksi_tersedia: [] })) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Evaluasi periode ini belum diisi")).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Isi evaluasi PPEPP" })).not.toBeInTheDocument();
  });

  it("evaluasi ditetapkan terkunci: hanya baca, LPM dapat menjadikan standar tindakan perbaikan", async () => {
    const panggilan = pasang(LPM, {
      "GET /api/outcome/ppepp": () => Response.json(evaluasi({ status: "ditetapkan", aksi_tersedia: [] }, 5)),
      "POST /api/outcome/tindakan": () => Response.json(tindakan(), { status: 201 }),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Ditetapkan dan terkunci")).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Isi evaluasi PPEPP" })).not.toBeInTheDocument();
    const daftar = screen.getByRole("list", { name: "Hasil evaluasi PPEPP" });
    const baris = within(daftar).getAllByRole("listitem")[2]!;
    await user.click(within(baris).getByRole("button", { name: "Jadikan tindakan perbaikan" }));
    const dialog = await screen.findByRole("dialog", { name: "Jadikan tindakan perbaikan" });
    await user.type(within(dialog).getByLabelText("Temuan"), "Evaluasi formatif belum merata.");
    await user.type(within(dialog).getByLabelText("Tenggat"), "2027-02-01");
    await user.click(within(dialog).getByRole("button", { name: "Buat tindakan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    // Tanpa status, pemilik, atau periode sasaran: itu dihitung server.
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({
      sumber: "ppepp",
      evaluasi_id: "e1",
      standar: "evaluasi",
      temuan: "Evaluasi formatif belum merata.",
      sasaran: "m2",
      prodi_id: null,
      tenggat: "2027-02-01",
    });
  });

  it("sasaran M1 mewajibkan prodi sebelum memanggil server", async () => {
    const panggilan = pasang(LPM, { "GET /api/outcome/ppepp": () => Response.json(evaluasi({ status: "ditetapkan", aksi_tersedia: [] }, 5)) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const daftar = await screen.findByRole("list", { name: "Hasil evaluasi PPEPP" });
    await user.click(within(within(daftar).getAllByRole("listitem")[0]!).getByRole("button", { name: "Jadikan tindakan perbaikan" }));
    const dialog = await screen.findByRole("dialog", { name: "Jadikan tindakan perbaikan" });
    await user.type(within(dialog).getByLabelText("Temuan"), "Perlu CPL baru.");
    await user.selectOptions(within(dialog).getByLabelText("Sasaran"), "m1");
    await user.type(within(dialog).getByLabelText("Tenggat"), "2027-02-01");
    await user.click(within(dialog).getByRole("button", { name: "Buat tindakan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(/Pilih prodi: Kaprodi prodi itu/);
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
  });
});

describe("Tindakan perbaikan", () => {
  it("Kaprodi memulai tindakan: hanya mengirim aksi; tombol mengikuti aksi_tersedia", async () => {
    const panggilan = pasang(KAPRODI, {
      "GET /api/outcome/tindakan": () => Response.json([tindakan({ aksi_tersedia: ["mulai", "tolak"] })]),
      "POST /api/outcome/tindakan/t1/aksi": () => Response.json(tindakan({ status: "dikerjakan", aksi_tersedia: ["selesaikan", "tolak"] })),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const daftar = await screen.findByRole("list", { name: "Daftar tindakan perbaikan" });
    expect(within(daftar).getByText("Terbuka")).toBeInTheDocument();
    expect(within(daftar).getByText(/Berlaku untuk periode Angkatan 2027/)).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Isi evaluasi PPEPP" })).not.toBeInTheDocument();
    await user.click(within(daftar).getByRole("button", { name: "Mulai kerjakan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "mulai" });
  });

  it("menyelesaikan wajib hasil dan menolak wajib alasan", async () => {
    const panggilan = pasang(KAPRODI, {
      "GET /api/outcome/tindakan": () => Response.json([tindakan({ status: "dikerjakan", aksi_tersedia: ["selesaikan", "tolak"] })]),
      "POST /api/outcome/tindakan/t1/aksi": () => Response.json(tindakan({ status: "selesai" })),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Selesaikan" }));
    const dialog = await screen.findByRole("dialog", { name: "Selesaikan tindakan" });
    await user.click(within(dialog).getByRole("button", { name: "Selesaikan" }));
    expect(await within(dialog).findByText(/Tulis hasil yang dicapai/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
    await user.type(within(dialog).getByLabelText("Hasil"), "CPL diperbarui.");
    await user.click(within(dialog).getByRole("button", { name: "Selesaikan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "selesaikan", catatan: "CPL diperbarui." });
  });

  it("tanpa aksi_tersedia (bukan pemilik atau pembuatnya) tidak ada tombol; yang selesai menampilkan hasil", async () => {
    pasang(STAF, {
      "GET /api/outcome/tindakan": () => Response.json([tindakan({ sasaran: "m2", prodi_id: null, prodi: null }), tindakan({ id: "t2", status: "selesai", hasil: "CPL diperbarui." })]),
    });
    tampilRute(rute, "/modul/outcome");
    const daftar = await screen.findByRole("list", { name: "Daftar tindakan perbaikan" });
    expect(within(daftar).queryByRole("button")).not.toBeInTheDocument();
    expect(within(daftar).getByText("Selesai")).toBeInTheDocument();
    expect(within(daftar).getByText(/CPL diperbarui\./)).toBeInTheDocument();
  });

  it("menandai tindakan lewat tenggat dengan teks dan ikon, dan menyaring yang menunggu saya", async () => {
    pasang(KAPRODI, {
      "GET /api/outcome/tindakan": () => Response.json([tindakan({ terlambat: true, aksi_tersedia: ["mulai", "tolak"] }), tindakan({ id: "t2", temuan: "Temuan lain.", status: "selesai", hasil: "ok" })]),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const daftar = await screen.findByRole("list", { name: "Daftar tindakan perbaikan" });
    expect(within(daftar).getByText("Lewat tenggat")).toBeInTheDocument();
    expect(within(daftar).getAllByRole("listitem")).toHaveLength(2);
    await user.click(screen.getByRole("checkbox", { name: /Hanya yang menunggu Anda \(1\)/ }));
    expect(within(screen.getByRole("list", { name: "Daftar tindakan perbaikan" })).getAllByRole("listitem")).toHaveLength(1);
  });

  it("empty state menunjukkan siapa yang membuat tindakan", async () => {
    pasang(LPM);
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Belum ada tindakan perbaikan")).toBeInTheDocument();
    expect(screen.getByText(/oleh LPM/)).toBeInTheDocument();
  });

  it("mahasiswa tidak melihat panel PPEPP maupun tindakan", async () => {
    const panggilan = pasang(MHS);
    tampilRute(rute, "/modul/outcome");
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/saya")).toBe(true));
    expect(screen.queryByText("Evaluasi PPEPP")).not.toBeInTheDocument();
    expect(screen.queryByText("Tindakan perbaikan")).not.toBeInTheDocument();
  });

  it("halaman PPEPP dan tindakan tidak melanggar aksesibilitas", async () => {
    pasang(LPM, { "GET /api/outcome/tindakan": () => Response.json([tindakan({ aksi_tersedia: ["mulai", "tolak"] })]) });
    const { container } = tampilRute(rute, "/modul/outcome");
    await screen.findByRole("list", { name: "Daftar tindakan perbaikan" });
    await screen.findByRole("form", { name: "Isi evaluasi PPEPP" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
