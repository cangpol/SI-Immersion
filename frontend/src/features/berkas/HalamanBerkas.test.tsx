import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanBerkasSaya, HalamanDetailBerkas } from "./HalamanBerkas";

const SAYA_BASE = { id: "u1", email: "u@contoh.test", tipe: "kampus", menu: ["berkas"] };
const SAYA_MAHASISWA = { ...SAYA_BASE, nama: "Ani Lestari", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }] };
const SAYA_STAF = { ...SAYA_BASE, nama: "Staf Biro", peran: [{ peran: "staf_biro_immersion", cakupan: { jenis: "global" } }] };

const AKADEMIK = { ipk: 3.5, sks_lulus: 90, semester: 5, status_aktif: true, disinkronkan_pada: "2026-11-17T03:00:00" };
const PROGRAM = {
  id: "p1",
  periode_id: "per1",
  periode: "Periode 2026",
  skema: "Internship/Co-op",
  syarat_eligibilitas: { ipk_minimum: 3, sks_lulus_minimum: 80, semester_minimum: 5 },
  dokumen_wajib: ["cv", "portofolio"],
};
const PENDAFTARAN_SAYA = {
  mahasiswa: { nim: "2026001", nama: "Ani Lestari", prodi: "Informatika", ...AKADEMIK },
  berkas_id: null as string | null,
  program_tersedia: [PROGRAM],
};

const LOLOS = [
  { kunci: "status_aktif", label: "Status aktif di SIAKAD", lolos: true, nilai_dibaca: "aktif", nilai_syarat: "aktif", keterangan: null },
  { kunci: "ipk_minimum", label: "IPK minimum", lolos: true, nilai_dibaca: "3,50", nilai_syarat: "3,00", keterangan: null },
];
const TIDAK_LOLOS = [
  LOLOS[0],
  { kunci: "ipk_minimum", label: "IPK minimum", lolos: false, nilai_dibaca: "2,50", nilai_syarat: "3,00", keterangan: "IPK 2,5 kurang dari minimum 3" },
];

type Wajib = { jenis: string; status: string; dokumen_id: string | null; nama_asli: string | null; ukuran_byte: number | null; versi: number | null };
const BELUM = (jenis: string): Wajib => ({ jenis, status: "belum", dokumen_id: null, nama_asli: null, ukuran_byte: null, versi: null });
const ADA = (jenis: string): Wajib => ({ jenis, status: "menunggu", dokumen_id: `d-${jenis}`, nama_asli: `${jenis}.pdf`, ukuran_byte: 2048, versi: 1 });

function berkas(ubah: Record<string, unknown> = {}, pendaftaran: Record<string, unknown> | null = {}) {
  return {
    id: "b1",
    status: "draf",
    status_label: "Draf",
    tahap: 3,
    status_sejak: "2026-11-10T03:00:00Z",
    versi: 1,
    periode_id: "per1",
    periode: "Periode 2026",
    program_id: "p1",
    nim: "2026001",
    mahasiswa: "Ani Lestari",
    prodi: "Informatika",
    aksi_tersedia: [{ aksi: "ajukan", ke_status: "diajukan", wajib_alasan: false }],
    pendaftaran:
      pendaftaran === null
        ? null
        : {
            skema: "Internship/Co-op",
            akademik: AKADEMIK,
            isian: { minat: null, motivasi: null },
            dokumen_wajib: [BELUM("cv"), BELUM("portofolio")],
            eligibilitas: LOLOS,
            eligibilitas_langsung: true,
            eligibilitas_dicek_pada: null,
            boleh_ubah: true,
            alasan_pengembalian: null,
            alasan_penolakan: null,
            ...pendaftaran,
          },
    ...ubah,
  };
}

const RUTE = [
  { path: "/modul/berkas", element: <HalamanBerkasSaya /> },
  { path: "/modul/berkas/:id", element: <HalamanDetailBerkas /> },
];

function dasar(saya: object, ekstra: PetaServer = {}): PetaServer {
  return { "GET /api/saya": () => Response.json(saya), ...ekstra };
}

afterEach(() => vi.unstubAllGlobals());

