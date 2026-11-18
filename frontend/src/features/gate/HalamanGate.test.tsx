import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type Panggilan } from "../../test-utils";
import { HalamanGate } from "./HalamanGate";

const saya = (peran: string, menu = ["berkas", "gate"]) => ({ ...SAYA_STAF, nama: peran, peran: [{ peran, cakupan: { jenis: "global" } }], menu });
const BIRO = saya("staf_biro_immersion");
const WR = saya("wr_akademik");
const REKTOR = saya("rektor");
const DEKAN = { ...saya("dekan"), peran: [{ peran: "dekan", cakupan: { jenis: "fakultas", fakultas: "FST" } }] };

function paket(ubah: Record<string, unknown> = {}) {
  return {
    id: "p1",
    jenis: "eligibility",
    periode_id: "per1",
    periode: "Immersion 2027",
    susulan: false,
    status: "disusun",
    nomor_sk: null,
    catatan_biro: null,
    peran_penetap: null,
    disusun_oleh: "Staf Biro",
    disusun_pada: "2026-11-10T03:00:00Z",
    jumlah_berkas: 2,
    ...ubah,
  };
}
const PERIODE = [{ id: "per1", nama: "Immersion 2027", status: "direncanakan", tanggal_buka: "2027-01-11", tanggal_tutup: "2028-01-07" }];
const KONFIGURASI = {
  konfigurasi: [
    { jenis: "eligibility", peran_penetap: "rektor", diubah_pada: "2026-11-01T03:00:00Z" },
    { jenis: "placement", peran_penetap: "rektor", diubah_pada: "2026-11-01T03:00:00Z" },
  ],
};
const HASIL = {
  paket: { ...paket(), berkas: [], catatan_dekan: [], belum_tersedia: [] },
  tidak_layak: [
    { berkas_id: "b9", mahasiswa: "Citra Dewi", nim: "2026009", status: "diajukan", alasan: ["berstatus Diajukan; berkas harus Eligible", "IPK 2,95 kurang dari minimum 3,00"] },
  ],
};

function pasang(sayaIni: object, daftar: object[], ekstra = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(sayaIni),
    "GET /api/gate/paket": () => Response.json({ paket: daftar }),
    "GET /api/gate/konfigurasi": () => Response.json(KONFIGURASI),
    "GET /api/periode": () => Response.json(PERIODE),
    ...ekstra,
  });
}
const tampil = () =>
  tampilRute(
    [
      { path: "/", element: <p>Beranda</p> },
      { path: "/modul/gate", element: <HalamanGate /> },
      { path: "/modul/gate/paket/:id", element: <p>Rincian paket</p> },
    ],
    "/modul/gate",
  );
const kirim = (p: Panggilan[], metode: string) => p.filter((x) => x.metode === metode);

afterEach(() => vi.unstubAllGlobals());

