import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_KAPRODI, SAYA_STAF } from "../../test-utils";
import { HalamanMatching } from "./HalamanMatching";

const SAYA_PIC = { ...SAYA_STAF, nama: "PIC Alfa", peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", mitra_id: "m1" } }], menu: ["mitra", "matching", "pelaksanaan"] };
const SAYA_KEPALA = { ...SAYA_STAF, nama: "Kepala Biro", peran: [{ peran: "kepala_biro_immersion", cakupan: { jenis: "global" } }], menu: ["berkas", "matching"] };
const SAYA_MHS = { ...SAYA_STAF, nama: "Ani", peran: [{ peran: "mahasiswa", cakupan: { jenis: "global" } }], menu: ["berkas"] };
const STAF = { ...SAYA_STAF, menu: ["berkas", "matching"] };
const KAPRODI = { ...SAYA_KAPRODI, menu: ["berkas", "program", "matching"] };

function berkas(ubah: Record<string, unknown> = {}) {
  return {
    id: "b1",
    mahasiswa: "Ani Lestari",
    nim: "2026001",
    prodi: "Informatika",
    skema: "Internship/Co-op",
    jumlah_preferensi: 2,
    status_sejak: "2026-11-10T03:00:00Z",
    lowongan: "Analis Data",
    mitra: "PT Alfa",
    catatan_cpl: null,
    la_status: "ttd_mitra",
    la_giliran: "kaprodi",
    ...ubah,
  };
}
const HALAMAN = (b: object[]) => ({ berkas: b, total: b.length, halaman: 1, ukuran: 20 });
type PerTahap = Partial<Record<"shortlist" | "penetapan" | "la", object | Response>>;

/** Server palsu: jawaban antrean mengikuti parameter `tahap`, seperti server sungguhan. */
function pasang(saya: object, perTahap: PerTahap, ekstra = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(saya),
    "GET /api/matching/berkas": (req) => {
      const tahap = (new URL(req.url).searchParams.get("tahap") ?? "shortlist") as keyof PerTahap;
      const isi = perTahap[tahap] ?? HALAMAN([]);
      return isi instanceof Response ? isi : Response.json(isi);
    },
    ...ekstra,
  });
}
const tampil = () =>
  tampilRute(
    [
      { path: "/", element: <p>Beranda</p> },
      { path: "/modul/matching", element: <HalamanMatching /> },
    ],
    "/modul/matching",
  );
const namaTab = () => screen.getAllByRole("tab").map((t) => t.textContent);

afterEach(() => vi.unstubAllGlobals());

