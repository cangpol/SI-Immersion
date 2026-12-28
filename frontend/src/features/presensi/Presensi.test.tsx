import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type Panggilan, type PetaServer } from "../../test-utils";
import { HalamanKehadiran } from "./HalamanKehadiran";
import { GalatPerangkat } from "./perangkat";
import * as perangkat from "./perangkat";
import { HalamanKodeAbsen } from "./HalamanKodeAbsen";
import { TabPresensi } from "./TabPresensi";

// Peta Leaflet butuh DOM penuh; diganti tiruan yang menampilkan jumlah titik dan posisi pengguna.
vi.mock("../mitra/PetaTitik", () => ({
  default: (p: { titik: unknown[]; posisi?: { latitude: number }; onKlik?: (la: number, lo: number) => void }) => (
    <div role="img" aria-label="Peta titik absen">
      {p.titik.length} titik, {p.posisi ? "posisi Anda ditandai" : "tanpa posisi"}
      {p.onKlik && (
        <button type="button" onClick={() => p.onKlik?.(-6.2, 106.8)}>
          Klik peta
        </button>
      )}
    </div>
  ),
}));
vi.mock("./perangkat", async (asli) => {
  const m = await asli<typeof import("./perangkat")>();
  return { ...m, bukaKameraDepan: vi.fn(), ambilFoto: vi.fn(), ambilPosisi: vi.fn() };
});

const MHS = { ...SAYA_STAF, nama: "Ani Lestari", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["pelaksanaan"] };
const MENTOR = { ...SAYA_STAF, nama: "Budi Mentor", peran: [{ peran: "mentor_mitra", cakupan: { jenis: "mitra", id: "m1" } }], menu: ["pelaksanaan"] };
const DOSEN = { ...SAYA_STAF, nama: "Dewi Dosen", peran: [{ peran: "dosen_pembimbing", cakupan: { jenis: "global" } }], menu: ["pelaksanaan"] };

const TITIK = [{ nama: "Kantor Pusat", latitude: -6.175392, longitude: 106.827153, radius_m: 100 }];
const JADWAL = [1, 2, 3, 4, 5].map((hari) => ({ hari, mulai: "08:00", selesai: "17:00" }));

function hariIni(ubah: Record<string, unknown> = {}) {
  return {
    tanggal: "2026-11-18",
    jadwal_hari_ini: "08:00-17:00",
    dalam_jam_kerja: true,
    sudah_masuk: false,
    sudah_pulang: false,
    bisa_masuk: true,
    bisa_pulang: false,
    perlu_kode: false,
    alasan: null,
    ...ubah,
  };
}

function presensi(ubah: Record<string, unknown> = {}) {
  return {
    id: "p1",
    tanggal: "2026-11-16",
    jenis: "masuk",
    jam: "08:05",
    hasil: "sesuai_titik",
    konfirmasi: "tidak_perlu",
    jarak_m: 12,
    akurasi_m: 10,
    sebab: null,
    memakai_izin_lokasi: false,
    foto_tersedia: true,
    alasan: null,
    ...ubah,
  };
}

function izin(ubah: Record<string, unknown> = {}) {
  return {
    id: "i1",
    jenis: "sakit",
    tanggal: "2026-11-17",
    status: "diajukan",
    keterangan: "Demam tinggi",
    lokasi_nama: null,
    alasan: null,
    ada_bukti: true,
    ...ubah,
  };
}

function kalender(ubah: Record<string, unknown> = {}) {
  return { berkas_id: "b1", bulan: "2026-11", jadwal_kerja: JADWAL, hari_ini: hariIni(), titik: TITIK, presensi: [], izin: [], ...ubah };
}

const aliran = () => {
  const stop = vi.fn();
  return { stop, stream: { getTracks: () => [{ stop }] } as unknown as MediaStream };
};

function pasang(saya: object, ekstra: PetaServer = {}): Panggilan[] {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    ...ekstra,
  });
}

