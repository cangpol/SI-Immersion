import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanOutcome } from "./HalamanOutcome";

const peran = (p: string) => ({ peran: p, cakupan: { jenis: "global" } });
const orang = (nama: string, p: string) => ({ ...SAYA_STAF, nama, menu: ["outcome"], peran: [peran(p)] });
const STAF = orang("Staf Biro", "staf_biro_immersion");
const LPM = orang("LPM", "lpm");
const MHS = orang("Ani", "mahasiswa");
const KAPRODI = orang("Kaprodi TI", "kaprodi");

const PERIODE = [{ id: "pr1", nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", status: "berjalan", ambang_cpl: 55 }];
const CPL = {
  periode_id: "pr1",
  periode: "Angkatan 2026",
  ambang: 55,
  baris: [
    { cpl_id: "c1", kode: "CPL1", deskripsi: "Analisis", prodi_id: "p1", prodi: "Teknik Informatika", peserta: 4, tercapai: 3, persen: 75, rata_nilai: 71.5 },
    { cpl_id: "c2", kode: "CPL2", deskripsi: "Kerja sama", prodi_id: "p1", prodi: "Teknik Informatika", peserta: 0, tercapai: 0, persen: null, rata_nilai: null },
  ],
};
const pertanyaan = { id: "q1", urutan: 1, teks: "Seberapa puas Anda?", tipe: "skala", wajib: true, opsi: [], opsi_positif: [] };
const instrumen = (ubah: Record<string, unknown> = {}) => ({
  id: "i1",
  periode_id: "pr1",
  periode: "Angkatan 2026",
  jenis: "mahasiswa",
  judul: "Survei kepuasan mahasiswa",
  dibuka_pada: null,
  jumlah_jawaban: 0,
  pertanyaan: [pertanyaan],
  aksi_tersedia: ["buka"],
  boleh_ubah: true,
  ...ubah,
});
const tugas = (ubah: Record<string, unknown> = {}) => ({
  instrumen_id: "i1",
  jenis: "mahasiswa",
  judul: "Survei kepuasan mahasiswa",
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  sudah_diisi: false,
  pertanyaan: [
    { id: "q1", urutan: 1, teks: "Seberapa puas Anda?", tipe: "skala", wajib: true, opsi: [] },
    { id: "q2", urutan: 2, teks: "Saran", tipe: "teks", wajib: false, opsi: [] },
  ],
  ...ubah,
});

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/periode": () => Response.json(PERIODE),
    "GET /api/outcome/survei/instrumen": () => Response.json([instrumen()]),
    "GET /api/outcome/survei/tugas": () => Response.json([tugas()]),
    "GET /api/outcome/cpl": () => Response.json(CPL),
    ...peta,
  });
}

const rute = [{ path: "/modul/outcome", element: <HalamanOutcome /> }];
afterEach(() => vi.unstubAllGlobals());

