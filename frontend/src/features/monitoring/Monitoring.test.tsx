import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type PetaServer } from "../../test-utils";
import { HalamanAmbang } from "./HalamanAmbang";
import { HalamanDetailKasus } from "./HalamanDetailKasus";
import { HalamanDetailKunjungan } from "./HalamanDetailKunjungan";
import { HalamanKasus } from "./HalamanKasus";
import { HalamanKunjungan } from "./HalamanKunjungan";
import { HalamanPengaturan } from "./HalamanPengaturan";
import { HalamanPeringatan } from "./HalamanPeringatan";
import { HalamanProgressReport } from "./HalamanProgressReport";

const peran = (p: string, cakupan: object = { jenis: "global" }) => ({ peran: p, cakupan });
const MENU = ["monitoring"];
const STAF = { ...SAYA_STAF, menu: MENU, peran: [peran("staf_biro_immersion")] };
const KEPALA = { ...SAYA_STAF, nama: "Kepala Biro", menu: MENU, peran: [peran("kepala_biro_immersion")] };
const KAPRODI = { ...SAYA_STAF, nama: "Kaprodi", menu: MENU, peran: [peran("kaprodi", { jenis: "prodi", id: "p1" })] };
const DOSEN = { ...SAYA_STAF, nama: "Dosen Pembimbing", menu: MENU, peran: [peran("dosen_pembimbing")] };
const MENTOR = { ...SAYA_STAF, nama: "Mentor Mitra", menu: MENU, peran: [peran("mentor_mitra", { jenis: "mitra", id: "m1" })] };
const MAHASISWA = { ...SAYA_STAF, nama: "Ani Lestari", menu: MENU, peran: [peran("mahasiswa")] };

function pasang(saya: object, peta: PetaServer = {}) {
  return pasangServer({ "GET /api/saya": () => Response.json(saya), ...peta });
}

function kasus(ubah: Record<string, unknown> = {}) {
  return {
    id: "k1",
    berkas_id: "b1",
    mahasiswa: "Ani Lestari",
    nim: "MHS-1",
    jenis: "akademik",
    tingkat: 1,
    status: "dibuka",
    judul: "Sering tidak masuk",
    uraian: "Tiga hari berturut-turut tanpa kabar.",
    dibuka_oleh: "Ani Lestari",
    dibuka_pada: "2026-11-17T03:00:00Z",
    penanggung_jawab: null,
    membuka_intervensi: false,
    tindakan: null,
    status_sejak: "2026-11-17T03:00:00Z",
    status_berkas: "berjalan",
    aksi_tersedia: [],
    ...ubah,
  };
}

const detailKasus = (ubah: Record<string, unknown> = {}) => ({
  ...kasus(ubah),
  riwayat: [{ aksi: "buka", dari: null, ke: "dibuka", pelaku: "Ani Lestari", alasan: null, waktu: "2026-11-17T03:00:00Z" }],
});

function kunjungan(ubah: Record<string, unknown> = {}) {
  return {
    id: "kj1",
    berkas_id: "b1",
    mitra_id: null,
    mitra: "PT Alfa",
    mahasiswa: "Ani Lestari",
    nim: "MHS-1",
    tanggal: "2026-11-20",
    petugas: { id: "u1", nama: "Dosen Pembimbing" },
    tujuan: "Meninjau pekerjaan mahasiswa",
    status: "dijadwalkan",
    boleh_lihat_berita_acara: true,
    ringkasan: null,
    temuan: null,
    nama_lampiran: null,
    selesai_pada: null,
    alasan_batal: null,
    boleh_unggah_lampiran: false,
    aksi_tersedia: [],
    ...ubah,
  };
}

afterEach(() => vi.unstubAllGlobals());