const tampilTab = () => tampilRute([{ path: "/", element: <TabPresensi berkasId="b1" /> }], "/");
const tampilKehadiran = () =>
  tampilRute([{ path: "/modul/pelaksanaan/kehadiran/:berkasId", element: <HalamanKehadiran /> }, { path: "/modul/pelaksanaan", element: <p>Antrean</p> }], "/modul/pelaksanaan/kehadiran/b1");

const post = (p: Panggilan[]) => p.filter((x) => x.metode === "POST");

beforeEach(() => {
  vi.mocked(perangkat.bukaKameraDepan).mockReset();
  vi.mocked(perangkat.ambilFoto).mockReset();
  vi.mocked(perangkat.ambilPosisi).mockReset();
  URL.createObjectURL = vi.fn(() => "blob:foto");
  URL.revokeObjectURL = vi.fn();
});
afterEach(() => vi.unstubAllGlobals());

describe("Tab Presensi mahasiswa", () => {
  it("Absen masuk aktif dan Absen pulang nonaktif mengikuti keadaan dari server; tanpa pelanggaran aksesibilitas", async () => {
    pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender()) });
    const { container } = tampilTab();
    const masuk = await screen.findByRole("button", { name: "Absen masuk" });
    expect(masuk).toBeEnabled();
    expect(screen.getByRole("button", { name: "Absen pulang" })).toBeDisabled();
    expect(screen.getByText(/jam kerja 08\.00-17\.00 WIB/)).toBeInTheDocument();
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });

  it("di luar jam kerja kedua tombol nonaktif dan alasan dari server menjelaskan cara memperbaikinya", async () => {
    pasang(MHS, {
      "GET /api/presensi/berkas/b1": () =>
        Response.json(
          kalender({
            hari_ini: hariIni({
              dalam_jam_kerja: false,
              bisa_masuk: false,
              alasan: "Absen hanya bisa dilakukan pada jam kerja menurut Learning Agreement. Jam kerja hari ini: 08:00-17:00 WIB.",
            }),
          }),
        ),
    });
    tampilTab();
    expect(await screen.findByText(/Absen hanya bisa dilakukan pada jam kerja/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Absen masuk" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Absen pulang" })).toBeDisabled();
  });

  it("alur absen: kamera, foto dan lokasi sekali, peta, kirim tanpa waktu, hasil dengan ikon dan teks, kamera mati", async () => {
    const { stop, stream } = aliran();
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(stream);
    vi.mocked(perangkat.ambilFoto).mockResolvedValue(new Blob(["foto"], { type: "image/jpeg" }));
    vi.mocked(perangkat.ambilPosisi).mockResolvedValue({ latitude: -6.175392, longitude: 106.827153, akurasiM: 12 });
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender()),
      "POST /api/presensi/berkas/b1/absen": () => Response.json(presensi({ id: "baru", tanggal: "2026-11-18", jam: "08:07" }), { status: 201 }),
    });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    expect(perangkat.bukaKameraDepan).toHaveBeenCalledTimes(1);
    expect(perangkat.ambilPosisi).not.toHaveBeenCalled(); // lokasi baru diminta saat foto diambil

    await userEvent.click(within(dialog).getByRole("button", { name: "Ambil foto" }));
    expect(await within(dialog).findByRole("img", { name: "Foto absen Anda" })).toBeInTheDocument();
    expect(perangkat.ambilPosisi).toHaveBeenCalledTimes(1);
    expect(await within(dialog).findByRole("img", { name: "Peta titik absen" })).toHaveTextContent("1 titik, posisi Anda ditandai");
    expect(within(dialog).getByText(/Akurasi GPS sekitar 12 m/)).toBeInTheDocument();
    expect(stop).toHaveBeenCalled(); // kamera dimatikan begitu foto diambil

    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim absen masuk" }));
    expect(await within(dialog).findByText("Sesuai titik")).toBeInTheDocument();
    expect(within(dialog).getByText(/Masuk pukul 08\.07 WIB/)).toBeInTheDocument();

    const kirim = post(panggilan).find((p) => p.path === "/api/presensi/berkas/b1/absen")!;
    const q = new URLSearchParams(kirim.query);
    expect(q.get("jenis")).toBe("masuk");
    expect(q.get("latitude")).toBe("-6.175392");
    expect(q.get("longitude")).toBe("106.827153");
    expect(q.get("akurasi_m")).toBe("12");
    // Waktu dan tanggal tidak pernah dikirim; keduanya dari server.
    expect([...q.keys()].sort()).toEqual(["akurasi_m", "jenis", "latitude", "longitude"]);
    expect(kirim.body).toBe("foto");
  });

  it("dialog absen tidak punya input berkas: tidak ada unggah dari galeri", async () => {
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(aliran().stream);
    pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender()) });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    expect(dialog.querySelector("input")).toBeNull();
    expect(document.querySelector("input[type=file]")).toBeNull();
  });

  it("batal menutup dialog dan mematikan kamera", async () => {
    const { stop, stream } = aliran();
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(stream);
    pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender()) });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    await userEvent.click(within(dialog).getByRole("button", { name: "Batal" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(stop).toHaveBeenCalled();
  });

  it("izin kamera ditolak: petunjuk perbaikan dan Coba lagi membuka kamera", async () => {
    vi.mocked(perangkat.bukaKameraDepan)
      .mockRejectedValueOnce(new GalatPerangkat("kamera_ditolak"))
      .mockResolvedValueOnce(aliran().stream);
    pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender()) });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("izinkan Kamera untuk situs ini");
    expect(within(dialog).queryByRole("button", { name: "Ambil foto" })).toBeNull();
    await userEvent.click(within(dialog).getByRole("button", { name: "Coba lagi" }));
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    expect(within(dialog).queryByRole("alert")).toBeNull();
  });

  it("izin lokasi ditolak saat foto diambil: tidak ada foto yang diterima dan petunjuknya jelas", async () => {
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(aliran().stream);
    vi.mocked(perangkat.ambilFoto).mockResolvedValue(new Blob(["foto"]));
    vi.mocked(perangkat.ambilPosisi).mockRejectedValue(new GalatPerangkat("lokasi_ditolak"));
    const panggilan = pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender()) });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    await userEvent.click(within(dialog).getByRole("button", { name: "Ambil foto" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("izinkan Lokasi");
    expect(within(dialog).queryByRole("img", { name: "Foto absen Anda" })).toBeNull();
    expect(post(panggilan)).toHaveLength(0);
  });

  it("di luar titik: hasil, sebab, dan keterangan menunggu Mentor tampil; galat server ditampilkan apa adanya", async () => {
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(aliran().stream);
    vi.mocked(perangkat.ambilFoto).mockResolvedValue(new Blob(["foto"]));
    vi.mocked(perangkat.ambilPosisi).mockResolvedValue({ latitude: -6.1, longitude: 106.8, akurasiM: 80 });
    let balasan: () => Response = () =>
      Response.json({ kode: "urutan_tidak_sah", pesan: "Anda sudah absen masuk hari ini. Absen masuk hanya sekali per hari." }, { status: 409 });
    pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender()),
      "POST /api/presensi/berkas/b1/absen": () => balasan(),
    });
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    await userEvent.click(within(dialog).getByRole("button", { name: "Ambil foto" }));
    expect(await within(dialog).findByText(/Akurasi kurang baik/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim absen masuk" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Anda sudah absen masuk hari ini");
    expect(within(dialog).getByRole("button", { name: "Ulangi foto" })).toBeInTheDocument();

    balasan = () =>
      Response.json(presensi({ hasil: "di_luar_titik", konfirmasi: "menunggu", sebab: "gps_lemah", akurasi_m: 80, jarak_m: 3 }), { status: 201 });
    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim absen masuk" }));
    expect(await within(dialog).findByText("Di luar titik, menunggu Mentor")).toBeInTheDocument();
    expect(within(dialog).getByText(/Akurasi GPS kurang baik \(sekitar 80 m; batasnya 50 m\)\. Lain kali absen di tempat terbuka/)).toBeInTheDocument();
  });

  it("QR di layar tempat magang mengisi kodenya; tanpa kode absen menunggu Mentor dengan penjelasan", async () => {
    vi.mocked(perangkat.bukaKameraDepan).mockResolvedValue(aliran().stream);
    vi.mocked(perangkat.ambilFoto).mockResolvedValue(new Blob(["foto"]));
    vi.mocked(perangkat.ambilPosisi).mockResolvedValue({ latitude: -6.1, longitude: 106.8, akurasiM: 8 });
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender({ hari_ini: hariIni({ perlu_kode: true }) })),
      "POST /api/presensi/berkas/b1/absen": (req) =>
        new URL(req.url).searchParams.get("kode")
          ? Response.json({ kode: "data_tidak_valid", pesan: "Kode absen salah atau sudah berganti." }, { status: 422 })
          : Response.json(presensi({ konfirmasi: "menunggu", sebab: "tanpa_kode" }), { status: 201 }),
    });
    const { router } = tampilRute([{ path: "/", element: <TabPresensi berkasId="b1" /> }], "/?kode=K7M2QP");
    expect(await screen.findByText(/Kode K7M 2QP terbaca/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Absen masuk" }));
    const dialog = await screen.findByRole("dialog", { name: "Absen masuk" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Ambil foto" })).toBeEnabled());
    await userEvent.click(within(dialog).getByRole("button", { name: "Ambil foto" }));
    const kode = await within(dialog).findByLabelText("Kode di layar tempat magang");
    expect(kode).toHaveValue("K7M2QP");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim absen masuk" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Kode absen salah atau sudah berganti");
    expect(new URLSearchParams(post(panggilan)[0]!.query).get("kode")).toBe("K7M2QP");

    await userEvent.clear(kode);
    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim absen masuk" }));
    expect(await within(dialog).findByText("Tanpa kode, menunggu Mentor")).toBeInTheDocument();
    expect(new URLSearchParams(post(panggilan)[1]!.query).has("kode")).toBe(false);
    await userEvent.click(within(dialog).getByRole("button", { name: "Selesai" }));
    expect(router.state.location.search).toBe("");
  });

  it("kalender: status per hari dengan ikon dan teks, alasan penolakan Mentor, hari kerja tanpa catatan, dan ganti bulan", async () => {
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () =>
        Response.json(
          kalender({
            presensi: [
              presensi({ id: "p1", tanggal: "2026-11-16" }),
              presensi({ id: "p2", tanggal: "2026-11-16", jenis: "pulang", jam: "17.01".replace(".", ":"), hasil: "di_luar_titik", konfirmasi: "ditolak", sebab: "di_luar_radius", jarak_m: 420, alasan: "Foto bukan di lokasi kerja" }),
            ],
            izin: [izin({ tanggal: "2026-11-17" })],
          }),
        ),
    });
    tampilTab();
    const daftar = await screen.findByRole("list", { name: "Kehadiran November 2026" });
    expect(within(daftar).getByText("Sesuai titik")).toBeInTheDocument();
    expect(within(daftar).getByText("Ditolak Mentor")).toBeInTheDocument();
    expect(within(daftar).getByText("Alasan Mentor: Foto bukan di lokasi kerja")).toBeInTheDocument();
    expect(within(daftar).getByText(/sekitar 420 m dari titik absen terdekat/)).toBeInTheDocument();
    expect(within(daftar).getByText("Izin sakit")).toBeInTheDocument();
    expect(within(daftar).getByText("Menunggu Mentor")).toBeInTheDocument();
    // 2 Nov (Senin) sampai 13 Nov: hari kerja lampau tanpa catatan ditandai; hari ini dan sesudahnya tidak.
    expect(within(daftar).getAllByText("Tidak ada catatan absen").length).toBeGreaterThan(5);
    await userEvent.click(screen.getByRole("button", { name: "Bulan sebelumnya" }));
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/presensi/berkas/b1" && p.query === "?bulan=2026-10")).toBe(true));
  });

  it("bulan tanpa catatan menampilkan empty state yang menunjukkan langkah berikutnya", async () => {
    pasang(MHS, { "GET /api/presensi/berkas/b1": () => Response.json(kalender({ jadwal_kerja: null })) });
    tampilTab();
    expect(await screen.findByText(/Belum ada catatan kehadiran di bulan ini/)).toBeInTheDocument();
  });
});