describe("Halaman Matching: tab menurut peran", () => {
  it("Staf: tiga tab, shortlist lebih dulu, dan tahap yang diminta mengikuti tab", async () => {
    const panggilan = pasang(STAF, { shortlist: HALAMAN([berkas({ lowongan: null, mitra: null })]), penetapan: HALAMAN([berkas()]) });
    tampil();
    expect(await screen.findByRole("heading", { level: 1, name: "Matching" })).toBeInTheDocument();
    expect(namaTab()).toEqual(["Menunggu shortlist", "Menunggu penetapan", "Learning Agreement"]);
    const daftar = await screen.findByRole("list", { name: "Berkas menunggu shortlist" });
    expect(within(daftar).getByText("2 preferensi dipilih · menunggu sejak 10 Nov 2026")).toBeInTheDocument();
    expect(within(daftar).getByRole("link", { name: "Pilih lowongan untuk Ani Lestari" })).toHaveAttribute("href", "/modul/berkas/b1");
    expect(panggilan.find((p) => p.path === "/api/matching/berkas")!.query).toContain("tahap=shortlist");

    await userEvent.click(screen.getByRole("tab", { name: "Menunggu penetapan" }));
    const penetapan = await screen.findByRole("list", { name: "Berkas menunggu penetapan penempatan" });
    expect(within(penetapan).getByText(/Diterima di Analis Data \(PT Alfa\)/)).toBeInTheDocument();
    expect(within(penetapan).getByText("CPL belum dicatat")).toBeInTheDocument();
    // Staf tidak menetapkan dan tidak mencatat CPL: hanya membuka berkas.
    expect(within(penetapan).getByRole("link", { name: "Buka berkas Ani Lestari" })).toBeInTheDocument();
    expect(panggilan.some((p) => p.query.includes("tahap=penetapan"))).toBe(true);
  });

  it("Kaprodi: tab penetapan dan LA saja; berkas tanpa catatan mengajak mencatat CPL", async () => {
    const panggilan = pasang(KAPRODI, {
      penetapan: HALAMAN([berkas(), berkas({ id: "b2", mahasiswa: "Budi Hartono", catatan_cpl: true })]),
      la: HALAMAN([berkas()]),
    });
    tampil();
    await screen.findByRole("heading", { level: 1, name: "Matching" });
    expect(namaTab()).toEqual(["Menunggu penetapan", "Learning Agreement"]);
    const baris = within(await screen.findByRole("list", { name: "Berkas menunggu penetapan penempatan" })).getAllByRole("listitem");
    expect(within(baris[0]!).getByText("CPL belum dicatat")).toBeInTheDocument();
    expect(within(baris[0]!).getByRole("link", { name: "Catat CPL Ani Lestari" })).toHaveAttribute("href", "/modul/berkas/b1");
    expect(within(baris[1]!).getByText("CPL sesuai")).toBeInTheDocument();
    expect(within(baris[1]!).getByRole("link", { name: "Buka berkas Budi Hartono" })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("tab", { name: "Learning Agreement" }));
    const la = await screen.findByRole("list", { name: "Learning Agreement menunggu tanda tangan" });
    expect(within(la).getByText("Giliran Anda menandatangani")).toBeInTheDocument();
    expect(within(la).getByRole("link", { name: "Tanda tangani LA Ani Lestari" })).toBeInTheDocument();
    expect(panggilan.some((p) => p.query.includes("tahap=la"))).toBe(true);
    // Kaprodi tidak pernah meminta tahap shortlist.
    expect(panggilan.some((p) => p.query.includes("tahap=shortlist"))).toBe(false);
  });

  it("Kepala Biro: berkas dengan CPL sesuai mengajak menetapkan penempatan", async () => {
    pasang(SAYA_KEPALA, { shortlist: HALAMAN([]), penetapan: HALAMAN([berkas({ catatan_cpl: true })]) });
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Menunggu penetapan" }));
    expect(await screen.findByRole("link", { name: "Tetapkan penempatan Ani Lestari" })).toBeInTheDocument();
    expect(screen.getByText("CPL sesuai")).toBeInTheDocument();
  });

  it("PIC Mitra: tab Kandidat dan LA, dan tidak meminta tahap penetapan atau shortlist", async () => {
    const panggilan = pasang(
      SAYA_PIC,
      { la: HALAMAN([berkas({ la_status: "ttd_mahasiswa", la_giliran: "pic_mitra" })]) },
      { "GET /api/matching/kandidat": () => Response.json({ kandidat: [] }) },
    );
    tampil();
    await screen.findByRole("heading", { level: 1, name: "Matching" });
    expect(namaTab()).toEqual(["Kandidat", "Learning Agreement"]);
    expect(await screen.findByText("Belum ada kandidat untuk lowongan Anda")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("tab", { name: "Learning Agreement" }));
    expect(await screen.findByText("Giliran Anda menandatangani")).toBeInTheDocument();
    expect(panggilan.some((p) => p.query.includes("tahap=penetapan") || p.query.includes("tahap=shortlist"))).toBe(false);
  });

  it("tiap tab punya empty state yang menunjuk langkah berikutnya", async () => {
    pasang(STAF, {});
    tampil();
    expect(await screen.findByText("Tidak ada berkas yang menunggu shortlist")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("tab", { name: "Menunggu penetapan" }));
    expect(await screen.findByText("Tidak ada berkas yang menunggu penetapan")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("tab", { name: "Learning Agreement" }));
    expect(await screen.findByText("Tidak ada Learning Agreement yang menunggu")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kembali ke Beranda" })).toHaveAttribute("href", "/");
  });

  it("peran tanpa modul Matching: halaman tidak tersedia, tanpa memanggil antrean", async () => {
    const panggilan = pasang(SAYA_MHS, {});
    tampil();
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
    expect(screen.queryByRole("tab")).toBeNull();
    expect(panggilan.some((p) => p.path === "/api/matching/berkas")).toBe(false);
  });

  it("galat server ditampilkan apa adanya", async () => {
    pasang(KAPRODI, { penetapan: Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin untuk aksi ini. Hubungi Biro IT bila seharusnya Anda memilikinya." }, { status: 403 }) });
    tampil();
    expect(await screen.findByRole("alert")).toHaveTextContent("Hubungi Biro IT");
  });

  it("paginasi muncul bila berkas melebihi satu halaman", async () => {
    pasang(KAPRODI, { penetapan: { berkas: [berkas()], total: 45, halaman: 1, ukuran: 20 } });
    tampil();
    expect(await screen.findByText("Halaman 1 dari 3 · 45 berkas")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Halaman sebelumnya" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Halaman berikutnya" })).toBeEnabled();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(STAF, { shortlist: HALAMAN([berkas()]) });
    const { container } = tampil();
    await screen.findByText("Ani Lestari");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});