describe("Halaman Gate: daftar paket menurut peran", () => {
  it("Biro: tab Paket dan Penetap gate, tombol Susun paket, dan paket yang menunggu Biro ditandai", async () => {
    pasang(BIRO, [paket(), paket({ id: "p2", status: "diajukan", peran_penetap: "rektor", jenis: "placement" })]);
    tampil();
    expect(await screen.findByRole("heading", { name: "Gate", level: 1 })).toBeInTheDocument();
    expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Paket", "Penetap gate"]);
    expect(await screen.findByRole("button", { name: "Susun paket" })).toBeInTheDocument();
    const daftar = await screen.findByRole("list", { name: "Daftar paket gate" });
    const baris = within(daftar).getAllByRole("listitem");
    expect(baris).toHaveLength(2);
    expect(within(baris[0]!).getByText("Menunggu Anda")).toBeInTheDocument(); // disusun: langkah Biro
    expect(within(baris[0]!).getByText("Disusun")).toBeInTheDocument(); // status: ikon + teks
    expect(within(baris[1]!).queryByText("Menunggu Anda")).toBeNull(); // diajukan: langkah WR Akademik
    expect(within(baris[1]!).getByText("Diajukan")).toBeInTheDocument();
  });

  it("WR Akademik: tanpa tombol Susun paket, dan paket diajukan menunggu WR", async () => {
    pasang(WR, [paket({ status: "diajukan", peran_penetap: "rektor" })]);
    tampil();
    const baris = await screen.findByRole("listitem");
    expect(within(baris).getByText("Menunggu Anda")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Susun paket" })).toBeNull();
  });

  it("Rektor menunggu paket direkomendasikan; paket ditetapkan menampilkan nomor SK tanpa penanda", async () => {
    pasang(REKTOR, [
      paket({ id: "p1", status: "direkomendasikan", peran_penetap: "rektor" }),
      paket({ id: "p2", status: "ditetapkan", peran_penetap: "rektor", nomor_sk: "SK/GATE-ELIG/2026/0001" }),
    ]);
    tampil();
    const baris = await screen.findAllByRole("listitem");
    expect(within(baris[0]!).getByText("Menunggu Anda")).toBeInTheDocument();
    expect(within(baris[1]!).queryByText("Menunggu Anda")).toBeNull();
    expect(within(baris[1]!).getByText(/SK\/GATE-ELIG\/2026\/0001/)).toBeInTheDocument();
    expect(within(baris[1]!).getByText("Ditetapkan")).toBeInTheDocument();
  });

  it("keadaan kosong menunjukkan aksi berikutnya menurut peran", async () => {
    pasang(BIRO, []);
    const { unmount } = tampil();
    expect(await screen.findByText(/Susun paket gate dari berkas yang memenuhi kriteria/)).toBeInTheDocument();
    unmount();
    pasang(DEKAN, []);
    tampil();
    expect(await screen.findByText(/setelah Biro Immersion menyusun dan mengajukannya/)).toBeInTheDocument();
  });

  it("peran di luar gate melihat penjelasan akses, bukan daftar", async () => {
    pasang(saya("mahasiswa", ["berkas"]), []);
    tampil();
    expect(await screen.findByText("Anda tidak memiliki akses ke halaman ini")).toBeInTheDocument();
    expect(screen.queryByRole("tab")).toBeNull();
  });

  it("galat server pada daftar ditampilkan dengan pesannya", async () => {
    pasang(BIRO, [], { "GET /api/gate/paket": () => Response.json({ kode: "dilarang", pesan: "Peran Anda tidak memiliki izin." }, { status: 403 }) });
    tampil();
    expect(await screen.findByText("Peran Anda tidak memiliki izin.")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(BIRO, [paket()]);
    const { container } = tampil();
    await screen.findByRole("list", { name: "Daftar paket gate" });
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});

describe("Susun paket", () => {
  it("mengirim hanya jenis, periode, dan susulan, lalu menampilkan berkas yang belum masuk beserta alasannya", async () => {
    const panggilan = pasang(BIRO, [], { "POST /api/gate/paket": () => Response.json(HASIL) });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Susun paket" }));
    const dialog = await screen.findByRole("dialog", { name: "Susun paket gate" });
    await within(dialog).findByRole("option", { name: "Immersion 2027" });
    // Tanpa periode: ditahan di klien dengan penjelasan.
    await userEvent.click(within(dialog).getByRole("button", { name: "Susun paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Pilih periode");
    expect(kirim(panggilan, "POST")).toHaveLength(0);

    await userEvent.selectOptions(within(dialog).getByLabelText("Periode"), "per1");
    await userEvent.click(within(dialog).getByRole("button", { name: "Susun paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]).toMatchObject({ path: "/api/gate/paket", body: { jenis: "eligibility", periode_id: "per1", susulan: false } });
    expect(Object.keys(kirim(panggilan, "POST")[0]!.body as object).sort()).toEqual(["jenis", "periode_id", "susulan"]);

    const hasil = await screen.findByRole("region", { name: "Paket disusun" });
    expect(within(hasil).getByText("Belum masuk paket (1)")).toBeInTheDocument();
    const daftar = within(hasil).getByRole("list", { name: "Berkas belum masuk paket" });
    expect(within(daftar).getByText(/Citra Dewi/)).toBeInTheDocument();
    expect(within(daftar).getByText("IPK 2,95 kurang dari minimum 3,00")).toBeInTheDocument();
    expect(within(hasil).getByRole("link", { name: "Buka paket" })).toHaveAttribute("href", "/modul/gate/paket/p1");
  });

  it("jenis Placement dan paket susulan ikut terkirim", async () => {
    const panggilan = pasang(BIRO, [], { "POST /api/gate/paket": () => Response.json(HASIL) });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Susun paket" }));
    const dialog = await screen.findByRole("dialog");
    await within(dialog).findByRole("option", { name: "Immersion 2027" });
    await userEvent.selectOptions(within(dialog).getByLabelText("Jenis gate"), "placement");
    await userEvent.selectOptions(within(dialog).getByLabelText("Periode"), "per1");
    await userEvent.click(within(dialog).getByRole("checkbox", { name: /Paket susulan/ }));
    await userEvent.click(within(dialog).getByRole("button", { name: "Susun paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ jenis: "placement", periode_id: "per1", susulan: true });
  });

  it("penolakan server ditampilkan di dialog dengan pesan yang menjelaskan", async () => {
    pasang(BIRO, [], {
      "POST /api/gate/paket": () =>
        Response.json({ kode: "konflik", pesan: "Paket utama untuk gate dan periode ini sudah ada (status disusun)." }, { status: 409 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Susun paket" }));
    const dialog = await screen.findByRole("dialog");
    await within(dialog).findByRole("option", { name: "Immersion 2027" });
    await userEvent.selectOptions(within(dialog).getByLabelText("Periode"), "per1");
    await userEvent.click(within(dialog).getByRole("button", { name: "Susun paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Paket utama untuk gate dan periode ini sudah ada");
  });
});

describe("Penetap gate", () => {
  it("Rektor mengubah penetap dan hanya perubahan itu yang dikirim", async () => {
    const panggilan = pasang(REKTOR, [], {
      "PUT /api/gate/konfigurasi/placement": () =>
        Response.json({ konfigurasi: [KONFIGURASI.konfigurasi[0], { ...KONFIGURASI.konfigurasi[1], peran_penetap: "wr_akademik" }] }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Penetap gate" }));
    const simpan = await screen.findByRole("button", { name: "Simpan penetap" });
    expect(simpan).toBeDisabled(); // belum ada perubahan
    await userEvent.selectOptions(screen.getByLabelText("Penetap Gate Placement"), "wr_akademik");
    await userEvent.click(simpan);
    await waitFor(() => expect(kirim(panggilan, "PUT")).toHaveLength(1));
    expect(kirim(panggilan, "PUT")[0]).toMatchObject({ path: "/api/gate/konfigurasi/placement", body: { peran_penetap: "wr_akademik" } });
    expect(await screen.findByText("Penetap gate disimpan")).toBeInTheDocument();
  });

  it("peran lain hanya membaca: tanpa pilihan dan tanpa tombol simpan", async () => {
    pasang(WR, []);
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Penetap gate" }));
    const daftar = await screen.findByRole("list", { name: "Penetap per gate" });
    expect(within(daftar).getAllByText("Rektor")).toHaveLength(2);
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("button", { name: "Simpan penetap" })).toBeNull();
    expect(screen.getByText("Hanya Rektor yang dapat mengubah penetap gate.")).toBeInTheDocument();
  });

  it("penolakan server saat menyimpan ditampilkan", async () => {
    pasang(REKTOR, [], {
      "PUT /api/gate/konfigurasi/eligibility": () => Response.json({ kode: "dilarang", pesan: "Hanya Rektor yang dapat mengubah penetap gate." }, { status: 403 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("tab", { name: "Penetap gate" }));
    await userEvent.selectOptions(await screen.findByLabelText("Penetap Gate Eligibility"), "wr_akademik");
    await userEvent.click(screen.getByRole("button", { name: "Simpan penetap" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Hanya Rektor yang dapat mengubah penetap gate.");
  });
});