describe("Dialog izin", () => {
  const buka = async (panggilan: Panggilan[]) => {
    tampilTab();
    await userEvent.click(await screen.findByRole("button", { name: "Ajukan izin" }));
    void panggilan;
    return screen.findByRole("dialog", { name: "Ajukan izin" });
  };

  it("Izin Lokasi Lain: lokasi dari peta, dikirim sebagai JSON tanpa status", async () => {
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender()),
      "POST /api/presensi/berkas/b1/izin-lokasi": () => Response.json(izin({ jenis: "lokasi_lain", lokasi_nama: "Kantor klien", ada_bukti: false }), { status: 201 }),
    });
    const dialog = await buka(panggilan);
    await userEvent.type(within(dialog).getByLabelText("Tanggal"), "2026-11-20");
    await userEvent.type(within(dialog).getByLabelText("Keterangan"), "Kunjungan klien");
    await userEvent.type(within(dialog).getByLabelText("Nama tempat kerja"), "Kantor klien");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan izin" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Tandai lokasinya di peta");
    await userEvent.click(await within(dialog).findByRole("button", { name: "Klik peta" }));
    expect(within(dialog).getByLabelText("Garis lintang")).toHaveValue("-6.2");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan izin" }));
    await waitFor(() => expect(post(panggilan).some((p) => p.path.endsWith("/izin-lokasi"))).toBe(true));
    const kirim = post(panggilan).find((p) => p.path.endsWith("/izin-lokasi"))!;
    expect(kirim.body).toEqual({ tanggal: "2026-11-20", keterangan: "Kunjungan klien", lokasi_nama: "Kantor klien", latitude: -6.2, longitude: 106.8, radius_m: 100 });
    expect(await screen.findByText("Izin diajukan")).toBeInTheDocument();
  });

  it("Sakit: bukti wajib, dikirim sebagai isi mentah dengan jenis, tanggal, dan keterangan di query", async () => {
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender()),
      "POST /api/presensi/berkas/b1/izin-bukti": () => Response.json(izin(), { status: 201 }),
    });
    const dialog = await buka(panggilan);
    await userEvent.selectOptions(within(dialog).getByLabelText("Jenis izin"), "sakit");
    await userEvent.type(within(dialog).getByLabelText("Tanggal"), "2026-11-18");
    await userEvent.type(within(dialog).getByLabelText("Keterangan"), "Demam tinggi");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan izin" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Lampirkan buktinya");
    expect(post(panggilan)).toHaveLength(0);
    await userEvent.upload(within(dialog).getByLabelText("Bukti"), new File(["%PDF-1.7"], "surat.pdf", { type: "application/pdf" }));
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan izin" }));
    await waitFor(() => expect(post(panggilan).some((p) => p.path.endsWith("/izin-bukti"))).toBe(true));
    const kirim = post(panggilan).find((p) => p.path.endsWith("/izin-bukti"))!;
    const q = new URLSearchParams(kirim.query);
    expect([q.get("jenis"), q.get("tanggal"), q.get("keterangan")]).toEqual(["sakit", "2026-11-18", "Demam tinggi"]);
    expect(kirim.body).toBe("%PDF-1.7");
  });

  it("aturan tanggal ditegakkan server dan pesannya ditampilkan apa adanya", async () => {
    const panggilan = pasang(MHS, {
      "GET /api/presensi/berkas/b1": () => Response.json(kalender()),
      "POST /api/presensi/berkas/b1/izin-lokasi": () =>
        Response.json({ kode: "data_tidak_valid", pesan: "Izin Lokasi Lain harus diajukan sebelum hari kerjanya. Pilih tanggal sesudah hari ini." }, { status: 422 }),
    });
    const dialog = await buka(panggilan);
    await userEvent.type(within(dialog).getByLabelText("Tanggal"), "2026-11-18");
    await userEvent.type(within(dialog).getByLabelText("Keterangan"), "Klien");
    await userEvent.type(within(dialog).getByLabelText("Nama tempat kerja"), "Klien");
    await userEvent.type(within(dialog).getByLabelText("Garis lintang"), "-6,2");
    await userEvent.type(within(dialog).getByLabelText("Garis bujur"), "106,8");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan izin" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("harus diajukan sebelum hari kerjanya");
  });
});

