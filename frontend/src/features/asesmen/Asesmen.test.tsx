import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanAsesmen } from "./HalamanAsesmen";
import { HalamanDetailKoreksi } from "./HalamanDetailKoreksi";
import { HalamanKoreksi } from "./HalamanKoreksi";
import { HalamanNilaiBerkas } from "./HalamanNilaiBerkas";
import { HalamanRekognisi } from "./HalamanRekognisi";

const peran = (p: string, cakupan: object = { jenis: "global" }) => ({ peran: p, cakupan });
const MENU = ["asesmen"];
const orang = (nama: string, p: string, cakupan?: object) => ({ ...SAYA_STAF, nama, menu: MENU, peran: [peran(p, cakupan)] });
const DOSEN = orang("Dosen Pembimbing", "dosen_pembimbing");
const MENTOR = orang("Mentor Mitra", "mentor_mitra", { jenis: "mitra", id: "m1" });
const KAPRODI = orang("Kaprodi", "kaprodi", { jenis: "prodi", id: "p1" });
const BAA = orang("BAA", "baa");
const STAF = orang("Staf Biro", "staf_biro_immersion");
const MAHASISWA = orang("Ani Lestari", "mahasiswa");

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({ "GET /api/saya": () => Response.json(saya), ...peta });
}

const komponen = (ubah: Record<string, unknown> = {}) => ({
  nama: "Nilai Dosen",
  bobot: 30,
  penilai: "dosen",
  skor: null,
  versi: null,
  catatan: null,
  diisi_oleh: null,
  diisi_pada: null,
  boleh_diisi: false,
  ...ubah,
});

const semester = (no: number, ubah: Record<string, unknown> = {}) => ({
  semester: no,
  id: no === 1 ? "pn1" : null,
  status: "dibuka",
  komponen: [komponen(), komponen({ nama: "Nilai Mitra", bobot: 70, penilai: "mentor" })],
  nilai_semester: null,
  nilai_huruf: null,
  lengkap: false,
  ditetapkan_pada: null,
  aksi_tersedia: [],
  ...ubah,
});

const detailPenilaian = (s1: Record<string, unknown> = {}, s2: Record<string, unknown> = {}) => ({
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  rubrik_tersusun: true,
  semester: [semester(1, s1), semester(2, s2)],
});

const syarat = (kunci: string, terpenuhi: boolean, keterangan: string) => ({ kunci, terpenuhi, keterangan });

const detailRekognisi = (ubah: Record<string, unknown> = {}) => ({
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  status_berkas: "dinilai",
  syarat: [
    syarat("penilaian_ditetapkan", true, "Nilai semester 1 dan 2 sudah ditetapkan Kaprodi."),
    syarat("lunas", true, "Administrasi keuangan sudah lunas."),
    syarat("sks_40", true, "Konversi 40 SKS pada Learning Agreement lengkap."),
  ],
  siap: true,
  nilai_akhir: 80,
  nilai_huruf: "A-",
  mata_kuliah: [{ kode: "MK01", nama: "Magang Industri", sks: 40 }],
  total_sks: 40,
  rekognisi: [],
  sks_direkognisi: 0,
  boleh_posting: false,
  ...ubah,
});

const koreksi = (ubah: Record<string, unknown> = {}) => ({
  id: "kr1",
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  alasan: "Skor dosen salah input",
  status: "diajukan",
  diajukan_oleh: { id: "u1", nama: "Kaprodi" },
  diajukan_pada: "2026-11-18T03:00:00Z",
  diputus_oleh: null,
  diputus_pada: null,
  catatan_putusan: null,
  perubahan: [{ semester: 1, komponen: "Nilai Dosen", skor_lama: 70, skor_baru: 100 }],
  dampak: {
    semester: [{ semester: 1, lama: 84, baru: 93 }],
    nilai_akhir_lama: 80,
    huruf_lama: "A-",
    nilai_akhir_baru: 88,
    huruf_baru: "A",
  },
  aksi_tersedia: [],
  ...ubah,
});