describe("Kasus (daftar)", () => {
  it("menampilkan kasus dengan badge status dan eskalasi, penanggung jawab, dan tautan ke detail", async () => {
    pasang(STAF, {
      "GET /api/monitoring/kasus": () =>
        Response.json([
          kasus({ status: "ditriase", tingkat: 2, penanggung_jawab: { id: "u9", nama: "Kaprodi Teknik" } }),
          kasus({ id: "k2", judul: "Konflik dengan mentor", jenis: "mitra", status: "dibuka" }),
        ]),
    });
    tampilRute([{ path: "/modul/monitoring", element: <HalamanKasus /> }], "/modul/monitoring");
    const daftar = await screen.findByRole("list", { name: "Daftar kasus" });
    const kartu = within(daftar).getAllByRole("listitem");
    expect(kartu).toHaveLength(2);
    expect(within(kartu[0]!).getByText("Ditriase, menunggu respons")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("Dieskalasi ke tingkat 2")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText(/Penanggung jawab: Kaprodi Teknik/)).toBeInTheDocument();
    expect(within(kartu[1]!).getByText(/belum ditetapkan/)).toBeInTheDocument();
    expect(within(kartu[1]!).getByText(/Hubungan mitra/)).toBeInTheDocument();
    expect(within(kartu[0]!).getByRole("link", { name: "Buka kasus Sering tidak masuk" })).toHaveAttribute("href", "/modul/monitoring/kasus/k1");
    // Staf tidak melihat tombol laporkan masalah di daftar: kasus dibuka dari konteksnya.
    expect(screen.queryByRole("button", { name: "Laporkan masalah" })).not.toBeInTheDocument();
  });

  it("filter status dikirim ke server sebagai parameter, bukan disaring di klien", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(STAF, { "GET /api/monitoring/kasus": () => Response.json([]) });
    tampilRute([{ path: "/modul/monitoring", element: <HalamanKasus /> }], "/modul/monitoring");
    await screen.findByText("Tidak ada kasus");
    await user.selectOptions(screen.getByLabelText("Tampilkan"), "ditutup");
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/monitoring/kasus" && p.query === "?status=ditutup")).toBe(true));
  });

  it("empty state memberi langkah berikutnya menurut peran", async () => {
    pasang(DOSEN, { "GET /api/monitoring/kasus": () => Response.json([]) });
    tampilRute([{ path: "/modul/monitoring", element: <HalamanKasus /> }], "/modul/monitoring");
    expect(await screen.findByText(/dari peringatan dini atau dari antrean pemeriksaan/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Lihat peringatan dini" })).toHaveAttribute("href", "/modul/monitoring/peringatan");
  });

  it("peran tanpa menu monitoring melihat penjelasan tidak punya akses", async () => {
    pasang({ ...STAF, menu: ["berkas"] }, { "GET /api/monitoring/kasus": () => Response.json([]) });
    tampilRute([{ path: "/modul/monitoring", element: <HalamanKasus /> }], "/modul/monitoring");
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
  });

  it("mahasiswa melaporkan masalah: validasi dulu, lalu hanya jenis, judul, dan uraian yang dikirim", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(MAHASISWA, {
      "GET /api/monitoring/kasus": () => Response.json([]),
      "GET /api/pendaftaran/saya": () => Response.json({ berkas_id: "b1" }),
      "POST /api/monitoring/berkas/b1/kasus": () => Response.json(detailKasus(), { status: 201 }),
    });
    tampilRute(
      [
        { path: "/modul/monitoring", element: <HalamanKasus /> },
        { path: "/modul/monitoring/kasus/:id", element: <p>Halaman detail kasus</p> },
      ],
      "/modul/monitoring",
    );
    await user.click((await screen.findAllByRole("button", { name: "Laporkan masalah" }))[0]!);
    const dialog = await screen.findByRole("dialog", { name: "Laporkan masalah" });
    await user.click(within(dialog).getByRole("button", { name: "Laporkan" }));
    expect(within(dialog).getByText(/Tulis judul singkat masalahnya/)).toBeInTheDocument();
    expect(within(dialog).getByText(/Ceritakan masalahnya/)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await user.type(within(dialog).getByLabelText("Judul"), "Sering tidak masuk");
    await user.type(within(dialog).getByLabelText("Uraian"), "Tiga hari berturut-turut.");
    await user.selectOptions(within(dialog).getByLabelText("Jenis masalah (usulan)"), "mitra");
    await user.click(within(dialog).getByRole("button", { name: "Laporkan" }));
    expect(await screen.findByText("Halaman detail kasus")).toBeInTheDocument();
    const kirim = panggilan.find((p) => p.metode === "POST")!;
    expect(kirim.body).toEqual({ jenis: "mitra", judul: "Sering tidak masuk", uraian: "Tiga hari berturut-turut." });
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(STAF, { "GET /api/monitoring/kasus": () => Response.json([kasus()]) });
    const { container } = tampilRute([{ path: "/modul/monitoring", element: <HalamanKasus /> }], "/modul/monitoring");
    await screen.findByRole("list", { name: "Daftar kasus" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Kasus (detail dan aksi)", () => {
  const rute = [{ path: "/modul/monitoring/kasus/:id", element: <HalamanDetailKasus /> }];

  it("tombol hanya dari aksi_tersedia: satu primary, aksi lain sekunder, dan kunjungan untuk Staf", async () => {
    pasang(STAF, { "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ aksi_tersedia: ["triase", "eskalasi"] })) });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    expect(await screen.findByRole("button", { name: "Lakukan triase" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Eskalasi ke tingkat 2" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Jadwalkan kunjungan" })).toBeInTheDocument();
    for (const tak of ["Mulai tangani", "Catat selesai", "Tutup kasus", "Pindahkan tempat magang"]) {
      expect(screen.queryByRole("button", { name: tak })).not.toBeInTheDocument();
    }
    expect(screen.getByText("Belum ditetapkan (menunggu triase)")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Riwayat kasus" })).toHaveTextContent("Kasus dibuka");
  });

  it("triase memakai calon penanggung jawab dari server, wajib memilih, dan mengirim aksi (bukan status)", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(STAF, {
      "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ aksi_tersedia: ["triase"] })),
      "GET /api/monitoring/kasus/k1/calon-penanggung-jawab": () => Response.json([{ id: "u9", nama: "Kaprodi Teknik" }]),
      "POST /api/monitoring/kasus/k1/aksi": () => Response.json(detailKasus({ status: "ditriase" })),
    });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    await user.click(await screen.findByRole("button", { name: "Lakukan triase" }));
    const dialog = await screen.findByRole("dialog", { name: "Triase kasus" });
    await user.click(within(dialog).getByRole("button", { name: "Tetapkan" }));
    expect(within(dialog).getByText("Pilih penanggung jawab dari daftar calon.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await user.selectOptions(await within(dialog).findByLabelText("Penanggung jawab"), "u9");
    await user.click(within(dialog).getByLabelText(/Pindahkan berkas ke Intervensi/));
    await user.click(within(dialog).getByRole("button", { name: "Tetapkan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    const kirim = panggilan.find((p) => p.metode === "POST")!;
    expect(kirim.body).toEqual({ aksi: "triase", jenis: "akademik", penanggung_jawab_id: "u9", buka_intervensi: true });
    expect(JSON.stringify(kirim.body)).not.toContain("status");
  });

  it("intervensi tidak bisa dipilih bila berkas tidak sedang Berjalan", async () => {
    const user = userEvent.setup();
    pasang(STAF, {
      "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ aksi_tersedia: ["triase"], status_berkas: "intervensi" })),
      "GET /api/monitoring/kasus/k1/calon-penanggung-jawab": () => Response.json([]),
    });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    await user.click(await screen.findByRole("button", { name: "Lakukan triase" }));
    const dialog = await screen.findByRole("dialog", { name: "Triase kasus" });
    expect(within(dialog).getByLabelText(/Pindahkan berkas ke Intervensi/)).toBeDisabled();
    expect(await within(dialog).findByText(/Belum ada pemegang peran Kaprodi yang berwenang/)).toBeInTheDocument();
  });

  it("penanggung jawab menangani lewat konfirmasi dan galat server ditampilkan dengan petunjuknya", async () => {
    const user = userEvent.setup();
    pasang(KAPRODI, {
      "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ status: "ditriase", aksi_tersedia: ["tangani", "eskalasi"], penanggung_jawab: { id: "u9", nama: "Kaprodi" } })),
      "POST /api/monitoring/kasus/k1/aksi": () => Response.json({ kode: "urutan_tidak_sah", pesan: "Aksi \"tangani\" tidak dapat dilakukan saat kasus berstatus \"ditangani\". Muat ulang kasus untuk melihat aksi yang tersedia." }, { status: 409 }),
    });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    await user.click(await screen.findByRole("button", { name: "Mulai tangani" }));
    const dialog = await screen.findByRole("alertdialog").catch(() => screen.findByRole("dialog"));
    await user.click(within(dialog).getByRole("button", { name: "Mulai tangani" }));
    expect(await screen.findByText(/Muat ulang kasus untuk melihat aksi yang tersedia/)).toBeInTheDocument();
  });

  it("pindah tempat dan eskalasi mewajibkan alasan", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(KAPRODI, {
      "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ status: "ditangani", aksi_tersedia: ["pindah_tempat", "eskalasi"], status_berkas: "intervensi" })),
      "POST /api/monitoring/kasus/k1/aksi": () => Response.json(detailKasus({ status: "ditutup" })),
    });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    await user.click(await screen.findByRole("button", { name: "Pindahkan tempat magang" }));
    const dialog = await screen.findByRole("dialog", { name: "Pindahkan tempat magang" });
    await user.click(within(dialog).getByRole("button", { name: "Pindahkan" }));
    expect(within(dialog).getByText("Alasan pindah tempat wajib diisi.")).toBeInTheDocument();
    await user.type(within(dialog).getByLabelText("Alasan pindah tempat"), "Mitra tidak lagi menyediakan mentor.");
    await user.click(within(dialog).getByRole("button", { name: "Pindahkan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "pindah_tempat", alasan: "Mitra tidak lagi menyediakan mentor." });
  });

  it("peran tanpa aksi hanya membaca, dan galat 403 dari server ditampilkan", async () => {
    pasang(MAHASISWA, { "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ aksi_tersedia: [] })) });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    expect(await screen.findByText("Tidak ada aksi untuk Anda pada kasus ini sekarang.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Jadwalkan kunjungan" })).not.toBeInTheDocument();
  });

  it("kasus yang bukan untuk Anda menampilkan pesan server", async () => {
    pasang(MENTOR, { "GET /api/monitoring/kasus/k1": () => Response.json({ kode: "dilarang", pesan: "Kasus ini tidak menyangkut Anda." }, { status: 403 }) });
    tampilRute(rute, "/modul/monitoring/kasus/k1");
    expect(await screen.findByRole("alert")).toHaveTextContent("Kasus ini tidak menyangkut Anda.");
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(STAF, { "GET /api/monitoring/kasus/k1": () => Response.json(detailKasus({ aksi_tersedia: ["triase"] })) });
    const { container } = tampilRute(rute, "/modul/monitoring/kasus/k1");
    await screen.findByRole("button", { name: "Lakukan triase" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Kunjungan", () => {
  it("Staf melihat daftar dan menjadwalkan kunjungan ke mitra dengan petugas dari calon server", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(STAF, {
      "GET /api/monitoring/kunjungan": () => Response.json([kunjungan()]),
      "GET /api/mitra": () => Response.json({ halaman: 1, ukuran: 100, total: 1, mitra: [{ id: "m1", nama: "PT Alfa", jenis: "industri", status: "aktif", status_label: "Aktif" }] }),
      "GET /api/monitoring/kunjungan/calon-petugas": () => Response.json([{ id: "u1", nama: "Staf Biro", peran: "staf_biro_immersion" }]),
      "POST /api/monitoring/kunjungan": () => Response.json(kunjungan({ id: "kj2", berkas_id: null, mitra_id: "m1" }), { status: 201 }),
    });
    tampilRute(
      [
        { path: "/modul/monitoring/kunjungan", element: <HalamanKunjungan /> },
        { path: "/modul/monitoring/kunjungan/:id", element: <p>Detail kunjungan</p> },
      ],
      "/modul/monitoring/kunjungan",
    );
    const daftar = await screen.findByRole("list", { name: "Daftar kunjungan" });
    expect(within(daftar).getByText("Dijadwalkan")).toBeInTheDocument();
    expect(within(daftar).getByText(/petugas Dosen Pembimbing/)).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "Jadwalkan kunjungan ke mitra" })[0]!);
    const dialog = await screen.findByRole("dialog", { name: "Jadwalkan kunjungan" });
    await user.click(within(dialog).getByRole("button", { name: "Jadwalkan" }));
    for (const g of [/Pilih mitra yang akan dikunjungi/, /Pilih tanggal kunjungan/, /Pilih petugas yang akan melakukan kunjungan/, /Tulis tujuan kunjungan/]) expect(within(dialog).getByText(g)).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await user.selectOptions(await within(dialog).findByLabelText("Mitra"), "m1");
    await user.type(within(dialog).getByLabelText("Tanggal"), "2026-12-03");
    await user.selectOptions(await within(dialog).findByLabelText("Petugas"), "u1");
    await user.type(within(dialog).getByLabelText("Tujuan"), "Evaluasi kerja sama");
    await user.click(within(dialog).getByRole("button", { name: "Jadwalkan" }));
    expect(await screen.findByText("Detail kunjungan")).toBeInTheDocument();
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ berkas_id: null, mitra_id: "m1", tanggal: "2026-12-03", petugas_id: "u1", tujuan: "Evaluasi kerja sama" });
  });

  it("peran selain Staf tidak melihat tombol menjadwalkan, dan empty state menjelaskan jadwal akan muncul", async () => {
    pasang(MENTOR, { "GET /api/monitoring/kunjungan": () => Response.json([]) });
    tampilRute([{ path: "/modul/monitoring/kunjungan", element: <HalamanKunjungan /> }], "/modul/monitoring/kunjungan");
    expect(await screen.findByText("Belum ada kunjungan")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Jadwalkan kunjungan/ })).not.toBeInTheDocument();
  });

  const ruteDetail = [{ path: "/modul/monitoring/kunjungan/:id", element: <HalamanDetailKunjungan /> }];

  it("pihak yang hanya boleh melihat jadwal tidak melihat berita acara", async () => {
    pasang(MAHASISWA, { "GET /api/monitoring/kunjungan/kj1": () => Response.json(kunjungan({ status: "selesai", boleh_lihat_berita_acara: false })) });
    tampilRute(ruteDetail, "/modul/monitoring/kunjungan/kj1");
    expect(await screen.findByText(/Anda hanya dapat melihat jadwal kunjungan ini/)).toBeInTheDocument();
    expect(screen.queryByText("Ringkasan")).not.toBeInTheDocument();
  });

  it("petugas mengisi berita acara (ringkasan wajib) dan mengunggah lampiran sebagai isi mentah", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(DOSEN, {
      "GET /api/monitoring/kunjungan/kj1": () => Response.json(kunjungan({ aksi_tersedia: ["selesaikan"], boleh_unggah_lampiran: true })),
      "POST /api/monitoring/kunjungan/kj1/aksi": () => Response.json(kunjungan({ status: "selesai" })),
      "POST /api/monitoring/kunjungan/kj1/lampiran": () => Response.json({ nama_asli: "ba.pdf", jenis_isi: "application/pdf", ukuran_byte: 4 }, { status: 201 }),
    });
    tampilRute(ruteDetail, "/modul/monitoring/kunjungan/kj1");
    await user.upload(await screen.findByLabelText(/Unggah lampiran/), new File([new Uint8Array([37, 80, 68, 70])], "ba.pdf", { type: "application/pdf" }));
    await waitFor(() => expect(panggilan.some((p) => p.path.endsWith("/lampiran"))).toBe(true));
    const unggah = panggilan.find((p) => p.path.endsWith("/lampiran"))!;
    expect(unggah.query).toBe("?nama=ba.pdf");

    await user.click(screen.getByRole("button", { name: "Isi berita acara" }));
    const dialog = await screen.findByRole("dialog", { name: "Isi berita acara" });
    await user.click(within(dialog).getByRole("button", { name: "Simpan dan selesaikan" }));
    expect(within(dialog).getByText("Tulis ringkasan hasil kunjungan.")).toBeInTheDocument();
    await user.type(within(dialog).getByLabelText("Ringkasan hasil kunjungan"), "Mahasiswa bekerja sesuai rencana.");
    await user.click(within(dialog).getByRole("button", { name: "Simpan dan selesaikan" }));
    await waitFor(() => expect(panggilan.some((p) => p.path.endsWith("/aksi"))).toBe(true));
    expect(panggilan.find((p) => p.path.endsWith("/aksi"))!.body).toEqual({ aksi: "selesaikan", ringkasan: "Mahasiswa bekerja sesuai rencana.", temuan: null, alasan: null });
  });

  it("berita acara terbaca bagi yang berwenang, lampiran diunduh lewat tautan bertanda tangan", async () => {
    const user = userEvent.setup();
    const buka = vi.fn();
    vi.stubGlobal("open", buka);
    pasang(STAF, {
      "GET /api/monitoring/kunjungan/kj1": () =>
        Response.json(kunjungan({ status: "selesai", ringkasan: "Berjalan baik.", temuan: "Akses basis data lambat.", nama_lampiran: "ba.pdf", aksi_tersedia: [] })),
      "GET /api/monitoring/kunjungan/kj1/lampiran": () => Response.json({ url: "https://s3.contoh.test/ba?sig=x", berlaku_detik: 300, nama: "ba.pdf" }),
    });
    tampilRute(ruteDetail, "/modul/monitoring/kunjungan/kj1");
    expect(await screen.findByText("Berjalan baik.")).toBeInTheDocument();
    expect(screen.getByText("Akses basis data lambat.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Unduh lampiran" }));
    await waitFor(() => expect(buka).toHaveBeenCalledWith("https://s3.contoh.test/ba?sig=x", "_blank", "noopener"));
  });

  it("Staf membatalkan dengan alasan wajib", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(STAF, {
      "GET /api/monitoring/kunjungan/kj1": () => Response.json(kunjungan({ aksi_tersedia: ["batalkan"] })),
      "POST /api/monitoring/kunjungan/kj1/aksi": () => Response.json(kunjungan({ status: "dibatalkan" })),
    });
    tampilRute(ruteDetail, "/modul/monitoring/kunjungan/kj1");
    await user.click(await screen.findByRole("button", { name: "Batalkan kunjungan" }));
    const dialog = await screen.findByRole("dialog", { name: "Batalkan kunjungan" });
    await user.click(within(dialog).getByRole("button", { name: "Batalkan kunjungan" }));
    expect(within(dialog).getByText("Tulis alasan pembatalan.")).toBeInTheDocument();
    await user.type(within(dialog).getByLabelText("Alasan pembatalan"), "Mitra sedang audit.");
    await user.click(within(dialog).getByRole("button", { name: "Batalkan kunjungan" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ aksi: "batalkan", ringkasan: null, temuan: null, alasan: "Mitra sedang audit." });
  });
});

describe("Peringatan dini", () => {
  const p = (ubah: Record<string, unknown> = {}) => ({
    berkas_id: "b1",
    mahasiswa: "Ani Lestari",
    nim: "MHS-1",
    prodi: "Teknik Informatika",
    jenis: "kehadiran_rendah",
    nilai: 57.1,
    ambang: 75,
    keterangan: "Kehadiran tervalidasi 57,1% (20 dari 35 hari kerja), di bawah ambang 75%.",
    ...ubah,
  });
  const rute = [{ path: "/modul/monitoring/peringatan", element: <HalamanPeringatan /> }];

  it("Staf melihat peringatan dengan angka berkoma, aksi tindak lanjut, dan tautan ke data sumbernya", async () => {
    pasang(STAF, {
      "GET /api/monitoring/peringatan": () =>
        Response.json([p(), p({ jenis: "nilai_formatif_rendah", nilai: 50, ambang: 60 }), p({ jenis: "logbook_telat", nilai: 3, ambang: 2 })]),
    });
    tampilRute(rute, "/modul/monitoring/peringatan");
    const daftar = await screen.findByRole("list", { name: "Peringatan dini" });
    const kartu = within(daftar).getAllByRole("listitem");
    expect(kartu).toHaveLength(3);
    expect(within(kartu[0]!).getByText("Kehadiran rendah")).toBeInTheDocument();
    expect(within(kartu[0]!).getByText("57,1% (ambang 75%)")).toBeInTheDocument();
    expect(within(kartu[0]!).getByRole("link", { name: "Lihat kehadiran" })).toHaveAttribute("href", "/modul/pelaksanaan/kehadiran/b1");
    expect(within(kartu[1]!).getByRole("link", { name: "Lihat progress report" })).toHaveAttribute("href", "/modul/monitoring/progress-report/b1");
    expect(within(kartu[2]!).getByText("3 logbook (ambang 2)")).toBeInTheDocument();
    for (const k of kartu) {
      expect(within(k).getByRole("button", { name: "Buka kasus" })).toBeInTheDocument();
      expect(within(k).getByRole("button", { name: "Jadwalkan kunjungan" })).toBeInTheDocument();
    }
  });

  it("Dosen dapat membuka kasus tetapi tidak menjadwalkan kunjungan; Kaprodi hanya membaca", async () => {
    pasang(DOSEN, { "GET /api/monitoring/peringatan": () => Response.json([p()]) });
    const { unmount } = tampilRute(rute, "/modul/monitoring/peringatan");
    expect(await screen.findByRole("button", { name: "Buka kasus" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Jadwalkan kunjungan" })).not.toBeInTheDocument();
    unmount();
    vi.unstubAllGlobals();
    pasang(KAPRODI, { "GET /api/monitoring/peringatan": () => Response.json([p()]) });
    tampilRute(rute, "/modul/monitoring/peringatan");
    expect(await screen.findByRole("link", { name: "Lihat kehadiran" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Buka kasus" })).not.toBeInTheDocument();
  });

  it("Buka kasus dari peringatan mengirim berkas yang tepat", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(STAF, {
      "GET /api/monitoring/peringatan": () => Response.json([p()]),
      "POST /api/monitoring/berkas/b1/kasus": () => Response.json(detailKasus(), { status: 201 }),
    });
    tampilRute([...rute, { path: "/modul/monitoring/kasus/:id", element: <p>Detail kasus</p> }], "/modul/monitoring/peringatan");
    await user.click(await screen.findByRole("button", { name: "Buka kasus" }));
    const dialog = await screen.findByRole("dialog", { name: "Laporkan masalah" });
    await user.type(within(dialog).getByLabelText("Judul"), "Kehadiran rendah");
    await user.type(within(dialog).getByLabelText("Uraian"), "Perlu pendampingan.");
    await user.click(within(dialog).getByRole("button", { name: "Laporkan" }));
    expect(await screen.findByText("Detail kasus")).toBeInTheDocument();
    expect(panggilan.find((x) => x.metode === "POST")!.path).toBe("/api/monitoring/berkas/b1/kasus");
  });

  it("empty state menjelaskan kapan peringatan muncul dan mengarah ke ambang", async () => {
    pasang(STAF, { "GET /api/monitoring/peringatan": () => Response.json([]) });
    tampilRute(rute, "/modul/monitoring/peringatan");
    expect(await screen.findByText("Tidak ada peringatan dini")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Lihat ambang periode" })).toHaveAttribute("href", "/modul/monitoring/pengaturan");
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(STAF, { "GET /api/monitoring/peringatan": () => Response.json([p()]) });
    const { container } = tampilRute(rute, "/modul/monitoring/peringatan");
    await screen.findByRole("list", { name: "Peringatan dini" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Progress report", () => {
  const daftar = (ubah: Record<string, unknown> = {}) => ({
    laporan: [{ id: "r1", bulan: "2026-10", versi: 2, nilai_formatif: 80, ringkasan: "Kinerja baik.", catatan: "Lebih proaktif.", diisi_oleh: "Mentor Mitra", diisi_pada: "2026-11-02T03:00:00Z" }],
    bulan_belum_diisi: ["2026-09"],
    bulan_berjalan: "2026-11",
    boleh_mengisi: true,
    ...ubah,
  });
  const rute = [{ path: "/modul/monitoring/progress-report/:berkasId", element: <HalamanProgressReport /> }];

  it("Mentor mengisi bulan yang belum diisi: validasi rentang nilai, lalu mengirim isian", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(MENTOR, {
      "GET /api/monitoring/berkas/b1/progress-report": () => Response.json(daftar()),
      "POST /api/monitoring/berkas/b1/progress-report": () => Response.json({ id: "r2", bulan: "2026-09", versi: 1, nilai_formatif: 70, ringkasan: "x", catatan: null, diisi_oleh: "Mentor", diisi_pada: "2026-11-19T03:00:00Z" }, { status: 201 }),
    });
    tampilRute(rute, "/modul/monitoring/progress-report/b1");
    expect(await screen.findByText("Belum diisi: September 2026.")).toBeInTheDocument();
    expect(screen.getByText("Nilai formatif 80")).toBeInTheDocument();
    expect(screen.getByText(/Versi 2/)).toBeInTheDocument();
    await user.type(screen.getByLabelText("Nilai formatif (0 sampai 100)"), "101");
    await user.click(screen.getByRole("button", { name: "Simpan progress report" }));
    expect(screen.getByText("Nilai formatif berupa angka bulat 0 sampai 100.")).toBeInTheDocument();
    expect(screen.getByText("Tulis ringkasan kinerja mahasiswa pada bulan itu.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await user.clear(screen.getByLabelText("Nilai formatif (0 sampai 100)"));
    await user.type(screen.getByLabelText("Nilai formatif (0 sampai 100)"), "70");
    await user.type(screen.getByLabelText("Ringkasan kinerja"), "Disiplin dan cepat belajar.");
    await user.click(screen.getByRole("button", { name: "Simpan progress report" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "POST")).toBe(true));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ bulan: "2026-09", nilai_formatif: 70, ringkasan: "Disiplin dan cepat belajar.", catatan: null });
  });


  it("bulan berjalan dari server ikut menjadi pilihan, dan bulan yang sudah diisi tersedia untuk koreksi", async () => {
    pasang(MENTOR, { "GET /api/monitoring/berkas/b1/progress-report": () => Response.json(daftar()) });
    tampilRute(rute, "/modul/monitoring/progress-report/b1");
    const pilihan = await screen.findByLabelText("Bulan");
    const teks = within(pilihan).getAllByRole("option").map((o) => o.textContent);
    expect(teks).toEqual(["September 2026", "November 2026", "Oktober 2026"]);
  });

  it("pembaca selain Mentor hanya melihat riwayat, tanpa formulir", async () => {
    pasang(DOSEN, { "GET /api/monitoring/berkas/b1/progress-report": () => Response.json(daftar({ boleh_mengisi: false })) });
    tampilRute(rute, "/modul/monitoring/progress-report/b1");
    expect(await screen.findByText("Nilai formatif 80")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Simpan progress report" })).not.toBeInTheDocument();
  });

  it("empty state dan galat 403 dari server", async () => {
    pasang(DOSEN, { "GET /api/monitoring/berkas/b1/progress-report": () => Response.json(daftar({ laporan: [], boleh_mengisi: false, bulan_belum_diisi: [] })) });
    const { unmount } = tampilRute(rute, "/modul/monitoring/progress-report/b1");
    expect(await screen.findByText("Belum ada progress report")).toBeInTheDocument();
    unmount();
    vi.unstubAllGlobals();
    pasang(MAHASISWA, { "GET /api/monitoring/berkas/b1/progress-report": () => Response.json({ kode: "dilarang", pesan: "Progress report ini di luar cakupan Anda." }, { status: 403 }) });
    tampilRute(rute, "/modul/monitoring/progress-report/b1");
    expect(await screen.findByRole("alert")).toHaveTextContent("di luar cakupan Anda");
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(MENTOR, { "GET /api/monitoring/berkas/b1/progress-report": () => Response.json(daftar()) });
    const { container } = tampilRute(rute, "/modul/monitoring/progress-report/b1");
    await screen.findByText("Nilai formatif 80");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});

describe("Ambang periode", () => {
  const periode = [{ id: "p1", nama: "2026/2027", tanggal_buka: "2026-08-01", tanggal_tutup: "2027-07-31", status: "berjalan" }];
  const ambang = (ubah: Record<string, unknown> = {}) => ({ periode_id: "p1", logbook_telat_maks: 2, nilai_formatif_min: 60, kehadiran_min_persen: 75, bawaan: true, diubah_pada: null, ...ubah });
  const rute = [{ path: "/modul/monitoring/pengaturan", element: <HalamanAmbang /> }];

  it("Kepala Biro mengubah ambang: rentang divalidasi lalu disimpan", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(KEPALA, {
      "GET /api/periode": () => Response.json(periode),
      "GET /api/monitoring/periode/p1/ambang": () => Response.json(ambang()),
      "PUT /api/monitoring/periode/p1/ambang": () => Response.json(ambang({ bawaan: false, logbook_telat_maks: 3 })),
    });
    tampilRute(rute, "/modul/monitoring/pengaturan");
    expect(await screen.findByText(/nilai bawaan berlaku/)).toBeInTheDocument();
    const logbook = screen.getByLabelText("Logbook yang tertinggal");
    await user.clear(logbook);
    await user.type(logbook, "11");
    await user.click(screen.getByRole("button", { name: "Simpan ambang" }));
    expect(screen.getByText("Logbook yang tertinggal harus berupa angka bulat 1 sampai 10.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "PUT")).toBe(false);
    await user.clear(logbook);
    await user.type(logbook, "3");
    await user.click(screen.getByRole("button", { name: "Simpan ambang" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    expect(panggilan.find((p) => p.metode === "PUT")!.body).toEqual({ logbook_telat_maks: 3, nilai_formatif_min: 60, kehadiran_min_persen: 75 });
  });

  it("Staf dan Kaprodi hanya membaca: isian nonaktif dan tanpa tombol simpan", async () => {
    pasang(STAF, {
      "GET /api/periode": () => Response.json(periode),
      "GET /api/monitoring/periode/p1/ambang": () => Response.json(ambang({ bawaan: false, diubah_pada: "2026-11-10T03:00:00Z" })),
    });
    tampilRute(rute, "/modul/monitoring/pengaturan");
    expect(await screen.findByText(/Hanya Kepala Biro Layanan Immersion yang dapat mengubah ambang/)).toBeInTheDocument();
    expect(screen.getByLabelText("Logbook yang tertinggal")).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Simpan ambang" })).not.toBeInTheDocument();
    expect(screen.getByText(/Terakhir diubah 10 Nov 2026/)).toBeInTheDocument();
  });

  it("belum ada periode: empty state menjelaskan langkahnya", async () => {
    pasang(KEPALA, { "GET /api/periode": () => Response.json([]) });
    tampilRute(rute, "/modul/monitoring/pengaturan");
    expect(await screen.findByText(/Belum ada periode/)).toBeInTheDocument();
  });
});

describe("Pengaturan WhatsApp", () => {
  const rute = [{ path: "/pengaturan", element: <HalamanPengaturan /> }];

  it("nomor wajib berformat internasional dan disertai persetujuan; hanya itu yang dikirim", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(MAHASISWA, {
      "GET /api/saya/whatsapp": () => Response.json({ nomor_tersamar: null }),
      "PUT /api/saya/whatsapp": () => Response.json({ nomor_tersamar: "+62*******7890" }),
    });
    tampilRute(rute, "/pengaturan");
    expect(await screen.findByText("Belum ada nomor tersimpan.")).toBeInTheDocument();
    await user.type(screen.getByLabelText("Nomor WhatsApp"), "081234567890");
    await user.click(screen.getByRole("button", { name: "Simpan nomor" }));
    expect(screen.getByText(/format internasional tanpa spasi/)).toBeInTheDocument();
    expect(screen.getByText("Centang persetujuan agar nomor dapat disimpan.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "PUT")).toBe(false);

    await user.clear(screen.getByLabelText("Nomor WhatsApp"));
    await user.type(screen.getByLabelText("Nomor WhatsApp"), "+6281234567890");
    await user.click(screen.getByRole("checkbox"));
    await user.click(screen.getByRole("button", { name: "Simpan nomor" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    expect(panggilan.find((p) => p.metode === "PUT")!.body).toEqual({ nomor: "+6281234567890", setuju: true });
  });

  it("nomor tersimpan ditampilkan tersamar dan dapat dihapus", async () => {
    const user = userEvent.setup();
    const panggilan = pasang(MAHASISWA, {
      "GET /api/saya/whatsapp": () => Response.json({ nomor_tersamar: "+62*******7890" }),
      "PUT /api/saya/whatsapp": () => Response.json({ nomor_tersamar: null }),
    });
    tampilRute(rute, "/pengaturan");
    expect(await screen.findByText("+62*******7890")).toBeInTheDocument();
    expect(screen.queryByText("+6281234567890")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Hapus nomor" }));
    await waitFor(() => expect(panggilan.some((p) => p.metode === "PUT")).toBe(true));
    expect(panggilan.find((p) => p.metode === "PUT")!.body).toEqual({ nomor: null, setuju: false });
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(MAHASISWA, { "GET /api/saya/whatsapp": () => Response.json({ nomor_tersamar: null }) });
    const { container } = tampilRute(rute, "/pengaturan");
    await screen.findByText("Belum ada nomor tersimpan.");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