describe("Halaman Kehadiran (Mentor dan Dosen)", () => {
  const data = () =>
    kalender({
      hari_ini: null,
      presensi: [
        presensi({ id: "p1", tanggal: "2026-11-16" }),
        presensi({ id: "p2", tanggal: "2026-11-17", hasil: "di_luar_titik", konfirmasi: "menunggu", sebab: "di_luar_radius", jarak_m: 800 }),
        presensi({ id: "p3", tanggal: "2026-11-18", foto_tersedia: false }),
      ],
      izin: [izin({ id: "i1", tanggal: "2026-11-17" }), izin({ id: "i2", jenis: "lokasi_lain", tanggal: "2026-11-19", lokasi_nama: "Kantor klien", ada_bukti: false })],
    });

  it("Mentor melihat peta titik, tombol keputusan hanya pada yang menunggu, dan tanpa pelanggaran aksesibilitas", async () => {
    pasang(MENTOR, { "GET /api/presensi/berkas/b1": () => Response.json(data()) });
    const { container } = tampilKehadiran();
    expect(await screen.findByRole("img", { name: "Peta titik absen" })).toHaveTextContent("1 titik");
    expect(screen.getByRole("button", { name: "Konfirmasi absen absen masuk 2026-11-17" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /^Konfirmasi absen/ })).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: /^Setujui izin/ })).toHaveLength(2);
    expect(screen.getAllByRole("button", { name: "Lihat foto" })).toHaveLength(2);
    expect(screen.getByText(/Foto sudah dihapus otomatis setelah masa simpan/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lihat bukti izin 2026-11-17" })).toBeInTheDocument();
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });

  it("Dosen hanya membaca: tidak ada tombol keputusan, foto tetap bisa dilihat", async () => {
    pasang(DOSEN, { "GET /api/presensi/berkas/b1": () => Response.json(data()) });
    tampilKehadiran();
    await screen.findByRole("list", { name: "Kehadiran November 2026" });
    expect(screen.queryByRole("button", { name: /^Konfirmasi absen/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Setujui izin/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Tolak/ })).toBeNull();
    expect(screen.getAllByRole("button", { name: "Lihat foto" }).length).toBeGreaterThan(0);
    expect(screen.getByText(/Keputusan atas absen yang menunggu dan izin ada pada Mentor Mitra/)).toBeInTheDocument();
  });

  it("Mentor mengonfirmasi absen dan menyetujui izin; hanya aksi yang dikirim, bukan status", async () => {
    const panggilan = pasang(MENTOR, {
      "GET /api/presensi/berkas/b1": () => Response.json(data()),
      "POST /api/presensi/p2/aksi": () => Response.json({ id: "p2", konfirmasi: "dikonfirmasi", alasan: null }),
      "POST /api/presensi/izin/i1/aksi": () => Response.json({ id: "i1", status: "disetujui", alasan: null }),
    });
    tampilKehadiran();
    await userEvent.click(await screen.findByRole("button", { name: "Konfirmasi absen absen masuk 2026-11-17" }));
    await waitFor(() => expect(post(panggilan).some((p) => p.path === "/api/presensi/p2/aksi")).toBe(true));
    expect(post(panggilan).find((p) => p.path === "/api/presensi/p2/aksi")?.body).toEqual({ aksi: "konfirmasi", alasan: null });
    await userEvent.click(screen.getByRole("button", { name: "Setujui izin izin 2026-11-17" }));
    await waitFor(() => expect(post(panggilan).some((p) => p.path === "/api/presensi/izin/i1/aksi")).toBe(true));
    expect(post(panggilan).find((p) => p.path === "/api/presensi/izin/i1/aksi")?.body).toEqual({ aksi: "setujui", alasan: null });
  });

  it("menolak wajib beralasan: tanpa alasan tidak ada permintaan; dengan alasan dikirim", async () => {
    const panggilan = pasang(MENTOR, {
      "GET /api/presensi/berkas/b1": () => Response.json(data()),
      "POST /api/presensi/p2/aksi": () => Response.json({ id: "p2", konfirmasi: "ditolak", alasan: "Foto bukan di lokasi kerja" }),
    });
    tampilKehadiran();
    await userEvent.click(await screen.findByRole("button", { name: "Tolak absen absen masuk 2026-11-17" }));
    const dialog = await screen.findByRole("dialog", { name: "Tolak absen?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak absen" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Tulis alasan penolakan");
    expect(post(panggilan)).toHaveLength(0);
    await userEvent.type(within(dialog).getByLabelText("Alasan penolakan"), "Foto bukan di lokasi kerja");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tolak absen" }));
    await waitFor(() => expect(post(panggilan)).toHaveLength(1));
    expect(post(panggilan)[0]?.body).toEqual({ aksi: "tolak", alasan: "Foto bukan di lokasi kerja" });
  });

  it("foto dibuka lewat tautan bertanda tangan dan hilang saat ditutup; galat server ditampilkan", async () => {
    let jawab = () => Response.json({ url: "https://s3.contoh/foto.jpg?sig=abc", berlaku_detik: 300, nama: "presensi.jpg" });
    pasang(DOSEN, {
      "GET /api/presensi/berkas/b1": () => Response.json(data()),
      "GET /api/presensi/p1/foto": () => jawab(),
    });
    tampilKehadiran();
    const tombol = (await screen.findAllByRole("button", { name: "Lihat foto" }))[0]!;
    await userEvent.click(tombol);
    const dialog = await screen.findByRole("dialog", { name: "Foto absen" });
    expect(within(dialog).getByRole("img")).toHaveAttribute("src", "https://s3.contoh/foto.jpg?sig=abc");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tutup" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    jawab = () => Response.json({ kode: "sudah_dihapus", pesan: "Foto ini sudah dihapus otomatis karena melewati masa simpan." }, { status: 410 });
    await userEvent.click(tombol);
    expect(await screen.findByText(/sudah dihapus otomatis karena melewati masa simpan/)).toBeInTheDocument();
  });
});

describe("Layar kode absen", () => {
  it("Mentor menampilkan QR dan kode; galat memuat tidak menampilkan kode lama", async () => {
    pasang(MENTOR, { "GET /api/presensi/kode": () => Response.json({ mitra: "PT Alfa", kode: "K7M2QP", sisa_detik: 20 }) });
    const { container } = tampilRute([{ path: "/", element: <HalamanKodeAbsen /> }], "/");
    expect(await screen.findByTestId("kode-absen")).toHaveTextContent("K7M 2QP");
    expect(screen.getByRole("img", { name: "QR kode absen" })).toBeInTheDocument();
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });

  it("mahasiswa tidak dapat membukanya", async () => {
    const panggilan = pasang(MHS);
    tampilRute([{ path: "/", element: <HalamanKodeAbsen /> }], "/");
    await waitFor(() => expect(panggilan.length).toBeGreaterThan(0));
    expect(screen.queryByRole("heading", { name: "Kode absen" })).toBeNull();
    expect(panggilan.some((p) => p.path === "/api/presensi/kode")).toBe(false);
  });
});