describe("Daftar Immersion: mahasiswa belum punya berkas", () => {
  it("data akademik tampil sebagai teks terkunci, tanpa kolom isian IPK/SKS/semester", async () => {
    pasangServer(dasar(SAYA_MAHASISWA, { "GET /api/pendaftaran/saya": () => Response.json(PENDAFTARAN_SAYA) }));
    tampilRute(RUTE, "/modul/berkas");

    expect(await screen.findByRole("heading", { level: 1, name: "Daftar Immersion" })).toBeInTheDocument();
    const kartu = screen.getByRole("region", { name: "Data akademik" });
    expect(within(kartu).getByText("3,50")).toBeInTheDocument();
    expect(within(kartu).getByText("90")).toBeInTheDocument();
    expect(within(kartu).getByText("Terkunci")).toBeInTheDocument();
    // Tidak ada satu pun kontrol isian bernama IPK, SKS, atau semester.
    expect(screen.queryByLabelText(/ipk|sks|semester/i)).toBeNull();
    expect(screen.queryByRole("spinbutton")).toBeNull();
    expect(kartu.querySelector("input, textarea, select")).toBeNull();
  });

  it("memilih program menampilkan syarat dan dokumen dari Aturan Skema, lalu mulai hanya mengirim program_id", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json(PENDAFTARAN_SAYA),
        "POST /api/pendaftaran": () => Response.json(berkas(), { status: 201 }),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");

    expect(await screen.findByText(/IPK minimal 3,00, SKS lulus minimal 80, semester minimal 5/)).toBeInTheDocument();
    expect(screen.getByText("CV, Portofolio")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Mulai pendaftaran" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST" && p.path === "/api/pendaftaran")).toBeDefined());
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ program_id: "p1" });
  });

  it("tanpa program yang dibuka: empty state dengan langkah berikutnya", async () => {
    pasangServer(dasar(SAYA_MAHASISWA, { "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, program_tersedia: [] }) }));
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByText("Belum ada program yang membuka pendaftaran")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kembali ke Beranda" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Mulai pendaftaran" })).toBeNull();
  });

  it("akun yang belum tertaut ke SIAKAD: pesan galat yang menjelaskan cara memperbaiki", async () => {
    pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () =>
          Response.json({ kode: "dilarang", pesan: "Akun Anda belum tertaut ke data mahasiswa di SIAKAD. Hubungi BAA agar NIM Anda disinkronkan." }, { status: 403 }),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("alert")).toHaveTextContent("Hubungi BAA");
  });

  it("peran selain mahasiswa mendapat daftar berkas dan tautan ke Inbox, bukan formulir pendaftaran", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/berkas": () => Response.json({ berkas: [], total: 0, halaman: 1, ukuran: 20 }) }));
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByText("Belum ada berkas pada tahap ini")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Inbox di Beranda" })).toHaveAttribute("href", "/");
    expect(screen.queryByRole("button", { name: "Mulai pendaftaran" })).toBeNull();
  });
});