const rute = [
  { path: "/modul/asesmen", element: <HalamanAsesmen /> },
  { path: "/modul/asesmen/berkas/:id", element: <HalamanNilaiBerkas /> },
  { path: "/modul/asesmen/rekognisi", element: <HalamanRekognisi /> },
  { path: "/modul/asesmen/koreksi", element: <HalamanKoreksi /> },
  { path: "/modul/asesmen/koreksi/:id", element: <HalamanDetailKoreksi /> },
];

const berkasAsesmen = (ubah: Record<string, unknown> = {}) => ({
  berkas_id: "b1",
  nim: "MHS-1",
  mahasiswa: "Ani Lestari",
  status_berkas: "berjalan",
  semester_1: "dibuka",
  semester_2: "belum_dimulai",
  ...ubah,
});

afterEach(() => vi.unstubAllGlobals());

describe("Beranda Asesmen", () => {
  it("Dosen melihat berkas yang dinilai dengan status tiap semester dan tautan ke halaman berkas", async () => {
    pasang(DOSEN, { "GET /api/asesmen/berkas": () => Response.json([berkasAsesmen()]) });
    tampilRute(rute, "/modul/asesmen");
    const daftar = await screen.findByRole("list", { name: "Berkas asesmen" });
    const kartu = within(daftar).getByRole("listitem");
    expect(within(kartu).getByText("Skor belum lengkap")).toBeInTheDocument();
    expect(within(kartu).getByText("Belum dimulai")).toBeInTheDocument();
    expect(within(kartu).getByRole("link", { name: "Buka penilaian" })).toHaveAttribute("href", "/modul/asesmen/berkas/b1");
    // Dosen tidak punya tab Rekognisi atau Koreksi Nilai.
    expect(screen.queryByRole("navigation", { name: "Asesmen" })).not.toBeInTheDocument();
  });

  it("menampilkan empty state yang menjelaskan kapan berkas muncul", async () => {
    pasang(MENTOR, { "GET /api/asesmen/berkas": () => Response.json([]) });
    tampilRute(rute, "/modul/asesmen");
    await screen.findByText("Belum ada berkas untuk dinilai");
  });

  it("Kaprodi melihat penilaian yang menunggu penetapannya", async () => {
    pasang(KAPRODI, {
      "GET /api/asesmen/berkas": () => Response.json([berkasAsesmen({ semester_1: "komponen_terisi" })]),
      "GET /api/asesmen/penilaian": () =>
        Response.json([{ id: "pn1", berkas_id: "b1", nim: "MHS-1", mahasiswa: "Ani Lestari", semester: 1, status: "komponen_terisi", nilai_semester: null, nilai_huruf: null }]),
    });
    tampilRute(rute, "/modul/asesmen");
    const menunggu = await screen.findByRole("list", { name: "Penilaian menunggu penetapan" });
    expect(within(menunggu).getByRole("link", { name: "Tinjau" })).toHaveAttribute("href", "/modul/asesmen/berkas/b1");
    expect(screen.getByRole("link", { name: "Koreksi Nilai" })).toBeInTheDocument();
  });

  it("mahasiswa melihat judul nilai miliknya", async () => {
    pasang(MAHASISWA, { "GET /api/asesmen/berkas": () => Response.json([berkasAsesmen()]) });
    tampilRute(rute, "/modul/asesmen");
    await screen.findByText("Nilai dan rekognisi Anda");
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(KAPRODI, {
      "GET /api/asesmen/berkas": () => Response.json([berkasAsesmen()]),
      "GET /api/asesmen/penilaian": () => Response.json([]),
    });
    const { container } = tampilRute(rute, "/modul/asesmen");
    await screen.findByRole("list", { name: "Berkas asesmen" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Halaman berkas: penilaian", () => {
  const dasar = (saya: object, penilaian: object, rekognisi: object = detailRekognisi(), tambahan: PetaServer = {}) =>
    pasang(saya, {
      "GET /api/asesmen/berkas/b1/penilaian": () => Response.json(penilaian),
      "GET /api/asesmen/berkas/b1/rekognisi": () => Response.json(rekognisi),
      "GET /api/keuangan/berkas/b1": () => Response.json({ status: { lunas: true, belum_lunas: 0, belum_terbit: 0 }, tagihan: [] }),
      ...tambahan,
    });

  it("Dosen mengisi skor komponennya dengan desimal koma; hanya skor yang dikirim", async () => {
    const panggilan = dasar(
      DOSEN,
      detailPenilaian({ komponen: [komponen({ boleh_diisi: true }), komponen({ nama: "Nilai Mitra", bobot: 70, penilai: "mentor" })] }),
      detailRekognisi(),
      { "POST /api/asesmen/berkas/b1/penilaian/1/nilai": () => Response.json(detailPenilaian()) },
    );
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    // Hanya komponen milik Dosen yang punya isian.
    expect(await screen.findByLabelText("Skor Nilai Dosen")).toBeInTheDocument();
    expect(screen.queryByLabelText("Skor Nilai Mitra")).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Skor Nilai Dosen"), "82,5");
    await user.click(screen.getByRole("button", { name: "Simpan skor" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    const kirim = panggilan.find((p) => p.metode === "POST")!;
    expect(kirim.path).toBe("/api/asesmen/berkas/b1/penilaian/1/nilai");
    expect(kirim.body).toEqual({ komponen: "Nilai Dosen", skor: 82.5, catatan: null });
  });

  it("menolak skor di luar rentang tanpa memanggil server", async () => {
    const panggilan = dasar(DOSEN, detailPenilaian({ komponen: [komponen({ boleh_diisi: true })] }));
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await user.type(await screen.findByLabelText("Skor Nilai Dosen"), "120");
    await user.click(screen.getByRole("button", { name: "Simpan skor" }));
    expect(await screen.findByText(/Skor harus berupa angka 0 sampai 100/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
  });

  it("menampilkan galat server yang menjelaskan cara memperbaiki", async () => {
    dasar(DOSEN, detailPenilaian({ komponen: [komponen({ boleh_diisi: true })] }), detailRekognisi(), {
      "POST /api/asesmen/berkas/b1/penilaian/1/nilai": () =>
        Response.json({ kode: "urutan_tidak_sah", pesan: "Nilai semester 1 sudah ditetapkan dan tidak dapat diubah." }, { status: 409 }),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await user.type(await screen.findByLabelText("Skor Nilai Dosen"), "80");
    await user.click(screen.getByRole("button", { name: "Simpan skor" }));
    expect(await screen.findByText("Nilai semester 1 sudah ditetapkan dan tidak dapat diubah.")).toBeInTheDocument();
  });

  it("Kaprodi menetapkan nilai hanya bila server menyediakan aksinya; hanya aksi yang dikirim", async () => {
    const panggilan = dasar(
      KAPRODI,
      detailPenilaian({ status: "komponen_terisi", lengkap: true, nilai_semester: 84, aksi_tersedia: ["tetapkan"] }),
      detailRekognisi({ status_berkas: "berjalan", siap: false }),
      { "POST /api/asesmen/penilaian/pn1/aksi": () => Response.json(detailPenilaian({ status: "ditetapkan", nilai_semester: 84, nilai_huruf: "A-" })) },
    );
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    expect(await screen.findByText(/Pratinjau nilai semester/)).toBeInTheDocument();
    // Semester 2 belum punya aksi, jadi hanya satu tombol Tetapkan.
    expect(screen.getAllByRole("button", { name: /Tetapkan nilai semester/ })).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Tetapkan nilai semester 1" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Tetapkan nilai" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    const kirim = panggilan.find((p) => p.metode === "POST")!;
    expect(kirim.body).toEqual({ aksi: "tetapkan" });
  });

  it("mahasiswa tidak melihat rincian skor ataupun isian", async () => {
    dasar(MAHASISWA, detailPenilaian({ komponen: [], status: "ditetapkan", nilai_semester: 84, nilai_huruf: "A-" }, { komponen: [] }));
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    expect((await screen.findAllByText(/Nilai semester/)).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/Rincian skor komponen tidak ditampilkan/).length).toBeGreaterThan(0);
    expect(screen.queryByRole("button", { name: /Simpan skor|Koreksi skor/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Tetapkan nilai/ })).not.toBeInTheDocument();
  });

  it("menjelaskan bila rubrik belum disusun", async () => {
    dasar(DOSEN, { ...detailPenilaian({ komponen: [] }, { komponen: [] }), rubrik_tersusun: false });
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    expect((await screen.findAllByText(/Rubrik penilaian program ini belum disusun/)).length).toBe(2);
  });

  it("mahasiswa melihat tagihannya; Dosen tidak memuat data keuangan sama sekali", async () => {
    const tagihan = {
      status: { lunas: false, belum_lunas: 1, belum_terbit: 0 },
      tagihan: [{ id: "t1", berkas_id: "b1", nim: "MHS-1", mahasiswa: "Ani Lestari", komponen: "Asuransi", jumlah: 500000, status: "belum_lunas", diterbitkan_pada: "2026-11-18T03:00:00Z", dilunasi_pada: null, sumber_lunas: null, aksi_tersedia: [] }],
    };
    dasar(MAHASISWA, detailPenilaian({ komponen: [] }, { komponen: [] }), detailRekognisi(), { "GET /api/keuangan/berkas/b1": () => Response.json(tagihan) });
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    const daftar = await screen.findByRole("list", { name: "Tagihan berkas" });
    expect(within(daftar).getByText(/Asuransi · Rp 500\.000/)).toBeInTheDocument();
    expect(within(daftar).getByText("Belum lunas")).toBeInTheDocument();
  });

  it("Dosen tidak meminta data keuangan", async () => {
    const panggilan = dasar(DOSEN, detailPenilaian());
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await screen.findByText("Semester 1");
    expect(panggilan.some((p) => p.path.startsWith("/api/keuangan"))).toBe(false);
  });

  it("tidak melanggar aksesibilitas", async () => {
    dasar(DOSEN, detailPenilaian({ komponen: [komponen({ boleh_diisi: true })] }));
    const { container } = tampilRute(rute, "/modul/asesmen/berkas/b1");
    await screen.findByLabelText("Skor Nilai Dosen");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Halaman berkas: rekognisi dan koreksi", () => {
  const dasar = (saya: object, rekognisi: object, tambahan: PetaServer = {}) =>
    pasang(saya, {
      "GET /api/asesmen/berkas/b1/penilaian": () => Response.json(detailPenilaian({ status: "terposting", nilai_semester: 84, nilai_huruf: "A-" }, { status: "terposting", nilai_semester: 76 })),
      "GET /api/asesmen/berkas/b1/rekognisi": () => Response.json(rekognisi),
      "GET /api/keuangan/berkas/b1": () => Response.json({ status: { lunas: true, belum_lunas: 0, belum_terbit: 0 }, tagihan: [] }),
      ...tambahan,
    });

  it("menampilkan syarat dengan ikon dan teks, dan keterangan cara memperbaiki yang belum terpenuhi", async () => {
    dasar(
      BAA,
      detailRekognisi({
        siap: false,
        syarat: [
          syarat("penilaian_ditetapkan", true, "Nilai semester 1 dan 2 sudah ditetapkan Kaprodi."),
          syarat("lunas", false, "Administrasi keuangan belum lunas (1 tagihan belum lunas, 0 belum diterbitkan). Hubungi Biro Keuangan."),
          syarat("sks_40", true, "Konversi 40 SKS pada Learning Agreement lengkap."),
        ],
      }),
    );
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    const daftar = await screen.findByRole("list", { name: "Syarat rekognisi" });
    expect(within(daftar).getAllByLabelText("Terpenuhi")).toHaveLength(2);
    expect(within(daftar).getByLabelText("Belum terpenuhi")).toBeInTheDocument();
    expect(within(daftar).getByText(/Hubungi Biro Keuangan/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Posting ke SIAKAD" })).not.toBeInTheDocument();
  });

  it("BAA memposting hanya bila server mengizinkan; galat SIAKAD tampil dengan petunjuk", async () => {
    const panggilan = dasar(BAA, detailRekognisi({ boleh_posting: true }), {
      "POST /api/asesmen/berkas/b1/rekognisi/posting": () =>
        Response.json({ kode: "layanan_luar_gagal", pesan: "Pengiriman ke SIAKAD gagal, jadi tidak ada yang berubah. Minta Biro IT memeriksa folder ekspor SIAKAD." }, { status: 503 }),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await user.click(await screen.findByRole("button", { name: "Posting ke SIAKAD" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Posting" }));
    expect(await within(dialog).findByText(/Minta Biro IT memeriksa folder ekspor SIAKAD/)).toBeInTheDocument();
    expect(panggilan.filter((p) => p.metode === "POST")).toHaveLength(1);
    expect(panggilan.find((p) => p.metode === "POST")!.body).toBeUndefined();
  });

  it("menampilkan hasil posting dan versi koreksi", async () => {
    dasar(
      MAHASISWA,
      detailRekognisi({
        status_berkas: "direkognisi",
        rekognisi: [{ kode_mk: "MK01", nama_mk: "Magang Industri", sks: 40, nilai_huruf: "A", nilai_angka: 88, versi: 2, diposting_pada: "2026-11-19T03:00:00Z", referensi_siakad: "x.csv" }],
        sks_direkognisi: 40,
      }),
    );
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    expect(await screen.findByText(/Terposting ke SIAKAD: 40 SKS, nilai A \(versi 2, hasil Koreksi Nilai\)/)).toBeInTheDocument();
    expect(screen.queryByText("Koreksi Nilai")).not.toBeInTheDocument();
  });

  it("Kaprodi mengajukan koreksi: hanya semester, komponen, skor, dan alasan yang dikirim", async () => {
    const panggilan = dasar(KAPRODI, detailRekognisi({ status_berkas: "direkognisi" }), {
      "POST /api/asesmen/berkas/b1/koreksi": () => Response.json(koreksi(), { status: 201 }),
      "GET /api/asesmen/koreksi/kr1": () => Response.json(koreksi()),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await user.click(await screen.findByRole("button", { name: "Ajukan Koreksi Nilai" }));
    const dialog = await screen.findByRole("dialog");
    // Validasi sisi klien: tanpa alasan tidak ada panggilan.
    await user.click(within(dialog).getByRole("button", { name: "Ajukan koreksi" }));
    expect(await within(dialog).findByText(/Tulis alasan koreksi/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
    await user.type(within(dialog).getByLabelText("Alasan koreksi"), "Skor dosen salah input");
    await user.selectOptions(within(dialog).getByLabelText("Komponen 1"), "1|Nilai Dosen");
    await user.type(within(dialog).getByLabelText("Skor yang seharusnya, komponen 1"), "100");
    await user.click(within(dialog).getByRole("button", { name: "Ajukan koreksi" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({
      alasan: "Skor dosen salah input",
      perubahan: [{ semester: 1, komponen: "Nilai Dosen", skor: 100 }],
    });
  });

  it("tombol koreksi tidak tampil sebelum posting, dan tidak untuk Staf", async () => {
    dasar(KAPRODI, detailRekognisi({ status_berkas: "dinilai" }));
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await screen.findByRole("link", { name: "Lihat daftar koreksi" });
    expect(screen.queryByRole("button", { name: "Ajukan Koreksi Nilai" })).not.toBeInTheDocument();
  });

  it("Staf hanya membaca: tanpa tombol posting maupun koreksi", async () => {
    dasar(STAF, detailRekognisi({ status_berkas: "direkognisi" }));
    tampilRute(rute, "/modul/asesmen/berkas/b1");
    await screen.findByRole("link", { name: "Lihat daftar koreksi" });
    expect(screen.queryByRole("button", { name: /Posting|Ajukan Koreksi/ })).not.toBeInTheDocument();
  });
});

describe("Rekognisi (daftar BAA)", () => {
  it("menampilkan yang siap dan yang belum beserta alasannya, dan menyaring dari server", async () => {
    const panggilan = pasang(BAA, {
      "GET /api/asesmen/rekognisi": () =>
        Response.json([
          { berkas_id: "b1", nim: "MHS-1", mahasiswa: "Ani Lestari", status_berkas: "dinilai", siap: true, belum: [] },
          { berkas_id: "b2", nim: "MHS-2", mahasiswa: "Budi", status_berkas: "dinilai", siap: false, belum: ["Administrasi keuangan belum lunas."] },
        ]),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/rekognisi");
    const daftar = await screen.findByRole("list", { name: "Daftar rekognisi" });
    expect(within(daftar).getByRole("link", { name: "Tinjau dan posting" })).toHaveAttribute("href", "/modul/asesmen/berkas/b1");
    expect(within(daftar).getByText("Administrasi keuangan belum lunas.")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Tampilkan"), "terposting");
    await waitFor(() => expect(panggilan.some((p) => p.query === "?tampil=terposting")).toBe(true));
  });

  it("menampilkan empty state", async () => {
    pasang(BAA, { "GET /api/asesmen/rekognisi": () => Response.json([]) });
    tampilRute(rute, "/modul/asesmen/rekognisi");
    await screen.findByText("Tidak ada berkas menunggu posting");
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(BAA, { "GET /api/asesmen/rekognisi": () => Response.json([{ berkas_id: "b1", nim: "MHS-1", mahasiswa: "Ani", status_berkas: "dinilai", siap: true, belum: [] }]) });
    const { container } = tampilRute(rute, "/modul/asesmen/rekognisi");
    await screen.findByRole("list", { name: "Daftar rekognisi" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Koreksi Nilai", () => {
  it("daftar menyaring dari server dan menautkan ke detail", async () => {
    const panggilan = pasang(BAA, {
      "GET /api/asesmen/koreksi": () => Response.json([{ id: "kr1", berkas_id: "b1", nim: "MHS-1", mahasiswa: "Ani Lestari", status: "diajukan", alasan: "Skor dosen salah input", diajukan_pada: "2026-11-18T03:00:00Z" }]),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/koreksi");
    const daftar = await screen.findByRole("list", { name: "Daftar Koreksi Nilai" });
    expect(within(daftar).getByText("Menunggu keputusan BAA")).toBeInTheDocument();
    expect(within(daftar).getByRole("link", { name: "Buka koreksi" })).toHaveAttribute("href", "/modul/asesmen/koreksi/kr1");
    expect(panggilan.some((p) => p.query === "?status=diajukan")).toBe(true);
    await user.selectOptions(screen.getByLabelText("Tampilkan"), "ditolak");
    await waitFor(() => expect(panggilan.some((p) => p.query === "?status=ditolak")).toBe(true));
  });

  it("detail menampilkan skor lama dan baru serta dampak; BAA menyetujui hanya dengan aksi", async () => {
    const panggilan = pasang(BAA, {
      "GET /api/asesmen/koreksi/kr1": () => Response.json(koreksi({ aksi_tersedia: ["setujui", "tolak"] })),
      "POST /api/asesmen/koreksi/kr1/aksi": () => Response.json(koreksi({ status: "disetujui" })),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/koreksi/kr1");
    expect(await screen.findByText(/Semester 1 · Nilai Dosen: 70 menjadi/)).toBeInTheDocument();
    expect(screen.getByText(/Nilai akhir: 80 \(A-\) menjadi/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Setujui dan posting ulang" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Setujui dan posting ulang" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "setujui", catatan: null });
  });

  it("penolakan wajib catatan", async () => {
    const panggilan = pasang(BAA, {
      "GET /api/asesmen/koreksi/kr1": () => Response.json(koreksi({ aksi_tersedia: ["setujui", "tolak"] })),
      "POST /api/asesmen/koreksi/kr1/aksi": () => Response.json(koreksi({ status: "ditolak" })),
    });
    const user = userEvent.setup();
    tampilRute(rute, "/modul/asesmen/koreksi/kr1");
    await user.click(await screen.findByRole("button", { name: "Tolak" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Tolak koreksi" }));
    expect(await within(dialog).findByText("Tulis catatan penolakan.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);
    await user.type(within(dialog).getByLabelText("Catatan penolakan"), "Bukti belum ada");
    await user.click(within(dialog).getByRole("button", { name: "Tolak koreksi" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "tolak", catatan: "Bukti belum ada" });
  });

  it("pengaju tidak melihat tombol putusan karena server tidak menyediakannya", async () => {
    pasang(KAPRODI, { "GET /api/asesmen/koreksi/kr1": () => Response.json(koreksi()) });
    tampilRute(rute, "/modul/asesmen/koreksi/kr1");
    await screen.findByText("Alasan:", { exact: false });
    expect(screen.queryByRole("button", { name: /Setujui|Tolak/ })).not.toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(BAA, { "GET /api/asesmen/koreksi/kr1": () => Response.json(koreksi({ aksi_tersedia: ["setujui", "tolak"] })) });
    const { container } = tampilRute(rute, "/modul/asesmen/koreksi/kr1");
    await screen.findByRole("button", { name: "Setujui dan posting ulang" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
