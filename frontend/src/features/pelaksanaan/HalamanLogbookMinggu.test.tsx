import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type Panggilan } from "../../test-utils";
import { HalamanLogbookMinggu } from "./HalamanLogbookMinggu";

const MHS = { ...SAYA_STAF, nama: "Ani Lestari", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas", "pelaksanaan"] };
const PENDAFTARAN = { berkas_id: "b1", mahasiswa: {}, program_tersedia: [] };
const MINGGU = "2026-11-09";
const PATH_DETAIL = `/api/pelaksanaan/berkas/b1/logbook/${MINGGU}`;

function detail(ubah: Record<string, unknown> = {}) {
  return {
    berkas_id: "b1",
    logbook_id: "l1",
    minggu_mulai: MINGGU,
    minggu_selesai: "2026-11-15",
    nomor: 5,
    status: "draf",
    status_label: "Draf",
    tenggat: "2026-11-16T16:59:59Z",
    terlambat: false,
    versi: 1,
    kegiatan: [{ tanggal: "2026-11-11", uraian: "Membersihkan data penjualan" }],
    cpl_id: [] as string[],
    kendala: "",
    refleksi: "",
    bukti: [] as unknown[],
    jam: null,
    jam_tersedia: false,
    pilihan_cpl: [
      { id: "c1", kode: "CPL-1", deskripsi: "Analisis data" },
      { id: "c2", kode: "CPL-2", deskripsi: "Pemrograman" },
    ],
    boleh_diisi: true,
    boleh_diajukan: true,
    boleh_konfirmasi: false,
    boleh_validasi: false,
    boleh_kembalikan: false,
    alasan_kembali: null,
    dikembalikan_oleh: null,
    dikembalikan_pada: null,
    ...ubah,
  };
}

type Tangani = Record<string, (req: Request, body: unknown) => Response | Promise<Response>>;

function pasang(awal: ReturnType<typeof detail>, ekstra: Tangani = {}) {
  const keadaan = { detail: awal };
  const panggilan = pasangServer({
    "GET /api/saya": () => Response.json(MHS),
    "GET /api/pendaftaran/saya": () => Response.json(PENDAFTARAN),
    [`GET ${PATH_DETAIL}`]: () => Response.json(keadaan.detail),
    ...ekstra,
  });
  return { keadaan, panggilan };
}

const tampil = () =>
  tampilRute(
    [
      { path: "/modul/pelaksanaan", element: <p>Daftar pelaksanaan</p> },
      { path: "/modul/pelaksanaan/logbook/:minggu", element: <HalamanLogbookMinggu /> },
    ],
    `/modul/pelaksanaan/logbook/${MINGGU}`,
  );

const kunciDraf = `pelaksanaan:draf:b1:${MINGGU}`;
const ubahan = (p: Panggilan[], metode: string) => p.filter((x) => x.metode === metode);

beforeEach(() => window.localStorage.clear());
afterEach(() => {
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

describe("Logbook satu minggu (mahasiswa)", () => {
  it("jam hadir dari presensi tervalidasi ditampilkan dengan desimal koma dan tetap tanpa isian jam manual", async () => {
    pasang(detail({ jam: 11.5, jam_tersedia: true }));
    tampil();
    expect(await screen.findByText(/Jam hadir tervalidasi minggu ini: 11,5 jam/)).toBeInTheDocument();
    expect(screen.queryByText(/Jam kegiatan: belum tersedia/)).not.toBeInTheDocument();
    expect(screen.queryByLabelText(/^Jam/)).not.toBeInTheDocument();
  });

  it("menampilkan tujuh hari, CPL, catatan jam otomatis, dan aksi draf", async () => {
    pasang(detail());
    tampil();
    expect(await screen.findByRole("heading", { name: "Logbook minggu ke-5" })).toBeInTheDocument();
    for (const hari of ["Senin, 9 Nov 2026", "Rabu, 11 Nov 2026", "Minggu, 15 Nov 2026"]) {
      expect(screen.getByLabelText(new RegExp(hari))).toBeInTheDocument();
    }
    expect(screen.getByLabelText(/Rabu, 11 Nov 2026/)).toHaveValue("Membersihkan data penjualan");
    expect(screen.getByRole("checkbox", { name: /CPL-1/ })).toBeInTheDocument();
    expect(screen.getByText(/Jam kegiatan: belum tersedia/)).toBeInTheDocument();
    expect(screen.getByText("Draf")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Simpan draf" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ajukan ke Mentor" })).toBeInTheDocument();
    // Tidak ada isian jam manual.
    expect(screen.queryByLabelText(/^Jam/)).not.toBeInTheDocument();
  });

  it("menyimpan draf dengan versi dan hanya hari yang terisi, lalu menghapus draf perangkat", async () => {
    const { keadaan, panggilan } = pasang(detail(), {
      [`PUT ${PATH_DETAIL}`]: () => Response.json((keadaan.detail = detail({ versi: 2, refleksi: "Belajar SQL" }))),
    });
    const user = userEvent.setup();
    tampil();
    const refleksi = await screen.findByLabelText("Refleksi");
    await user.type(refleksi, "Belajar SQL");
    expect(window.localStorage.getItem(kunciDraf)).toContain("Belajar SQL"); // tersimpan di perangkat sambil mengetik
    await user.click(screen.getByRole("button", { name: "Simpan draf ke server" }));
    await screen.findByText("Draf tersimpan");
    const put = ubahan(panggilan, "PUT")[0]!;
    expect(put.body).toEqual({
      versi: 1,
      kegiatan: [{ tanggal: "2026-11-11", uraian: "Membersihkan data penjualan" }],
      cpl_id: [],
      kendala: "",
      refleksi: "Belajar SQL",
    });
    expect(window.localStorage.getItem(kunciDraf)).toBeNull();
  });

  it("mengajukan lewat dialog: menyimpan dulu bila ada perubahan, lalu mengirim aksi ajukan", async () => {
    const { keadaan, panggilan } = pasang(detail(), {
      [`PUT ${PATH_DETAIL}`]: () => Response.json((keadaan.detail = detail({ versi: 2, cpl_id: ["c1"], refleksi: "Belajar" }))),
      "POST /api/pelaksanaan/logbook/l1/aksi": () => Response.json((keadaan.detail = detail({ status: "diajukan", status_label: "Menunggu Mentor", boleh_diisi: false, boleh_diajukan: false, versi: 3 }))),
    });
    const user = userEvent.setup();
    tampil();
    await user.click(await screen.findByRole("checkbox", { name: /CPL-1/ }));
    await user.type(screen.getByLabelText("Refleksi"), "Belajar");
    await user.click(screen.getByRole("button", { name: "Ajukan ke Mentor" }));
    const dialog = await screen.findByRole("dialog", { name: "Ajukan logbook ke Mentor?" });
    await user.click(within(dialog).getByRole("button", { name: "Ajukan" }));
    await screen.findByText("Logbook diajukan");
    const urutan = panggilan.filter((p) => p.metode !== "GET").map((p) => `${p.metode} ${p.path}`);
    expect(urutan).toEqual([`PUT ${PATH_DETAIL}`, "POST /api/pelaksanaan/logbook/l1/aksi"]);
    // Frontend hanya mengirim aksi, tidak pernah status.
    expect(ubahan(panggilan, "POST")[0]!.body).toEqual({ aksi: "ajukan" });
    // Setelah diajukan isian terkunci dan tombol ajukan hilang.
    await waitFor(() => expect(screen.queryByRole("button", { name: "Ajukan ke Mentor" })).not.toBeInTheDocument());
    expect(screen.getByLabelText("Refleksi")).toHaveAttribute("readonly");
    expect(screen.getByText(/Logbook ini menunggu konfirmasi Mentor Mitra/)).toBeInTheDocument();
  });

  it("menampilkan syarat yang kurang dari server di dalam dialog ajukan", async () => {
    pasang(detail(), {
      "POST /api/pelaksanaan/logbook/l1/aksi": () =>
        Response.json(
          { kode: "prasyarat_belum_terpenuhi", pesan: "Syarat belum terpenuhi: minimal satu CPL yang dilatih; refleksi. Lengkapi syarat tersebut lalu ajukan kembali." },
          { status: 422 },
        ),
    });
    const user = userEvent.setup();
    tampil();
    await user.click(await screen.findByRole("button", { name: "Ajukan ke Mentor" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Ajukan" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("minimal satu CPL yang dilatih; refleksi");
  });

  it.each([
    ["diajukan", "Menunggu Mentor", /menunggu konfirmasi Mentor Mitra/i],
    ["dikonfirmasi_mentor", "Menunggu Dosen", /menunggu validasi Dosen Pembimbing/i],
    ["divalidasi_pembimbing", "Divalidasi", /sudah divalidasi Dosen Pembimbing dan terkunci/i],
  ])("status %s membuat form hanya-baca dengan penjelasan", async (status, label, penjelasan) => {
    pasang(detail({ status, status_label: label, boleh_diisi: false, boleh_diajukan: false, refleksi: "Sudah ditulis" }));
    tampil();
    expect(await screen.findByLabelText("Refleksi")).toHaveAttribute("readonly");
    expect(screen.getByLabelText("Refleksi")).toHaveValue("Sudah ditulis");
    expect(screen.getByText(penjelasan)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Ajukan ke Mentor|Simpan draf/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Unggah bukti" })).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: /CPL-1/ })).toBeDisabled();
  });

  it("menampilkan alasan pengembalian dan mengizinkan revisi", async () => {
    pasang(
      detail({
        alasan_kembali: "Uraian hari Rabu terlalu singkat",
        dikembalikan_oleh: "mentor_mitra",
        dikembalikan_pada: "2026-11-17T03:00:00Z",
      }),
    );
    tampil();
    const kartu = await screen.findByRole("region", { name: "Alasan pengembalian" });
    expect(within(kartu).getByText("Dikembalikan oleh Mentor Mitra")).toBeInTheDocument();
    expect(within(kartu).getByText("Uraian hari Rabu terlalu singkat")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ajukan ke Mentor" })).toBeInTheDocument();
  });

  it("minggu di luar masa penempatan tidak bisa diisi dan dijelaskan", async () => {
    pasang(detail({ status: "belum_diisi", status_label: "Belum diisi", logbook_id: null, versi: null, boleh_diisi: false, boleh_diajukan: false, kegiatan: [] }));
    tampil();
    expect(await screen.findByText(/tidak bisa diisi sekarang/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Simpan draf" })).not.toBeInTheDocument();
  });
});

describe("Draf offline dan konflik", () => {
  it("memulihkan draf perangkat yang belum tersimpan dan mengirimnya dengan versi dasar", async () => {
    window.localStorage.setItem(
      kunciDraf,
      JSON.stringify({ versiDasar: 1, kegiatan: { "2026-11-10": "Rapat mingguan" }, cplId: ["c2"], kendala: "", refleksi: "Ditulis saat luring" }),
    );
    const { keadaan, panggilan } = pasang(detail(), {
      [`PUT ${PATH_DETAIL}`]: () => Response.json((keadaan.detail = detail({ versi: 2 }))),
    });
    const user = userEvent.setup();
    tampil();
    expect(await screen.findByText(/Draf di perangkat ini belum tersimpan ke server/)).toBeInTheDocument();
    expect(screen.getByLabelText("Refleksi")).toHaveValue("Ditulis saat luring");
    expect(screen.getByLabelText(/Selasa, 10 Nov 2026/)).toHaveValue("Rapat mingguan");
    expect(screen.getByRole("checkbox", { name: /CPL-2/ })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Simpan draf ke server" }));
    await screen.findByText("Draf tersimpan");
    const put = ubahan(panggilan, "PUT")[0]!;
    expect(put.body).toMatchObject({ versi: 1, refleksi: "Ditulis saat luring", cpl_id: ["c2"] });
    expect(window.localStorage.getItem(kunciDraf)).toBeNull();
  });

  it("gagal menyimpan karena luring: draf tetap di perangkat dan pesan menjelaskan", async () => {
    pasang(detail(), {
      [`PUT ${PATH_DETAIL}`]: () => {
        throw new TypeError("Failed to fetch");
      },
    });
    const user = userEvent.setup();
    tampil();
    await user.type(await screen.findByLabelText("Refleksi"), "Catatan");
    await user.click(screen.getByRole("button", { name: "Simpan draf ke server" }));
    expect(await screen.findByText(/Tidak ada koneksi ke server/)).toBeInTheDocument();
    expect(window.localStorage.getItem(kunciDraf)).toContain("Catatan");
  });

  it("konflik versi: memberi dua pilihan; 'Pakai isian server' membuang draf perangkat", async () => {
    window.localStorage.setItem(
      kunciDraf,
      JSON.stringify({ versiDasar: 1, kegiatan: {}, cplId: [], kendala: "", refleksi: "Draf lama saya" }),
    );
    pasang(detail({ versi: 3, refleksi: "Isian dari perangkat lain" }));
    const user = userEvent.setup();
    tampil();
    const peringatan = await screen.findByRole("alert", { name: "Isian berubah di server" });
    expect(within(peringatan).getByRole("button", { name: "Timpa dengan draf saya" })).toBeInTheDocument();
    // Selagi konflik, simpan dan ajukan dinonaktifkan.
    expect(screen.getByRole("button", { name: "Ajukan ke Mentor" })).toBeDisabled();
    await user.click(within(peringatan).getByRole("button", { name: "Pakai isian server" }));
    await waitFor(() => expect(screen.getByLabelText("Refleksi")).toHaveValue("Isian dari perangkat lain"));
    expect(window.localStorage.getItem(kunciDraf)).toBeNull();
    expect(screen.queryByRole("alert", { name: "Isian berubah di server" })).not.toBeInTheDocument();
  });

  it("konflik versi: 'Timpa dengan draf saya' memuat ulang lalu menyimpan dengan versi server terbaru", async () => {
    window.localStorage.setItem(
      kunciDraf,
      JSON.stringify({ versiDasar: 1, kegiatan: {}, cplId: [], kendala: "", refleksi: "Draf saya yang dipakai" }),
    );
    const { keadaan, panggilan } = pasang(detail({ versi: 3 }), {
      [`PUT ${PATH_DETAIL}`]: () => Response.json((keadaan.detail = detail({ versi: 4, refleksi: "Draf saya yang dipakai" }))),
    });
    const user = userEvent.setup();
    tampil();
    await user.click(await screen.findByRole("button", { name: "Timpa dengan draf saya" }));
    await screen.findByText("Draf tersimpan");
    expect(ubahan(panggilan, "PUT")[0]!.body).toMatchObject({ versi: 3, refleksi: "Draf saya yang dipakai" });
  });

  it("tetap berfungsi bila penyimpanan perangkat diblokir", async () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("diblokir");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("diblokir");
    });
    pasang(detail());
    const user = userEvent.setup();
    tampil();
    await user.type(await screen.findByLabelText("Refleksi"), "Aman");
    expect(screen.getByLabelText("Refleksi")).toHaveValue("Aman");
    vi.restoreAllMocks();
  });
});

describe("Bukti kegiatan", () => {
  it("menyimpan draf lebih dulu lalu mengunggah isi mentah; tolak berkas lebih dari 5 MB di klien", async () => {
    const { keadaan, panggilan } = pasang(detail({ logbook_id: null, versi: null, status: "belum_diisi", status_label: "Belum diisi", kegiatan: [] }), {
      [`PUT ${PATH_DETAIL}`]: () => Response.json((keadaan.detail = detail({ versi: 1 }))),
      "POST /api/pelaksanaan/logbook/l1/bukti": () => Response.json({ id: "bk1", nama_asli: "foto.png", jenis_isi: "image/png", ukuran_byte: 12 }, { status: 201 }),
    });
    const user = userEvent.setup();
    tampil();
    const input = await screen.findByLabelText("Pilih berkas bukti");
    await user.upload(input, new File([new Uint8Array(6 * 1024 * 1024)], "besar.png", { type: "image/png" }));
    expect(await screen.findByText(/lebih dari 5 MB/)).toBeInTheDocument();
    expect(ubahan(panggilan, "POST")).toHaveLength(0);

    await user.upload(input, new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], "foto.png", { type: "image/png" }));
    await screen.findByText("Bukti diunggah");
    const urutan = panggilan.filter((p) => p.metode !== "GET").map((p) => `${p.metode} ${p.path}`);
    expect(urutan).toEqual([`PUT ${PATH_DETAIL}`, "POST /api/pelaksanaan/logbook/l1/bukti"]);
    expect(ubahan(panggilan, "POST")[0]!.query).toContain("nama=foto.png");
  });

  it("menampilkan bukti dengan unduh dan hapus", async () => {
    const { panggilan } = pasang(detail({ bukti: [{ id: "bk1", nama_asli: "foto kerja.png", jenis_isi: "image/png", ukuran_byte: 2048 }] }), {
      "DELETE /api/pelaksanaan/bukti/bk1": () => new Response(null, { status: 204 }),
    });
    const user = userEvent.setup();
    tampil();
    expect(await screen.findByText("foto kerja.png")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Unduh foto kerja.png" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Hapus foto kerja.png" }));
    await waitFor(() => expect(ubahan(panggilan, "DELETE")).toHaveLength(1));
  });
});

describe("Aksesibilitas", () => {
  it("form logbook tidak punya pelanggaran axe", async () => {
    pasang(detail());
    const { container } = tampil();
    await screen.findByRole("heading", { name: "Logbook minggu ke-5" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