describe("Daftar Immersion: berkas draf", () => {
  function pasangDraf(pendaftaran: Record<string, unknown> = {}, ekstra: PetaServer = {}) {
    return pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas({}, pendaftaran)),
        ...ekstra,
      }),
    );
  }

  it("menampilkan header berkas, hasil eligibilitas dengan ikon dan teks, dan yang masih kurang", async () => {
    pasangDraf({ eligibilitas: TIDAK_LOLOS });
    tampilRute(RUTE, "/modul/berkas");

    expect(await screen.findByRole("heading", { level: 1, name: "Daftar Immersion" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Posisi berkas pada 8 tahap" })).toBeInTheDocument();
    const elig = screen.getByRole("region", { name: "Cek eligibilitas" });
    expect(within(elig).getByText("Ada syarat yang belum terpenuhi.")).toBeInTheDocument();
    expect(within(elig).getByText("Belum lolos")).toBeInTheDocument();
    expect(within(elig).getByText("Data Anda: 2,50 · Syarat: 3,00")).toBeInTheDocument();
    expect(within(elig).getByText("IPK 2,5 kurang dari minimum 3")).toBeInTheDocument();
    // Daftar kekurangan dan tombol Ajukan yang dinonaktifkan.
    const tindakan = screen.getByRole("region", { name: "Tindakan" });
    expect(within(tindakan).getByText("Unggah dokumen CV")).toBeInTheDocument();
    expect(within(tindakan).getByText("Unggah dokumen Portofolio")).toBeInTheDocument();
    expect(within(tindakan).getByRole("button", { name: "Ajukan" })).toBeDisabled();
  });

  it("draf tersimpan otomatis: hanya program, minat, dan motivasi yang dikirim", async () => {
    const panggilan = pasangDraf({}, { "PUT /api/berkas/b1/isian": () => Response.json(berkas()) });
    tampilRute(RUTE, "/modul/berkas");

    await userEvent.type(await screen.findByLabelText("Minat"), "Analitik data");
    await waitFor(() => expect(panggilan.filter((p) => p.metode === "PUT").length).toBeGreaterThan(0), { timeout: 4000 });
    const terakhir = panggilan.filter((p) => p.metode === "PUT").at(-1)!;
    expect(terakhir.body).toEqual({ program_id: "p1", minat: "Analitik data", motivasi: "" });
    expect(await screen.findByText("Draf tersimpan otomatis.")).toBeInTheDocument();
  });

  it("kegagalan simpan ditampilkan dengan penjelasan", async () => {
    pasangDraf({}, { "PUT /api/berkas/b1/isian": () => Response.json({ kode: "data_tidak_valid", pesan: "Minat terlalu panjang. Ringkas hingga maksimal 500 karakter." }, { status: 422 }) });
    tampilRute(RUTE, "/modul/berkas");
    await userEvent.type(await screen.findByLabelText("Minat"), "x");
    expect(await screen.findByText(/Belum tersimpan: Minat terlalu panjang/, {}, { timeout: 4000 })).toBeInTheDocument();
  });

  it("alasan pengembalian tampil sebagai peringatan", async () => {
    pasangDraf({ alasan_pengembalian: "CV belum memuat kontak." });
    tampilRute(RUTE, "/modul/berkas");
    const banner = await screen.findByRole("alert");
    expect(banner).toHaveTextContent("Berkas dikembalikan untuk revisi");
    expect(banner).toHaveTextContent("CV belum memuat kontak.");
  });

  it("unggah dokumen mengirim isi mentah dengan jenis dan nama; berkas lebih dari 5 MB ditolak di layar", async () => {
    const panggilan = pasangDraf({}, { "POST /api/berkas/b1/dokumen": () => Response.json({ id: "d1", jenis: "cv", versi: 1, nama_asli: "cv.pdf", jenis_isi: "application/pdf", ukuran_byte: 9, status_verifikasi: "menunggu" }, { status: 201 }) });
    tampilRute(RUTE, "/modul/berkas");

    const input = await screen.findByLabelText("Berkas untuk CV");
    await userEvent.upload(input, new File(["%PDF-1.7"], "cv.pdf", { type: "application/pdf" }));
    await waitFor(() => expect(panggilan.find((p) => p.path === "/api/berkas/b1/dokumen")).toBeDefined());
    const unggah = panggilan.find((p) => p.path === "/api/berkas/b1/dokumen")!;
    expect(unggah.query).toBe("?jenis=cv&nama=cv.pdf");
    expect(unggah.body).toBe("%PDF-1.7");

    const besar = new File(["x"], "besar.pdf", { type: "application/pdf" });
    Object.defineProperty(besar, "size", { value: 5 * 1024 * 1024 + 1 });
    await userEvent.upload(screen.getByLabelText("Berkas untuk Portofolio"), besar);
    expect(await screen.findByText(/lebih dari 5 MB/)).toBeInTheDocument();
    expect(panggilan.filter((p) => p.path === "/api/berkas/b1/dokumen")).toHaveLength(1);
  });

  it("siap diajukan: Ajukan hanya mengirim aksi, tidak pernah status", async () => {
    const panggilan = pasangDraf(
      { dokumen_wajib: [ADA("cv"), ADA("portofolio")] },
      { "POST /api/berkas/b1/aksi": () => Response.json(berkas({ status: "diajukan", status_label: "Diajukan", aksi_tersedia: [] }, { boleh_ubah: false, eligibilitas_langsung: false })) },
    );
    tampilRute(RUTE, "/modul/berkas");

    const tombol = await screen.findByRole("button", { name: "Ajukan" });
    expect(tombol).toBeEnabled();
    await userEvent.click(tombol);
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan" }));
    await waitFor(() => expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")).toBeDefined());
    expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")!.body).toEqual({ aksi: "ajukan" });
  });

  it("tanpa pelanggaran aksesibilitas", async () => {
    pasangDraf({ eligibilitas: TIDAK_LOLOS, dokumen_wajib: [ADA("cv"), BELUM("portofolio")], alasan_pengembalian: "Perbaiki CV." });
    const { container } = tampilRute(RUTE, "/modul/berkas");
    await screen.findByRole("heading", { level: 1, name: "Daftar Immersion" });
    const hasil = await axe(container, { rules: { "color-contrast": { enabled: false } } }); // jsdom tidak menghitung warna; dicek di kontras.test.ts
    expect(hasil.violations).toEqual([]);
  });
});

describe("Berkas bagi peninjau", () => {
  const DIAJUKAN = berkas(
    { status: "diajukan", status_label: "Diajukan", aksi_tersedia: [{ aksi: "verifikasi", ke_status: "terverifikasi", wajib_alasan: false }, { aksi: "kembalikan", ke_status: "draf", wajib_alasan: true }] },
    { boleh_ubah: false, eligibilitas_langsung: false, eligibilitas_dicek_pada: "2026-11-17T03:00:00", dokumen_wajib: [ADA("cv"), ADA("portofolio")], isian: { minat: "Analitik", motivasi: null } },
  );

  it("melihat data tanpa bisa mengubah: tidak ada kolom isian atau tombol unggah, hanya tindakan miliknya", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/berkas/b1": () => Response.json(DIAJUKAN) }));
    tampilRute(RUTE, "/modul/berkas/b1");

    expect(await screen.findByRole("heading", { level: 1, name: "Berkas Ani Lestari" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Data akademik" })).toBeInTheDocument();
    expect(screen.getByText("Analitik")).toBeInTheDocument();
    expect(screen.getByText(/Hasil pemeriksaan tersimpan/)).toBeInTheDocument();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByLabelText(/Berkas untuk/)).toBeNull();
    expect(screen.queryByRole("button", { name: /Unggah|Ganti/ })).toBeNull();
    expect(screen.getAllByRole("button", { name: /^Unduh/ })).toHaveLength(2);
    const tindakan = screen.getByRole("region", { name: "Tindakan" });
    expect(within(tindakan).getByRole("button", { name: "Verifikasi" })).toBeEnabled();
    // Satu tombol primary: langkah maju (Verifikasi), bukan Kembalikan, walau server mengurutkannya lebih dulu.
    expect(within(tindakan).getByRole("button", { name: "Verifikasi" }).className).toContain("bg-primary");
    expect(within(tindakan).getByRole("button", { name: "Kembalikan untuk revisi" }).className).not.toContain("bg-primary");
    expect(within(tindakan).queryByRole("button", { name: "Ajukan" })).toBeNull();
  });

  it("mengembalikan berkas mewajibkan alasan dan mengirimnya lewat satu pintu aksi", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/berkas/b1": () => Response.json(DIAJUKAN),
        "POST /api/berkas/b1/aksi": () => Response.json(berkas({ status: "draf", aksi_tersedia: [] })),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");

    await userEvent.click(await screen.findByRole("button", { name: "Kembalikan untuk revisi" }));
    const dialog = await screen.findByRole("dialog");
    // Peringatan "tidak bisa diperbaiki" hanya milik dialog Tolak.
    expect(dialog).not.toHaveTextContent("tidak bisa diperbaiki");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan untuk revisi" }));
    expect(await within(dialog).findByText(/Tulis alasan singkat/)).toBeInTheDocument();
    expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")).toBeUndefined();

    await userEvent.type(within(dialog).getByLabelText("Alasan"), "CV buram");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan untuk revisi" }));
    await waitFor(() => expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")).toBeDefined());
    expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")!.body).toEqual({ aksi: "kembalikan", alasan: "CV buram" });
  });

  it("Tolak: dialog menjelaskan kapan dipakai, mewajibkan alasan, dan bukan tombol utama", async () => {
    const dengan_tolak = { ...DIAJUKAN, aksi_tersedia: [...DIAJUKAN.aksi_tersedia, { aksi: "tolak", ke_status: "tidak_lolos", wajib_alasan: true }] };
    const panggilan = pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/berkas/b1": () => Response.json(dengan_tolak),
        "POST /api/berkas/b1/aksi": () => Response.json(berkas({ status: "tidak_lolos", aksi_tersedia: [] })),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");

    const tombol = await screen.findByRole("button", { name: "Tolak" });
    expect(tombol.className).not.toContain("bg-primary");
    await userEvent.click(tombol);
    const dialog = await screen.findByRole("dialog", { name: "Tolak?" });
    expect(dialog).toHaveTextContent("Hanya untuk masalah yang tidak bisa diperbaiki");
    expect(dialog).toHaveTextContent("pilih Kembalikan untuk revisi");
    expect(dialog).toHaveTextContent("Alasan Anda dikirim ke mahasiswa");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak" }));
    expect(await within(dialog).findByText(/Tulis alasan singkat/)).toBeInTheDocument();
    expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")).toBeUndefined();
    const hasil = await axe(dialog, { rules: { "color-contrast": { enabled: false } } });
    expect(hasil.violations).toEqual([]);

    await userEvent.type(within(dialog).getByLabelText("Alasan"), "Transkrip palsu");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak" }));
    await waitFor(() => expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")).toBeDefined());
    expect(panggilan.find((p) => p.path === "/api/berkas/b1/aksi")!.body).toEqual({ aksi: "tolak", alasan: "Transkrip palsu" });
  });

  it("berkas ditolak menampilkan alasannya kepada mahasiswa dan peninjau", async () => {
    const ditolak = () =>
      Response.json(berkas({ status: "tidak_lolos", status_label: "Tidak Lolos", tahap: null, aksi_tersedia: [] }, { boleh_ubah: false, alasan_penolakan: "Transkrip palsu." }));
    pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": ditolak,
      }),
    );
    const { container, unmount } = tampilRute(RUTE, "/modul/berkas");
    const kotak = await screen.findByRole("alert");
    expect(kotak).toHaveTextContent("Berkas ditolak");
    expect(kotak).toHaveTextContent("Transkrip palsu.");
    expect(kotak).toHaveTextContent("Anda bisa mendaftar lagi pada periode berikutnya");
    const hasil = await axe(container, { rules: { "color-contrast": { enabled: false } } });
    expect(hasil.violations).toEqual([]);
    unmount();
    vi.unstubAllGlobals();

    pasangServer(dasar(SAYA_STAF, { "GET /api/berkas/b1": ditolak }));
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("alert")).toHaveTextContent("Mahasiswa bisa mendaftar lagi pada periode berikutnya");
  });

  it("peran tanpa akses ke data pendaftaran (blok kosong) melihat penjelasan, bukan data", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/berkas/b1": () => Response.json(berkas({ aksi_tersedia: [] }, null)) }));
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByText(/tidak mencakup data pendaftaran mahasiswa/)).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Data akademik" })).toBeNull();
  });

  it("berkas di luar cakupan: pesan server ditampilkan", async () => {
    pasangServer(dasar(SAYA_STAF, { "GET /api/berkas/b1": () => Response.json({ kode: "dilarang", pesan: "Berkas ini di luar cakupan akses Anda." }, { status: 403 }) }));
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("alert")).toHaveTextContent("di luar cakupan akses Anda");
  });
});

