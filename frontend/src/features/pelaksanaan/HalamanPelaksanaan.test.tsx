import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanPelaksanaan } from "./HalamanPelaksanaan";

const MHS = { ...SAYA_STAF, nama: "Ani Lestari", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas", "pelaksanaan"] };
const BIRO = { ...SAYA_STAF, menu: ["berkas", "pelaksanaan"] };

function minggu(ubah: Record<string, unknown> = {}) {
  return {
    minggu_mulai: "2026-11-09",
    minggu_selesai: "2026-11-15",
    nomor: 5,
    logbook_id: null,
    status: "belum_diisi",
    status_label: "Belum diisi",
    tenggat: "2026-11-16T16:59:59Z",
    terlambat: false,
    jumlah_hari_terisi: 0,
    bisa_diisi: true,
    ...ubah,
  };
}

function daftarLogbook(mingguan: object[], ubah: Record<string, unknown> = {}) {
  return { berkas_id: "b1", boleh_mengisi: true, penempatan_mulai: "2026-10-05", penempatan_selesai: null, minggu: mingguan, ...ubah };
}

function slot(ubah: Record<string, unknown> = {}) {
  return {
    jenis: "Laporan Progres",
    nomor: 1,
    periode_mulai: "2026-10-05",
    periode_selesai: "2026-10-18",
    laporan_id: null,
    status: "belum_diunggah",
    status_label: "Belum diunggah",
    tenggat: "2026-10-26T16:59:59Z",
    terlambat: false,
    dokumen: null,
    alasan_kembali: null,
    dikembalikan_oleh: null,
    boleh_unggah: true,
    boleh_periksa: false,
    boleh_terima: false,
    boleh_kembalikan: false,
    ...ubah,
  };
}

function pasang(saya: object, ekstra: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/pendaftaran/saya": () => Response.json({ berkas_id: "b1", mahasiswa: {}, program_tersedia: [] }),
    ...ekstra,
  });
}

const tampil = () =>
  tampilRute(
    [
      { path: "/modul/berkas", element: <p>Berkas saya</p> },
      { path: "/modul/pelaksanaan", element: <HalamanPelaksanaan /> },
      { path: "/modul/pelaksanaan/logbook/:minggu", element: <p>Form logbook</p> },
    ],
    "/modul/pelaksanaan",
  );

afterEach(() => vi.unstubAllGlobals());

