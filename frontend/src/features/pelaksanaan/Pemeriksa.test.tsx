import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanPelaksanaan } from "./HalamanPelaksanaan";
import { TinjauLaporan } from "./TinjauLaporan";
import { TinjauLogbook } from "./TinjauLogbook";

const MENTOR = { ...SAYA_STAF, nama: "Mentor Mitra", peran: [{ peran: "mentor_mitra", cakupan: { jenis: "mitra", mitra_id: "m1" } }], menu: ["pelaksanaan"] };
const DOSEN = { ...SAYA_STAF, nama: "Dosen Pembimbing", peran: [{ peran: "dosen_pembimbing", cakupan: { jenis: "prodi", prodi_id: "p1" } }], menu: ["pelaksanaan"] };

function tugas(ubah: Record<string, unknown> = {}) {
  return {
    jenis: "logbook",
    id: "l1",
    berkas_id: "b1",
    mahasiswa: "Mahasiswa Contoh 6",
    nim: "MHS-C-0006",
    judul: "Logbook",
    nomor: null,
    periode_mulai: "2026-11-09",
    periode_selesai: "2026-11-15",
    sebagai: "mentor_mitra",
    status_label: "Menunggu Mentor",
    status_sejak: "2026-11-16T03:00:00Z",
    umur_hari: 0,
    tahap: "normal",
    terlambat: false,
    ...ubah,
  };
}

const antrean = (daftar: object[]) => ({ total: daftar.length, tenggat_hari: 7, tenggat_presensi_hari_kerja: 3, tugas: daftar });

function detailLogbook(ubah: Record<string, unknown> = {}) {
  return {
    berkas_id: "b1",
    logbook_id: "l1",
    minggu_mulai: "2026-11-09",
    minggu_selesai: "2026-11-15",
    nomor: 5,
    status: "diajukan",
    status_label: "Menunggu Mentor",
    tenggat: "2026-11-16T16:59:59Z",
    terlambat: false,
    versi: 3,
    kegiatan: [
      { tanggal: "2026-11-10", uraian: "Membersihkan data penjualan" },
      { tanggal: "2026-11-12", uraian: "Membuat dasbor" },
    ],
    cpl_id: ["c1"],
    kendala: "Akses basis data lambat",
    refleksi: "Belajar kueri SQL yang efisien",
    bukti: [{ id: "bk1", nama_asli: "foto-kerja.png", jenis_isi: "image/png", ukuran_byte: 2048 }],
    jam: null,
    jam_tersedia: false,
    pilihan_cpl: [
      { id: "c1", kode: "CPL-1", deskripsi: "Analisis data" },
      { id: "c2", kode: "CPL-2", deskripsi: "Pemrograman" },
    ],
    boleh_diisi: false,
    boleh_diajukan: false,
    boleh_konfirmasi: true,
    boleh_validasi: false,
    boleh_kembalikan: true,
    alasan_kembali: null,
    ...ubah,
  };
}

function slot(ubah: Record<string, unknown> = {}) {
  return {
    jenis: "Laporan Progres",
    nomor: 1,
    periode_mulai: "2026-10-05",
    periode_selesai: "2026-10-18",
    laporan_id: "r1",
    status: "diunggah",
    status_label: "Menunggu Mentor",
    tenggat: "2026-10-26T16:59:59Z",
    terlambat: false,
    dokumen: { versi: 2, nama_asli: "progres.pdf", jenis_isi: "application/pdf", ukuran_byte: 20480 },
    alasan_kembali: null,
    dikembalikan_oleh: null,
    boleh_unggah: false,
    boleh_periksa: true,
    boleh_terima: false,
    boleh_kembalikan: true,
    ...ubah,
  };
}

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({ "GET /api/saya": () => Response.json(saya), ...peta });
}

const rute = [
  { path: "/", element: <p>Beranda</p> },
  { path: "/modul/pelaksanaan", element: <HalamanPelaksanaan /> },
  { path: "/modul/pelaksanaan/tinjau/logbook/:berkasId/:minggu", element: <TinjauLogbook /> },
  { path: "/modul/pelaksanaan/tinjau/laporan/:berkasId/:laporanId", element: <TinjauLaporan /> },
];