describe("Berkas: kartu Matching (preferensi dan Learning Agreement)", () => {
  const PREFERENSI = { boleh_ubah: true, maks: 3, dipilih: [], tersedia: [{ id: "l1", judul: "Analis Data", mitra: "PT Alfa", lokasi: "Jakarta", kompetensi: "Python", kuota: 2, urutan: null }] };
  const LA = {
    ada: true,
    berkas_id: "b1",
    versi: [{ id: "la1", versi: 1, status: "draf" }],
    terbaru: {
      id: "la1",
      versi: 1,
      status: "draf",
      isi: "Isi LA",
      hash_isi: "a".repeat(64),
      alasan_amandemen: null,
      tanda_tangan: [],
      giliran: "mahasiswa",
      boleh_tandatangani: true,
      dibuat_pada: "2026-11-17T03:00:00Z",
      berlaku_pada: null,
    },
  };
  const SAYA_PIC = { ...SAYA_BASE, nama: "PIC Alfa", peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", mitra_id: "m1" } }], menu: ["matching"] };

  it("mahasiswa Eligible melihat kartu Preferensi lowongan, bukan Learning Agreement", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas({ status: "eligible", status_label: "Eligible", aksi_tersedia: [] }, { boleh_ubah: false })),
        "GET /api/berkas/b1/preferensi": () => Response.json(PREFERENSI),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("heading", { name: "Preferensi lowongan" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Pilih Analis Data" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Learning Agreement" })).toBeNull();
    expect(panggilan.some((p) => p.path === "/api/berkas/b1/la")).toBe(false);
  });

  it("berkas Draf tidak memuat preferensi maupun LA dari server", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas()),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    await screen.findByRole("heading", { level: 1, name: "Daftar Immersion" });
    expect(screen.queryByRole("heading", { name: "Preferensi lowongan" })).toBeNull();
    expect(panggilan.some((p) => p.path.endsWith("/preferensi") || p.path.endsWith("/la"))).toBe(false);
  });

  it("mahasiswa yang sudah Ditempatkan melihat Learning Agreement dengan tombol tanda tangan", async () => {
    pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas({ status: "ditempatkan", status_label: "Ditempatkan", aksi_tersedia: [] }, { boleh_ubah: false })),
        "GET /api/berkas/b1/la": () => Response.json(LA),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByRole("heading", { name: "Learning Agreement" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tanda tangani" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Preferensi lowongan" })).toBeNull();
  });

  it("PIC Mitra (tanpa akses data pendaftaran) tetap melihat Learning Agreement penempatan mitranya", async () => {
    pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/berkas/b1": () => Response.json(berkas({ status: "ditempatkan", status_label: "Ditempatkan", aksi_tersedia: [] }, null)),
        "GET /api/berkas/b1/la": () => Response.json({ ...LA, terbaru: { ...LA.terbaru, giliran: "pic_mitra", status: "ttd_mahasiswa", boleh_tandatangani: true } }),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("heading", { name: "Learning Agreement" })).toBeInTheDocument();
    expect(screen.getByText("Peran Anda tidak mencakup data pendaftaran mahasiswa pada berkas ini.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tanda tangani" })).toBeInTheDocument();
  });
});