describe("Pelaksanaan: tab Logbook", () => {
  it("menampilkan kartu minggu dengan badge status, penanda terlambat, dan satu aksi utama per kartu", async () => {
    pasang(MHS, {
      "GET /api/pelaksanaan/berkas/b1/logbook": () =>
        Response.json(
          daftarLogbook([
            minggu({ minggu_mulai: "2026-11-09", nomor: 5 }),
            minggu({ minggu_mulai: "2026-11-02", minggu_selesai: "2026-11-08", nomor: 4, status: "draf", status_label: "Draf", logbook_id: "l4", jumlah_hari_terisi: 2, terlambat: true }),
            minggu({ minggu_mulai: "2026-10-26", minggu_selesai: "2026-11-01", nomor: 3, status: "diajukan", status_label: "Menunggu Mentor", logbook_id: "l3", bisa_diisi: false, jumlah_hari_terisi: 5 }),
            minggu({ minggu_mulai: "2026-10-19", minggu_selesai: "2026-10-25", nomor: 2, status: "divalidasi_pembimbing", status_label: "Divalidasi", logbook_id: "l2", bisa_diisi: false, jumlah_hari_terisi: 5 }),
          ]),
        ),
    });
    tampil();
    // Tiap 4 minggu menjadi satu folder bulan: minggu 5 di Bulan 2, minggu 2 sampai 4 di Bulan 1.
    const folder = await screen.findByRole("list", { name: "Folder bulan logbook" });
    const bulan = Array.from(folder.querySelectorAll(":scope > li")) as HTMLElement[];
    expect(bulan).toHaveLength(2);
    expect(within(bulan[0]!).getByText("Bulan 2")).toBeInTheDocument();
    expect(within(bulan[1]!).getByText("Bulan 1")).toBeInTheDocument();
    expect(within(bulan[1]!).getByText(/Minggu 2–4 · 1 dari 3 divalidasi/)).toBeInTheDocument();
    expect(bulan[0]!.querySelector("details")).toHaveAttribute("open"); // bulan terbaru terbuka
    expect(bulan[1]!.querySelector("details")).not.toHaveAttribute("open");

    const baru2 = within(within(bulan[0]!).getByRole("list", { name: "Minggu logbook bulan 2" })).getAllByRole("listitem");
    expect(within(baru2[0]!).getByText("Belum diisi")).toBeInTheDocument();
    expect(within(baru2[0]!).getByRole("link", { name: "Isi logbook minggu ke-5" })).toHaveAttribute("href", "/modul/pelaksanaan/logbook/2026-11-09");
    const lama = within(bulan[1]!).getAllByRole("listitem", { hidden: true }).filter((li) => li.closest("ul")?.getAttribute("aria-label") === "Minggu logbook bulan 1");
    expect(lama).toHaveLength(3);
    expect(within(lama[0]!).getByText("Draf")).toBeInTheDocument();
    expect(within(lama[0]!).getByText("Terlambat")).toBeInTheDocument(); // penanda, tetap bisa dilanjutkan
    expect(within(lama[0]!).getByRole("link", { name: "Lanjutkan minggu ke-4", hidden: true })).toBeInTheDocument();
    expect(within(lama[1]!).getByText("Menunggu Mentor")).toBeInTheDocument();
    expect(within(lama[1]!).getByRole("link", { name: "Lihat minggu ke-3", hidden: true })).toBeInTheDocument();
    expect(within(lama[2]!).getByText("Divalidasi")).toBeInTheDocument();
    expect(within(lama[2]!).queryByText("Terlambat")).not.toBeInTheDocument();
    expect(screen.getByText(/Senin pukul 23\.59 WIB/)).toBeInTheDocument();
  });

  it("menjelaskan keadaan tanpa penempatan dan menunjuk Berkas Saya", async () => {
    pasang(MHS, { "GET /api/pelaksanaan/berkas/b1/logbook": () => Response.json(daftarLogbook([], { boleh_mengisi: false, penempatan_mulai: null })) });
    tampil();
    expect(await screen.findByText("Logbook dibuka saat pelaksanaan dimulai")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Buka Berkas Saya" })).toHaveAttribute("href", "/modul/berkas");
  });

  it("menjelaskan keadaan sudah ada penempatan tetapi belum ada minggu", async () => {
    pasang(MHS, { "GET /api/pelaksanaan/berkas/b1/logbook": () => Response.json(daftarLogbook([])) });
    tampil();
    expect(await screen.findByText("Belum ada minggu yang bisa diisi")).toBeInTheDocument();
  });

  it("mahasiswa tanpa berkas diarahkan ke Berkas Saya", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(MHS),
      "GET /api/pendaftaran/saya": () => Response.json({ berkas_id: null, mahasiswa: {}, program_tersedia: [] }),
    });
    tampil();
    expect(await screen.findByText("Anda belum punya berkas")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Buka Berkas Saya" })).toBeInTheDocument();
  });

  it("Biro memantau daftar mahasiswa, bukan form mahasiswa", async () => {
    pasang(BIRO, { "GET /api/berkas": () => Response.json({ berkas: [], total: 0, halaman: 1, ukuran: 20 }) });
    tampil();
    expect(await screen.findByText("Belum ada mahasiswa yang sedang pelaksanaan")).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Logbook" })).not.toBeInTheDocument();
  });

  it("peran tanpa menu Pelaksanaan diberi tahu tidak punya akses", async () => {
    pasang({ ...SAYA_STAF, peran: [{ peran: "biro_keuangan", cakupan: { jenis: "global" } }], menu: ["keuangan"] });
    tampil();
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
  });

  it("tidak punya pelanggaran axe", async () => {
    pasang(MHS, { "GET /api/pelaksanaan/berkas/b1/logbook": () => Response.json(daftarLogbook([minggu()])) });
    const { container } = tampil();
    await screen.findByRole("list", { name: "Folder bulan logbook" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});

describe("Pelaksanaan: tab Laporan", () => {
  const buka = async (daftar: object[], ekstra: PetaServer = {}) => {
    const panggilan = pasang(MHS, {
      "GET /api/pelaksanaan/berkas/b1/logbook": () => Response.json(daftarLogbook([])),
      "GET /api/pelaksanaan/berkas/b1/laporan": () => Response.json({ berkas_id: "b1", slot: daftar }),
      ...ekstra,
    });
    const user = userEvent.setup();
    tampil();
    await user.click(await screen.findByRole("tab", { name: "Laporan" }));
    return { user, panggilan };
  };

  it("menampilkan slot dari Aturan Skema dengan status, tenggat, dan dokumen", async () => {
    await buka([
      slot({ nomor: 2, periode_mulai: "2026-10-19", periode_selesai: "2026-11-01", terlambat: false }),
      slot({
        nomor: 1,
        status: "diterima_pembimbing",
        status_label: "Diterima",
        laporan_id: "r1",
        boleh_unggah: false,
        dokumen: { versi: 2, nama_asli: "progres-1.pdf", jenis_isi: "application/pdf", ukuran_byte: 20480 },
      }),
      slot({ jenis: "Laporan Akhir", nomor: 1, periode_selesai: null, terlambat: true, tenggat: null }),
    ]);
    const daftar = await screen.findByRole("list", { name: "Laporan berkala" });
    const kartu = within(daftar).getAllByRole("listitem");
    expect(kartu).toHaveLength(3);
    expect(within(kartu[0]!).getByRole("heading", { name: "Laporan Progres #2" })).toBeInTheDocument();
    expect(within(kartu[0]!).getByRole("button", { name: "Unggah Laporan Progres nomor 2" })).toBeInTheDocument();
    expect(within(kartu[1]!).getByText("Diterima")).toBeInTheDocument();
    expect(within(kartu[1]!).getByText(/progres-1\.pdf/)).toBeInTheDocument();
    expect(within(kartu[1]!).getByText(/versi 2/)).toBeInTheDocument();
    expect(within(kartu[1]!).queryByRole("button", { name: /Unggah/ })).not.toBeInTheDocument();
    expect(within(kartu[1]!).getByRole("button", { name: "Unduh Laporan Progres nomor 1" })).toBeInTheDocument();
    expect(within(kartu[2]!).getByText("Terlambat")).toBeInTheDocument();
  });

  it("mengunggah laporan sebagai isi mentah dengan jenis dan nomor di query", async () => {
    const { user, panggilan } = await buka([slot()], {
      "POST /api/pelaksanaan/berkas/b1/laporan": () =>
        Response.json(slot({ status: "diunggah", status_label: "Menunggu Mentor", laporan_id: "r1", boleh_unggah: false }), { status: 201 }),
    });
    await user.upload(await screen.findByLabelText("Berkas untuk Laporan Progres nomor 1"), new File([new Uint8Array([37, 80, 68, 70])], "progres.pdf", { type: "application/pdf" }));
    await screen.findByText("Laporan diunggah");
    const post = panggilan.find((p) => p.metode === "POST")!;
    expect(post.path).toBe("/api/pelaksanaan/berkas/b1/laporan");
    expect(decodeURIComponent(post.query)).toContain("jenis=Laporan Progres");
    expect(post.query).toContain("nomor=1");
    expect(post.query).toContain("nama=progres.pdf");
  });

  it("menolak berkas lebih dari 5 MB di klien dan menampilkan galat server (409) apa adanya", async () => {
    const { user, panggilan } = await buka([slot()], {
      "POST /api/pelaksanaan/berkas/b1/laporan": () =>
        Response.json({ kode: "urutan_tidak_sah", pesan: "Laporan ini sudah diunggah dan sedang diperiksa." }, { status: 409 }),
    });
    const input = await screen.findByLabelText("Berkas untuk Laporan Progres nomor 1");
    await user.upload(input, new File([new Uint8Array(6 * 1024 * 1024)], "besar.pdf", { type: "application/pdf" }));
    expect(await screen.findByText(/lebih dari 5 MB/)).toBeInTheDocument();
    expect(panggilan.filter((p) => p.metode === "POST")).toHaveLength(0);
    await user.upload(input, new File([new Uint8Array([37, 80, 68, 70])], "kecil.pdf", { type: "application/pdf" }));
    expect(await screen.findByText("Laporan ini sudah diunggah dan sedang diperiksa.")).toBeInTheDocument();
  });

  it("laporan dikembalikan menampilkan alasan dan tombol unggah ulang", async () => {
    await buka([
      slot({
        status: "dikembalikan",
        status_label: "Dikembalikan",
        laporan_id: "r1",
        alasan_kembali: "Bab 2 belum lengkap",
        dikembalikan_oleh: "mentor_mitra",
        dokumen: { versi: 1, nama_asli: "progres.pdf", jenis_isi: "application/pdf", ukuran_byte: 1024 },
      }),
    ]);
    expect(await screen.findByText(/Bab 2 belum lengkap/)).toBeInTheDocument();
    expect(screen.getByText(/Dikembalikan oleh Mentor Mitra/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Unggah ulang Laporan Progres nomor 1" })).toBeInTheDocument();
  });

  it("unduh memakai tautan bertanda tangan dari server", async () => {
    const assign = vi.fn();
    vi.stubGlobal("location", { ...window.location, assign, origin: window.location.origin });
    const { user } = await buka(
      [slot({ status: "diunggah", status_label: "Menunggu Mentor", laporan_id: "r1", boleh_unggah: false, dokumen: { versi: 1, nama_asli: "a.pdf", jenis_isi: "application/pdf", ukuran_byte: 10 } })],
      { "GET /api/pelaksanaan/laporan/r1/unduh": () => Response.json({ url: "https://toko.test/a.pdf?sig=1", berlaku_detik: 300, nama: "a.pdf" }) },
    );
    await user.click(await screen.findByRole("button", { name: "Unduh Laporan Progres nomor 1" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://toko.test/a.pdf?sig=1"));
  });

  it("tanpa jenis laporan di Aturan Skema menampilkan empty state", async () => {
    await buka([]);
    expect(await screen.findByText("Belum ada laporan yang perlu diunggah")).toBeInTheDocument();
  });
});