describe("Outcome: pengelola", () => {
  it("menampilkan instrumen draf dengan pertanyaan dan tombol buka dari aksi_tersedia", async () => {
    pasang(STAF);
    tampilRute(rute, "/modul/outcome");
    const daftar = await screen.findByRole("list", { name: "Daftar instrumen" });
    expect(within(daftar).getByRole("heading", { name: "Survei kepuasan mahasiswa" })).toBeInTheDocument();
    expect(within(daftar).getByText("Draf")).toBeInTheDocument();
    expect(within(daftar).getByText(/Seberapa puas Anda/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buka instrumen" })).toBeInTheDocument();
  });

  it("membuka instrumen hanya mengirim aksi", async () => {
    const panggilan = pasang(STAF, { "POST /api/outcome/survei/instrumen/i1/aksi": () => Response.json(instrumen({ dibuka_pada: "2026-11-20T03:00:00Z", aksi_tersedia: [], boleh_ubah: false })) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Buka instrumen" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "buka" });
  });

  it("menambah pertanyaan pilihan dengan opsi per baris", async () => {
    const panggilan = pasang(STAF, { "POST /api/outcome/survei/instrumen/i1/pertanyaan": () => Response.json({ ...pertanyaan, id: "q2" }, { status: 201 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const form = await screen.findByRole("form", { name: /Tambah pertanyaan/ });
    await user.type(within(form).getByLabelText("Teks pertanyaan"), "Status Anda?");
    await user.selectOptions(within(form).getByLabelText("Tipe jawaban"), "pilihan");
    await user.type(within(form).getByLabelText("Opsi (satu per baris)"), "Bekerja{Enter}Mencari");
    await user.click(within(form).getByRole("button", { name: "Tambah pertanyaan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ teks: "Status Anda?", tipe: "pilihan", wajib: true, opsi: ["Bekerja", "Mencari"], opsi_positif: [] });
  });

  it("menolak pertanyaan pilihan dengan satu opsi tanpa memanggil server", async () => {
    const panggilan = pasang(STAF);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const form = await screen.findByRole("form", { name: /Tambah pertanyaan/ });
    await user.type(within(form).getByLabelText("Teks pertanyaan"), "Status?");
    await user.selectOptions(within(form).getByLabelText("Tipe jawaban"), "pilihan");
    await user.type(within(form).getByLabelText("Opsi (satu per baris)"), "Bekerja");
    await user.click(within(form).getByRole("button", { name: "Tambah pertanyaan" }));
    expect(await screen.findByText(/paling sedikit 2 opsi/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
  });

  it("instrumen terbuka terkunci: tanpa formulir, hapus, atau tombol buka", async () => {
    pasang(STAF, { "GET /api/outcome/survei/instrumen": () => Response.json([instrumen({ dibuka_pada: "2026-11-20T03:00:00Z", jumlah_jawaban: 3, aksi_tersedia: [], boleh_ubah: false })]) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText(/Pertanyaan terkunci/)).toBeInTheDocument();
    expect(screen.getByText("Dibuka")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Buka instrumen" })).not.toBeInTheDocument();
    expect(screen.queryByRole("form", { name: /Tambah pertanyaan/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Hapus pertanyaan/ })).not.toBeInTheDocument();
  });

  it("LPM hanya membaca: tanpa formulir instrumen maupun tombol", async () => {
    pasang(LPM, { "GET /api/outcome/survei/instrumen": () => Response.json([instrumen({ aksi_tersedia: [], boleh_ubah: false })]) });
    tampilRute(rute, "/modul/outcome");
    await screen.findByRole("list", { name: "Daftar instrumen" });
    expect(screen.queryByLabelText("Judul")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Buka instrumen|Buat instrumen|Tambah pertanyaan/ })).not.toBeInTheDocument();
    expect(screen.queryByText("Survei untuk Anda")).not.toBeInTheDocument();
  });

  it("menampilkan empty state yang menunjukkan langkah berikutnya", async () => {
    pasang(STAF, { "GET /api/outcome/survei/instrumen": () => Response.json([]) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Belum ada instrumen pada periode ini")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buat instrumen" })).toBeInTheDocument();
  });
});

describe("Outcome: responden", () => {
  it("mahasiswa menjawab: pertanyaan wajib diperiksa lalu hanya jawaban yang dikirim", async () => {
    const panggilan = pasang(MHS, { "POST /api/outcome/survei/instrumen/i1/berkas/b1/jawaban": () => Response.json({ jawaban_id: "j1" }, { status: 201 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: /Isi survei/ }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Kirim jawaban" }));
    expect(await within(dialog).findByText(/Jawab dulu pertanyaan wajib/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await user.click(within(dialog).getByRole("radio", { name: "4" }));
    await user.click(within(dialog).getByRole("button", { name: "Kirim jawaban" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    // Pertanyaan opsional kosong tidak dikirim; tidak ada status atau responden dari klien.
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ jawaban: [{ pertanyaan_id: "q1", skala: 4 }] });
  });

  it("survei yang sudah diisi tidak punya tombol isi", async () => {
    pasang(MHS, { "GET /api/outcome/survei/tugas": () => Response.json([tugas({ sudah_diisi: true })]) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Sudah diisi")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Isi survei/ })).not.toBeInTheDocument();
    expect(screen.queryByText("Instrumen survei")).not.toBeInTheDocument();
  });

  it("menampilkan empty state saat belum ada survei", async () => {
    pasang(MHS, { "GET /api/outcome/survei/tugas": () => Response.json([]) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Belum ada survei untuk Anda")).toBeInTheDocument();
  });

  it("menampilkan pesan server saat jawaban ditolak", async () => {
    pasang(MHS, { "POST /api/outcome/survei/instrumen/i1/berkas/b1/jawaban": () => Response.json({ kode: "konflik", pesan: "Survei ini sudah dijawab untuk berkas tersebut." }, { status: 409 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: /Isi survei/ }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("radio", { name: "5" }));
    await user.click(within(dialog).getByRole("button", { name: "Kirim jawaban" }));
    expect(await within(dialog).findByText(/sudah dijawab/)).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(STAF);
    const { container } = tampilRute(rute, "/modul/outcome");
    await screen.findByRole("list", { name: "Daftar instrumen" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });

  it("dialog survei tidak melanggar aksesibilitas", async () => {
    pasang(MHS);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: /Isi survei/ }));
    const dialog = await screen.findByRole("dialog");
    expect((await axe(dialog, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Outcome: ketercapaian CPL", () => {
  it("menampilkan tabel data di samping batang, CPL tanpa data berupa teks dan bukan 0%", async () => {
    pasang(STAF);
    tampilRute(rute, "/modul/outcome");
    const tabel = await screen.findByRole("table", { name: "Ketercapaian CPL Teknik Informatika" });
    expect(within(tabel).getByText(/75% \(3 dari 4\), rata-rata 71,5/)).toBeInTheDocument();
    expect(within(tabel).getByText("Belum ada data")).toBeInTheDocument();
    expect(within(tabel).queryByText(/^0%/)).not.toBeInTheDocument();
  });

  it("Biro menyimpan ambang lewat endpoint periode dengan nama dan tanggal yang sama", async () => {
    const panggilan = pasang(STAF, { "PUT /api/periode/pr1": () => Response.json({ ...PERIODE[0], ambang_cpl: 70 }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const isian = await screen.findByLabelText("Ambang ketercapaian (nilai akhir)");
    await user.clear(isian);
    await user.type(isian, "70");
    await user.click(screen.getByRole("button", { name: "Simpan ambang" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    expect(panggilan.find((p) => p.metode === "PUT")!.body).toEqual({ nama: "Angkatan 2026", tanggal_buka: "2026-01-01", tanggal_tutup: "2026-12-31", ambang_cpl: 70 });
  });

  it("menolak ambang di luar 1 sampai 100 tanpa memanggil server", async () => {
    const panggilan = pasang(STAF);
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    const isian = await screen.findByLabelText("Ambang ketercapaian (nilai akhir)");
    await user.clear(isian);
    await user.type(isian, "150");
    await user.click(screen.getByRole("button", { name: "Simpan ambang" }));
    expect(await screen.findByText(/angka 1 sampai 100/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "PUT")).toBe(false);
  });

  it("Kaprodi hanya membaca CPL: tanpa form ambang, tanpa panel instrumen", async () => {
    pasang(KAPRODI);
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByRole("table", { name: /Ketercapaian CPL/ })).toBeInTheDocument();
    expect(screen.getByText(/Ambang ketercapaian: nilai akhir minimal 55/)).toBeInTheDocument();
    expect(screen.queryByLabelText("Ambang ketercapaian (nilai akhir)")).not.toBeInTheDocument();
    expect(screen.queryByText("Instrumen survei")).not.toBeInTheDocument();
  });

  it("menampilkan empty state saat prodi belum punya CPL", async () => {
    pasang(KAPRODI, { "GET /api/outcome/cpl": () => Response.json({ ...CPL, baris: [] }) });
    tampilRute(rute, "/modul/outcome");
    expect(await screen.findByText("Belum ada CPL")).toBeInTheDocument();
  });
});

describe("Outcome: hasil survei", () => {
  const terbuka = () => Response.json([instrumen({ dibuka_pada: "2026-11-20T03:00:00Z", jumlah_jawaban: 3, aksi_tersedia: [], boleh_ubah: false })]);
  const rekap = (isi: Record<string, unknown>) => () => Response.json({ instrumen_id: "i1", jenis: "mahasiswa", judul: "Survei", responden: 6, minimal: 5, cukup: true, pertanyaan: [], ...isi });
  const q = (ubah: Record<string, unknown>) => ({ id: "q1", urutan: 1, teks: "Puas?", tipe: "skala", jumlah: 6, cukup: true, rata: 4.5, sebaran: [], persen_positif: null, ...ubah });
  const skala = [1, 2, 3, 4, 5].map((n) => ({ label: String(n), jumlah: n === 5 ? 3 : 1 }));

  it("menjelaskan bahwa hasil disembunyikan bila responden kurang dari minimal", async () => {
    pasang(LPM, { "GET /api/outcome/survei/instrumen": terbuka, "GET /api/outcome/survei/rekap": rekap({ responden: 3, cukup: false }) });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Lihat hasil" }));
    expect(await screen.findByText(/Belum cukup responden: 3 dari minimal 5/)).toBeInTheDocument();
  });

  it("menampilkan rata-rata dengan tabel sebaran dan tidak menampilkan isi teks bebas", async () => {
    pasang(LPM, {
      "GET /api/outcome/survei/instrumen": terbuka,
      "GET /api/outcome/survei/rekap": rekap({
        pertanyaan: [q({ sebaran: skala }), q({ id: "q2", urutan: 2, teks: "Saran", tipe: "teks", rata: null }), q({ id: "q3", urutan: 3, teks: "Mentor?", jumlah: 2, cukup: false, rata: null })],
      }),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Lihat hasil" }));
    expect(await screen.findByText(/Rata-rata 4,5 dari 5/)).toBeInTheDocument();
    expect(screen.getByRole("table", { name: "Sebaran jawaban pertanyaan 1" })).toBeInTheDocument();
    expect(screen.getByText(/Isinya tidak ditampilkan/)).toBeInTheDocument();
    expect(screen.getByText(/disembunyikan karena kurang dari 5/)).toBeInTheDocument();
  });

  it("tracer menampilkan persen bekerja atau lanjut studi", async () => {
    pasang(LPM, {
      "GET /api/outcome/survei/instrumen": terbuka,
      "GET /api/outcome/survei/rekap": rekap({
        jenis: "tracer",
        responden: 5,
        pertanyaan: [q({ teks: "Status?", tipe: "pilihan", jumlah: 5, rata: null, persen_positif: 80, sebaran: [{ label: "Bekerja", jumlah: 4 }, { label: "Mencari", jumlah: 1 }] })],
      }),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Lihat hasil" }));
    expect(await screen.findByText("80% bekerja atau melanjutkan studi.")).toBeInTheDocument();
  });

  it("halaman dengan CPL dan hasil survei tidak melanggar aksesibilitas", async () => {
    pasang(LPM, { "GET /api/outcome/survei/instrumen": terbuka, "GET /api/outcome/survei/rekap": rekap({ pertanyaan: [q({ jumlah: 5, rata: 3, sebaran: skala })] }) });
    const user = userEvent.setup();
    const { container } = tampilRute(rute, "/modul/outcome");
    await user.click(await screen.findByRole("button", { name: "Lihat hasil" }));
    await screen.findByRole("table", { name: "Sebaran jawaban pertanyaan 1" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