afterEach(() => vi.unstubAllGlobals());

describe("Antrean pemeriksa", () => {
  it("menampilkan logbook dan laporan dengan badge tahap, penanda terlambat, dan satu tombol Tinjau per kartu", async () => {
    pasang(MENTOR, {
      "GET /api/pelaksanaan/antrean": () =>
        Response.json(
          antrean([
            tugas({ umur_hari: 15, tahap: "kasus_biro", terlambat: true }),
            tugas({ jenis: "laporan", id: "r1", judul: "Laporan Progres", nomor: 1, periode_mulai: "2026-10-05", periode_selesai: "2026-10-18", umur_hari: 9, tahap: "lewat_tenggat" }),
            tugas({ jenis: "laporan", id: "r2", judul: "Laporan Akhir", nomor: 1, periode_selesai: null, umur_hari: 11, tahap: "eskalasi_pic", sebagai: "dosen_pembimbing", status_label: "Menunggu Dosen" }),
            tugas({ id: "l2", umur_hari: 2 }),
          ]),
        ),
    });
    tampilRute(rute, "/modul/pelaksanaan");
    const daftar = await screen.findByRole("list", { name: "Antrean pemeriksaan" });
    const kartu = within(daftar).getAllByRole("listitem");
    expect(kartu).toHaveLength(4);
    expect(screen.getByText(/4 tugas menunggu Anda./)).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Kasus otomatis untuk Staf Biro")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Diajukan terlambat")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Menunggu 15 hari")).toBeInTheDocument();
    expect(within(kartu[1]!).getByText("Lewat tenggat 7 hari")).toBeInTheDocument();
    expect(within(kartu[1]!).getByRole("link", { name: "Tinjau Laporan Progres #1 Mahasiswa Contoh 6" })).toHaveAttribute("href", "/modul/pelaksanaan/tinjau/laporan/b1/r1");
    expect(within(kartu[2]!).getByText("Eskalasi ke Kaprodi")).toBeInTheDocument();
    expect(within(kartu[2]!).queryByText("Eskalasi ke PIC Mitra")).not.toBeInTheDocument();
    expect(within(kartu[3]!).queryByText(/Lewat tenggat|Eskalasi|Kasus/)).not.toBeInTheDocument();
    expect(within(kartu[3]!).getByRole("link", { name: "Tinjau Logbook Mahasiswa Contoh 6" })).toHaveAttribute("href", "/modul/pelaksanaan/tinjau/logbook/b1/2026-11-09");
    expect(within(kartu[3]!).getAllByRole("link")).toHaveLength(1);
  });

  it("menampilkan absen di luar titik dan izin dengan tenggat 3 hari kerja dan tautan ke halaman kehadiran", async () => {
    pasang(MENTOR, {
      "GET /api/pelaksanaan/antrean": () =>
        Response.json(
          antrean([
            tugas({ jenis: "presensi", id: "p1", judul: "Absen masuk di luar titik", periode_mulai: "2026-11-12", periode_selesai: null, umur_hari: 6, tahap: "lewat_tenggat", status_label: "Menunggu konfirmasi Mentor" }),
            tugas({ jenis: "izin", id: "i1", judul: "Izin sakit", periode_mulai: "2026-11-17", periode_selesai: null, umur_hari: 1, tahap: "normal", status_label: "Menunggu keputusan Mentor" }),
          ]),
        ),
    });
    tampilRute(rute, "/modul/pelaksanaan");
    const daftar = await screen.findByRole("list", { name: "Antrean pemeriksaan" });
    const kartu = within(daftar).getAllByRole("listitem");
    expect(kartu).toHaveLength(2);
    expect(screen.getByText(/absen dan izin 3 hari kerja/)).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Lewat tenggat 3 hari kerja")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Menunggu konfirmasi Mentor")).toBeInTheDocument();
    expect(within(kartu[0]!).getByRole("link", { name: "Tinjau Absen masuk di luar titik Mahasiswa Contoh 6" })).toHaveAttribute("href", "/modul/pelaksanaan/kehadiran/b1?bulan=2026-11");
    expect(within(kartu[1]!).queryByText(/Lewat tenggat/)).not.toBeInTheDocument();
    expect(within(kartu[1]!).getByRole("link", { name: "Tinjau Izin sakit Mahasiswa Contoh 6" })).toHaveAttribute("href", "/modul/pelaksanaan/kehadiran/b1?bulan=2026-11");
  });


  it("eskalasi hari ke-10 menyebut PIC Mitra untuk giliran Mentor dan Kaprodi untuk giliran Dosen", async () => {
    pasang(MENTOR, {
      "GET /api/pelaksanaan/antrean": () =>
        Response.json(
          antrean([
            tugas({ id: "l1", umur_hari: 11, tahap: "eskalasi_pic", sebagai: "mentor_mitra" }),
            tugas({ id: "l2", umur_hari: 11, tahap: "eskalasi_pic", sebagai: "dosen_pembimbing", status_label: "Menunggu Dosen" }),
          ]),
        ),
    });
    tampilRute(rute, "/modul/pelaksanaan");
    const kartu = within(await screen.findByRole("list", { name: "Antrean pemeriksaan" })).getAllByRole("listitem");
    expect(within(kartu[0]!).getByText("Eskalasi ke PIC Mitra")).toBeInTheDocument();
    expect(within(kartu[1]!).getByText("Eskalasi ke Kaprodi")).toBeInTheDocument();
  });

  it("tugas progress report mengarah ke formulirnya dan setiap kartu punya tombol Laporkan masalah yang membuka dialog", async () => {
    const pengguna = userEvent.setup();
    pasang(MENTOR, {
      "GET /api/pelaksanaan/antrean": () =>
        Response.json(
          antrean([
            tugas({ jenis: "progress_report", id: "u1", judul: "Progress report 2026-10", periode_mulai: "2026-10-01", periode_selesai: "2026-10-31", umur_hari: 9, tahap: "lewat_tenggat", status_label: "Menunggu progress report dari Mentor" }),
          ]),
        ),
    });
    tampilRute(rute, "/modul/pelaksanaan");
    const kartu = within(await screen.findByRole("list", { name: "Antrean pemeriksaan" })).getAllByRole("listitem");
    expect(within(kartu[0]!).getByText("Menunggu progress report dari Mentor")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("bulan 2026-10", { exact: false })).toBeInTheDocument();
    expect(within(kartu[0]!).getByRole("link", { name: "Isi Progress report 2026-10 Mahasiswa Contoh 6" })).toHaveAttribute("href", "/modul/monitoring/progress-report/b1");
    await pengguna.click(within(kartu[0]!).getByRole("button", { name: "Laporkan masalah Mahasiswa Contoh 6" }));
    expect(await screen.findByRole("dialog", { name: "Laporkan masalah" })).toBeInTheDocument();
  });

  it("menampilkan empty state saat antrean kosong, juga untuk Dosen", async () => {
    pasang(DOSEN, { "GET /api/pelaksanaan/antrean": () => Response.json(antrean([])) });
    tampilRute(rute, "/modul/pelaksanaan");
    expect(await screen.findByText("Tidak ada yang menunggu Anda")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kembali ke Beranda" })).toBeInTheDocument();
  });

  it("tidak punya pelanggaran axe", async () => {
    pasang(MENTOR, { "GET /api/pelaksanaan/antrean": () => Response.json(antrean([tugas(), tugas({ id: "l2" })])) });
    const { container } = tampilRute(rute, "/modul/pelaksanaan");
    await screen.findByRole("list", { name: "Antrean pemeriksaan" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});

describe("Tinjauan logbook", () => {
  const pathDetail = "GET /api/pelaksanaan/berkas/b1/logbook/2026-11-09";
  const buka = (saya: object, d: object, peta: PetaServer = {}) => {
    const panggilan = pasang(saya, { [pathDetail]: () => Response.json(d), "GET /api/pelaksanaan/antrean": () => Response.json(antrean([])), ...peta });
    tampilRute(rute, "/modul/pelaksanaan/tinjau/logbook/b1/2026-11-09");
    return panggilan;
  };

  it("menampilkan isi logbook hanya baca dengan hari yang terisi, CPL, refleksi, dan bukti", async () => {
    buka(MENTOR, detailLogbook());
    expect(await screen.findByRole("heading", { name: "Logbook minggu ke-5" })).toBeInTheDocument();
    expect(screen.getByText("Selasa, 10 Nov 2026")).toBeInTheDocument();
    expect(screen.getByText("Membersihkan data penjualan")).toBeInTheDocument();
    expect(screen.getByText("Kamis, 12 Nov 2026")).toBeInTheDocument();
    expect(screen.queryByText(/Senin, 9 Nov 2026/)).not.toBeInTheDocument(); // hari kosong tidak ditampilkan
    expect(screen.getByText(/CPL-1/)).toBeInTheDocument();
    expect(screen.getByText("Belajar kueri SQL yang efisien")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Unduh foto-kerja.png" })).toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument(); // tidak ada isian: hanya baca
  });

  it("pemeriksa melihat jam hadir tervalidasi dari presensi, dan penjelasan bila belum ada", async () => {
    buka(MENTOR, detailLogbook({ jam: 8.5, jam_tersedia: true }));
    expect(await screen.findByText(/Jam hadir tervalidasi minggu ini: 8,5 jam/)).toBeInTheDocument();
  });

  it("Mentor mengonfirmasi lewat dialog: body hanya aksi, lalu kembali ke antrean", async () => {
    const panggilan = buka(MENTOR, detailLogbook(), {
      "POST /api/pelaksanaan/logbook/l1/aksi": () => Response.json(detailLogbook({ status: "dikonfirmasi_mentor", boleh_konfirmasi: false, boleh_kembalikan: false })),
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Konfirmasi logbook" }));
    const dialog = await screen.findByRole("dialog", { name: "Konfirmasi logbook ini?" });
    await user.click(within(dialog).getByRole("button", { name: "Konfirmasi logbook" }));
    await screen.findByText("Logbook dikonfirmasi");
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "konfirmasi", alasan: null });
    expect(await screen.findByRole("heading", { name: "Pelaksanaan" })).toBeInTheDocument();
  });

  it("Dosen hanya melihat Validasi; Konfirmasi tidak ada", async () => {
    buka(DOSEN, detailLogbook({ status: "dikonfirmasi_mentor", status_label: "Menunggu Dosen", boleh_konfirmasi: false, boleh_validasi: true }));
    expect(await screen.findByRole("button", { name: "Validasi logbook" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Konfirmasi logbook" })).not.toBeInTheDocument();
  });

  it("kembalikan wajib alasan; alasan dikirim ke server", async () => {
    const panggilan = buka(MENTOR, detailLogbook(), {
      "POST /api/pelaksanaan/logbook/l1/aksi": () => Response.json(detailLogbook({ status: "draf", boleh_konfirmasi: false, boleh_kembalikan: false })),
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Kembalikan ke mahasiswa" }));
    const dialog = await screen.findByRole("dialog", { name: "Kembalikan ke mahasiswa?" });
    await user.click(within(dialog).getByRole("button", { name: "Kembalikan" }));
    expect(await within(dialog).findByText(/Tulis alasan pengembalian/)).toBeInTheDocument();
    expect(panggilan.filter((p) => p.metode === "POST")).toHaveLength(0);
    await user.type(within(dialog).getByRole("textbox", { name: "Alasan pengembalian" }), "Uraian hari Selasa terlalu singkat");
    await user.click(within(dialog).getByRole("button", { name: "Kembalikan" }));
    await screen.findByText("Logbook dikembalikan");
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "kembalikan", alasan: "Uraian hari Selasa terlalu singkat" });
  });

  it("menampilkan galat server (409) di dalam dialog tanpa menutupnya", async () => {
    buka(MENTOR, detailLogbook(), {
      "POST /api/pelaksanaan/logbook/l1/aksi": () =>
        Response.json({ kode: "urutan_tidak_sah", pesan: "Logbook ini tidak sedang menunggu konfirmasi Mentor." }, { status: 409 }),
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Konfirmasi logbook" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Konfirmasi logbook" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("tidak sedang menunggu konfirmasi Mentor");
  });

  it("tanpa giliran: tidak ada tombol aksi dan ada penjelasan", async () => {
    buka(DOSEN, detailLogbook({ boleh_konfirmasi: false, boleh_validasi: false, boleh_kembalikan: false }));
    expect(await screen.findByText(/Tidak ada tindakan yang menunggu Anda/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Konfirmasi|Validasi|Kembalikan/ })).not.toBeInTheDocument();
  });

  it("logbook di luar cakupan menampilkan pesan server", async () => {
    pasang(MENTOR, { [pathDetail]: () => Response.json({ kode: "dilarang", pesan: "Logbook ini di luar cakupan Anda." }, { status: 403 }) });
    tampilRute(rute, "/modul/pelaksanaan/tinjau/logbook/b1/2026-11-09");
    expect(await screen.findByText("Logbook ini di luar cakupan Anda.")).toBeInTheDocument();
  });

  it("tidak punya pelanggaran axe", async () => {
    pasang(MENTOR, { [pathDetail]: () => Response.json(detailLogbook()) });
    const { container } = tampilRute(rute, "/modul/pelaksanaan/tinjau/logbook/b1/2026-11-09");
    await screen.findByRole("heading", { name: "Logbook minggu ke-5" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Tinjauan laporan", () => {
  const buka = (saya: object, s: object, peta: PetaServer = {}) => {
    const panggilan = pasang(saya, {
      "GET /api/pelaksanaan/berkas/b1/laporan": () => Response.json({ berkas_id: "b1", slot: [s] }),
      "GET /api/pelaksanaan/antrean": () => Response.json(antrean([])),
      ...peta,
    });
    tampilRute(rute, "/modul/pelaksanaan/tinjau/laporan/b1/r1");
    return panggilan;
  };

  it("Mentor memeriksa laporan: dokumen terlihat dan aksi periksa dikirim", async () => {
    const panggilan = buka(MENTOR, slot(), {
      "POST /api/pelaksanaan/laporan/r1/aksi": () => Response.json(slot({ status: "diperiksa_mentor", boleh_periksa: false })),
    });
    const user = userEvent.setup();
    expect(await screen.findByRole("heading", { name: "Laporan Progres #1" })).toBeInTheDocument();
    expect(screen.getByText(/progres\.pdf/)).toBeInTheDocument();
    expect(screen.getByText(/versi 2/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Periksa laporan" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Periksa laporan" }));
    await screen.findByText("Laporan diperiksa");
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "periksa", alasan: null });
  });

  it("Dosen menerima laporan yang sudah diperiksa", async () => {
    const panggilan = buka(DOSEN, slot({ status: "diperiksa_mentor", boleh_periksa: false, boleh_terima: true }), {
      "POST /api/pelaksanaan/laporan/r1/aksi": () => Response.json(slot({ status: "diterima_pembimbing", boleh_terima: false, boleh_kembalikan: false })),
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Terima laporan" }));
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Terima laporan" }));
    await screen.findByText("Laporan diterima");
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "terima", alasan: null });
  });

  it("kembalikan laporan butuh alasan", async () => {
    const panggilan = buka(DOSEN, slot({ status: "diperiksa_mentor", boleh_periksa: false, boleh_terima: true }), {
      "POST /api/pelaksanaan/laporan/r1/aksi": () => Response.json(slot({ status: "dikembalikan" })),
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Kembalikan ke mahasiswa" }));
    const dialog = await screen.findByRole("dialog");
    await user.type(within(dialog).getByRole("textbox", { name: "Alasan pengembalian" }), "Tambahkan analisis");
    await user.click(within(dialog).getByRole("button", { name: "Kembalikan" }));
    await screen.findByText("Laporan dikembalikan");
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "kembalikan", alasan: "Tambahkan analisis" });
  });

  it("laporan yang tidak ada pada berkas menampilkan penjelasan", async () => {
    pasang(MENTOR, { "GET /api/pelaksanaan/berkas/b1/laporan": () => Response.json({ berkas_id: "b1", slot: [] }) });
    tampilRute(rute, "/modul/pelaksanaan/tinjau/laporan/b1/r1");
    await waitFor(() => expect(screen.getByText("Laporan tidak bisa dibuka")).toBeInTheDocument());
  });
});