describe("Berkas: kartu Matching bagi Biro Immersion dan Kaprodi", () => {
  const SAYA_KEPALA = { ...SAYA_BASE, nama: "Kepala Biro", peran: [{ peran: "kepala_biro_immersion", cakupan: { jenis: "global" } }], menu: ["berkas", "matching"] };
  const SAYA_KAPRODI = { ...SAYA_BASE, nama: "Kaprodi", peran: [{ peran: "kaprodi", cakupan: { jenis: "prodi", prodi_id: "pr1" } }], menu: ["berkas", "matching"] };
  const LOWONGAN = { judul: "Analis Data", mitra: "PT Alfa", kompetensi: "Python", deskripsi: "Analisis data.", lokasi: "Jakarta" };
  const CATATAN = { lowongan: LOWONGAN, ada: false, sesuai: null, catatan: null, diperbarui_pada: null };
  const LA_BERLAKU = {
    ada: true,
    berkas_id: "b1",
    versi: [{ id: "la1", versi: 1, status: "berlaku" }],
    terbaru: { id: "la1", versi: 1, status: "berlaku", isi: "Isi LA", hash_isi: "a".repeat(64), alasan_amandemen: null, tanda_tangan: [], giliran: null, boleh_tandatangani: false, dibuat_pada: "2026-11-17T03:00:00Z", berlaku_pada: "2026-11-18T03:00:00Z" },
  };
  const berkasStatus = (status: string, label: string) => () => Response.json(berkas({ status, status_label: label, aksi_tersedia: [] }, { boleh_ubah: false }));

  it("Staf pada berkas Matching melihat panel rekomendasi dan shortlist", async () => {
    pasangServer(
      dasar(SAYA_STAF, {
        "GET /api/berkas/b1": berkasStatus("matching", "Matching"),
        "GET /api/matching/berkas/b1/rekomendasi": () => Response.json({ berkas_id: "b1", mahasiswa: "Ani Lestari", nim: "2026001", prodi: "Informatika", jumlah_preferensi: 0, lowongan: [] }),
        "GET /api/berkas/b1/preferensi": () => Response.json({ boleh_ubah: false, maks: 3, dipilih: [], tersedia: [] }),
        "GET /api/matching/berkas/b1/kandidat": () => Response.json({ berkas_id: "b1", kandidat: [] }),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("heading", { name: "Matching: rekomendasi dan shortlist" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Penempatan" })).toBeNull();
  });

  it("Kaprodi pada berkas Diterima Mitra mengisi catatan CPL, tanpa panel shortlist dan tanpa tombol tetapkan", async () => {
    pasangServer(
      dasar(SAYA_KAPRODI, {
        "GET /api/berkas/b1": berkasStatus("diterima_mitra", "Diterima Mitra"),
        "GET /api/matching/berkas/b1/catatan-cpl": () => Response.json(CATATAN),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("heading", { name: "Penempatan" })).toBeInTheDocument();
    expect(await screen.findByRole("radio", { name: "Sesuai" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Simpan catatan" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Tetapkan penempatan" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Matching: rekomendasi dan shortlist" })).toBeNull();
  });

  it("Kepala pada berkas Diterima Mitra melihat tombol tetapkan, bukan formulir catatan", async () => {
    pasangServer(
      dasar(SAYA_KEPALA, {
        "GET /api/berkas/b1": berkasStatus("diterima_mitra", "Diterima Mitra"),
        "GET /api/matching/berkas/b1/catatan-cpl": () => Response.json({ ...CATATAN, ada: true, sesuai: true, catatan: "Sesuai.", diperbarui_pada: "2026-11-13T03:00:00Z" }),
      }),
    );
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("button", { name: "Tetapkan penempatan" })).toBeEnabled();
    expect(screen.queryByRole("radio")).toBeNull();
  });

  it("Staf pada berkas LA Lengkap dapat membuat amandemen; Kepala tidak", async () => {
    const server = (saya: object) =>
      dasar(saya, {
        "GET /api/berkas/b1": berkasStatus("la_lengkap", "LA Lengkap"),
        "GET /api/berkas/b1/la": () => Response.json(LA_BERLAKU),
      });
    pasangServer(server(SAYA_STAF));
    const { unmount } = tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("button", { name: "Buat amandemen" })).toBeInTheDocument();
    unmount();
    vi.unstubAllGlobals();

    pasangServer(server(SAYA_KEPALA));
    tampilRute(RUTE, "/modul/berkas/b1");
    expect(await screen.findByRole("heading", { name: "Learning Agreement" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Buat amandemen" })).toBeNull();
  });
});

describe("syarat 80 SKS dan tenggat revisi", () => {
  const PESAN = "SKS lulus Anda 74 dari minimal 80. Anda bisa mendaftar setelah nilai semester ini masuk SIAKAD.";
  const SKS_KURANG = { kunci: "sks_lulus_minimum", label: "SKS lulus minimum", lolos: false, nilai_dibaca: "74", nilai_syarat: "80", keterangan: PESAN };

  it("SKS kurang: Ajukan nonaktif dengan pesan server, formulir tetap bisa diisi", async () => {
    pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas({}, { eligibilitas: [LOLOS[0], SKS_KURANG], dokumen_wajib: [ADA("cv"), ADA("portofolio")] })),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    expect((await screen.findAllByText(PESAN)).length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: /Ajukan/ })).toBeDisabled();
    expect(screen.getByLabelText("Motivasi")).toBeEnabled();
    // Tidak ada isian atau tombol untuk mengubah atau mengabaikan SKS.
    expect(screen.queryByRole("textbox", { name: /SKS/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /abaikan|dispensasi/i })).not.toBeInTheDocument();
  });

  it("berkas yang dikembalikan menampilkan batas ajukan ulang dari server", async () => {
    pasangServer(
      dasar(SAYA_MAHASISWA, {
        "GET /api/pendaftaran/saya": () => Response.json({ ...PENDAFTARAN_SAYA, berkas_id: "b1" }),
        "GET /api/berkas/b1": () => Response.json(berkas({}, { alasan_pengembalian: "CV belum memuat kontak.", tenggat_revisi: "2026-12-04" })),
      }),
    );
    tampilRute(RUTE, "/modul/berkas");
    expect(await screen.findByText(/Batas ajukan ulang: 4 Des 2026 pukul 23\.59 WIB/)).toBeInTheDocument();
  });
});
