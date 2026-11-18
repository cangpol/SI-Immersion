import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, SAYA_STAF, type Panggilan } from "../../test-utils";
import { HalamanPaketGate } from "./HalamanPaketGate";

const saya = (peran: string) => ({ ...SAYA_STAF, nama: peran, peran: [{ peran, cakupan: { jenis: "global" } }], menu: ["berkas", "gate"] });
const BIRO = saya("staf_biro_immersion");
const WR = saya("wr_akademik");
const REKTOR = saya("rektor");
const DEKAN = { ...saya("dekan"), peran: [{ peran: "dekan", cakupan: { jenis: "fakultas", fakultas: "FST" } }] };

const BERKAS = [
  { berkas_id: "b1", mahasiswa: "Ani Lestari", nim: "2026001", prodi: "Informatika", fakultas: "FST", status_saat_disusun: "eligible", status_kini: "eligible", dicoret: false, alasan_coret: null },
  { berkas_id: "b2", mahasiswa: "Budi Santoso", nim: "2026002", prodi: "Manajemen", fakultas: "FEB", status_saat_disusun: "eligible", status_kini: "eligible", dicoret: false, alasan_coret: null },
];

function detail(ubah: Record<string, unknown> = {}) {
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
    berkas: BERKAS,
    catatan_dekan: [],
    belum_tersedia: [],
    ...ubah,
  };
}

function pasang(sayaIni: object, paket: object, ekstra = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(sayaIni),
    "GET /api/gate/paket/p1": () => Response.json(paket),
    ...ekstra,
  });
}
const tampil = () =>
  tampilRute(
    [
      { path: "/modul/gate", element: <p>Daftar gate</p> },
      { path: "/modul/gate/paket/:id", element: <HalamanPaketGate /> },
    ],
    "/modul/gate/paket/p1",
  );
const kirim = (p: Panggilan[], metode: string) => p.filter((x) => x.metode === metode);
const tombol = () => screen.queryAllByRole("button").map((b) => b.textContent);

afterEach(() => vi.unstubAllGlobals());

describe("Paket gate: tampilan", () => {
  it("memuat kepala paket, penetap, nomor SK, dan isi paket dengan status berupa ikon dan teks", async () => {
    pasang(BIRO, detail({ status: "diajukan", peran_penetap: "rektor", catatan_biro: "Mohon diproses cepat." }));
    tampil();
    expect(await screen.findByRole("heading", { name: "Gate Eligibility · Immersion 2027" })).toBeInTheDocument();
    const kepala = screen.getByRole("region", { name: /Gate Eligibility/ });
    expect(within(kepala).getAllByText("Diajukan").length).toBeGreaterThan(0);
    expect(within(kepala).getByText("Rektor")).toBeInTheDocument();
    expect(within(kepala).getByText("Terbit saat ditetapkan")).toBeInTheDocument();
    expect(within(kepala).getByText("Mohon diproses cepat.")).toBeInTheDocument();
    const tabel = screen.getByRole("table");
    expect(within(tabel).getByRole("link", { name: "Ani Lestari" })).toHaveAttribute("href", "/modul/berkas/b1");
    expect(within(tabel).getAllByText("Menunggu keputusan")).toHaveLength(2);
  });

  it("butir yang datanya belum ada (KRS, biaya) ditampilkan apa adanya", async () => {
    pasang(BIRO, detail({ jenis: "placement", belum_tersedia: ["KRS paket Immersion belum tersedia.", "Status biaya belum tersedia."] }));
    tampil();
    const daftar = await screen.findByRole("list", { name: "Belum tersedia" });
    expect(within(daftar).getAllByRole("listitem")).toHaveLength(2);
  });

  it("paket ditetapkan: berkas lolos, berkas dicoret berikut alasannya, dan catatan Dekan", async () => {
    pasang(
      REKTOR,
      detail({
        status: "ditetapkan",
        peran_penetap: "rektor",
        nomor_sk: "SK/GATE-ELIG/2026/0001",
        berkas: [BERKAS[0], { ...BERKAS[1], dicoret: true, alasan_coret: "Dokumen belum lengkap", status_kini: "tidak_lolos" }],
        catatan_dekan: [{ fakultas: "FST", isi: "FST siap.", dibuat_oleh: "Dekan FST", dibuat_pada: "2026-11-11T03:00:00Z" }],
      }),
    );
    tampil();
    expect(await screen.findByText("SK/GATE-ELIG/2026/0001")).toBeInTheDocument();
    const tabel = screen.getByRole("table");
    expect(within(tabel).getByText("Lolos")).toBeInTheDocument();
    expect(within(tabel).getByText("Dicoret")).toBeInTheDocument();
    expect(within(tabel).getByText("Dokumen belum lengkap")).toBeInTheDocument();
    expect(within(tabel).getByText("Tidak lolos")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Catatan Dekan" })).toBeInTheDocument();
    expect(screen.getByText("FST siap.")).toBeInTheDocument();
  });

  it("paket yang tidak ada: pesan server ditampilkan", async () => {
    pasang(BIRO, {}, { "GET /api/gate/paket/p1": () => Response.json({ kode: "tidak_ditemukan", pesan: "Paket gate tidak ditemukan. Periksa kembali nomor paketnya." }, { status: 404 }) });
    tampil();
    expect(await screen.findByText("Paket gate tidak ditemukan. Periksa kembali nomor paketnya.")).toBeInTheDocument();
  });

  it("tidak melanggar aksesibilitas", async () => {
    pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }));
    const { container } = tampil();
    await screen.findByRole("table");
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]); // kontras dicek di kontras.test.ts
  });
});

describe("Paket gate: tombol menurut peran dan status", () => {
  it("Biro pada paket disusun: hanya Ajukan paket", async () => {
    pasang(BIRO, detail());
    tampil();
    await screen.findByRole("button", { name: "Ajukan paket" });
    expect(tombol()).toEqual(["Ajukan paket"]);
  });

  it("WR Akademik pada paket diajukan (penetap Rektor): Rekomendasikan dan Kembalikan", async () => {
    pasang(WR, detail({ status: "diajukan", peran_penetap: "rektor" }));
    tampil();
    await screen.findByRole("button", { name: "Rekomendasikan" });
    expect(tombol()).toEqual(["Rekomendasikan", "Kembalikan"]);
  });

  it("WR Akademik sebagai penetap pada paket diajukan: Tetapkan, bukan Rekomendasikan", async () => {
    pasang(WR, detail({ status: "diajukan", peran_penetap: "wr_akademik" }));
    tampil();
    await screen.findByRole("button", { name: "Tetapkan paket" });
    expect(tombol()).toEqual(["Tetapkan paket", "Kembalikan"]);
  });

  it("Rektor pada paket direkomendasikan: Tetapkan dan Kembalikan; pada paket diajukan: tidak ada tindakan", async () => {
    pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }));
    const { unmount } = tampil();
    await screen.findByRole("button", { name: "Tetapkan paket" });
    expect(tombol()).toEqual(["Tetapkan paket", "Kembalikan"]);
    unmount();
    pasang(REKTOR, detail({ status: "diajukan", peran_penetap: "rektor" }));
    tampil();
    expect(await screen.findByText(/Menunggu WR Akademik meninjau dan merekomendasikan/)).toBeInTheDocument();
    expect(tombol()).toEqual([]);
  });

  it("Dekan pada paket diajukan atau direkomendasikan: hanya Beri catatan", async () => {
    pasang(DEKAN, detail({ status: "direkomendasikan", peran_penetap: "rektor" }));
    tampil();
    await screen.findByRole("button", { name: "Beri catatan" });
    expect(tombol()).toEqual(["Beri catatan"]);
  });

  it("paket ditetapkan: Biro, WR, dan Rektor mendapat tautan Unduh SK; Dekan tidak", async () => {
    const ditetapkan = detail({ status: "ditetapkan", peran_penetap: "rektor", nomor_sk: "SK/GATE-ELIG/2026/0001" });
    for (const [peran, harusAda] of [[BIRO, true], [WR, true], [REKTOR, true], [DEKAN, false]] as const) {
      const panggilan = pasang(peran, ditetapkan);
      const { unmount } = tampil();
      await screen.findByRole("table");
      if (harusAda) {
        expect(await screen.findByRole("link", { name: "Unduh SK (PDF)" })).toHaveAttribute("href", "/api/gate/paket/p1/sk.pdf");
      } else {
        // Peran sudah termuat (tindakan lain tidak ada) sebelum menyimpulkan bahwa tautan memang tidak ada.
        await waitFor(() => expect(panggilan.some((p) => p.path === "/api/saya")).toBe(true));
        await new Promise((r) => setTimeout(r, 50));
        expect(screen.queryByRole("link", { name: "Unduh SK (PDF)" })).toBeNull();
      }
      expect(tombol()).toEqual([]); // tidak ada aksi lagi setelah ditetapkan
      unmount();
    }
  });

  it("paket dikembalikan: penjelasan langkah berikutnya, tanpa tombol", async () => {
    pasang(BIRO, detail({ status: "dikembalikan", peran_penetap: "rektor" }));
    tampil();
    expect(await screen.findByText(/Biro menyusun paket baru/)).toBeInTheDocument();
    expect(tombol()).toEqual([]);
  });
});

describe("Paket gate: aksi dikirim ke server tanpa status", () => {
  it("Ajukan mengirim hanya aksi, lalu data dimuat ulang", async () => {
    let status = "disusun";
    const panggilan = pasang(BIRO, detail(), {
      "GET /api/gate/paket/p1": () => Response.json(detail({ status, peran_penetap: status === "disusun" ? null : "rektor" })),
      "POST /api/gate/paket/p1/aksi": () => {
        status = "diajukan";
        return Response.json(detail({ status, peran_penetap: "rektor" }));
      },
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Ajukan paket" }));
    const dialog = await screen.findByRole("dialog", { name: "Ajukan paket gate?" });
    expect(kirim(panggilan, "POST")).toHaveLength(0); // konfirmasi dulu
    await userEvent.click(within(dialog).getByRole("button", { name: "Ajukan paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ aksi: "ajukan" });
    expect(await screen.findByText("Paket diajukan")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Ajukan paket" })).toBeNull()); // tombol hilang sesudah status berubah
  });

  it("Kembalikan menahan alasan kosong di klien, lalu mengirim aksi dan alasan", async () => {
    const panggilan = pasang(WR, detail({ status: "diajukan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () => Response.json(detail({ status: "dikembalikan", peran_penetap: "rektor" })),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Kembalikan" }));
    const dialog = await screen.findByRole("dialog", { name: "Kembalikan paket ke Biro" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Tulis isinya lebih dulu");
    expect(kirim(panggilan, "POST")).toHaveLength(0);
    await userEvent.type(within(dialog).getByRole("textbox", { name: "Alasan" }), "Lampiran Dekan belum ada");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kembalikan paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ aksi: "kembalikan", alasan: "Lampiran Dekan belum ada" });
  });

  it("Rekomendasikan mengirim hanya aksi", async () => {
    const panggilan = pasang(WR, detail({ status: "diajukan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () => Response.json(detail({ status: "direkomendasikan", peran_penetap: "rektor" })),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Rekomendasikan" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Rekomendasikan" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ aksi: "rekomendasikan" });
  });

  it("Tetapkan tanpa coret mengirim hanya aksi; tanpa status atau nomor SK", async () => {
    const panggilan = pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () => Response.json(detail({ status: "ditetapkan", peran_penetap: "rektor", nomor_sk: "SK/GATE-ELIG/2026/0001" })),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan paket" }));
    const dialog = await screen.findByRole("dialog", { name: "Tetapkan paket gate" });
    expect(within(dialog).getByText(/memindahkan status 2 berkas sekaligus/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ aksi: "tetapkan" });
    expect(await screen.findByText("Paket ditetapkan")).toBeInTheDocument();
  });

  it("Tetapkan dengan coret: alasan tiap nama wajib, lalu daftar coret terkirim", async () => {
    const panggilan = pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () => Response.json(detail({ status: "ditetapkan", peran_penetap: "rektor", nomor_sk: "SK/GATE-ELIG/2026/0001" })),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan paket" }));
    const dialog = await screen.findByRole("dialog", { name: "Tetapkan paket gate" });
    await userEvent.click(within(dialog).getByRole("checkbox", { name: /Coret Budi Santoso/ }));
    expect(within(dialog).getByText(/memindahkan status 1 berkas sekaligus/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Tulis alasan pencoretan untuk Budi Santoso");
    expect(kirim(panggilan, "POST")).toHaveLength(0);
    await userEvent.type(within(dialog).getByRole("textbox", { name: "Alasan pencoretan Budi Santoso" }), "Dokumen belum lengkap");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan paket" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]!.body).toEqual({ aksi: "tetapkan", coret: [{ berkas_id: "b2", alasan: "Dokumen belum lengkap" }] });
  });

  it("Dekan mengirim catatan ke pintu catatan, bukan pintu aksi", async () => {
    const panggilan = pasang(DEKAN, detail({ status: "diajukan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/catatan": () => Response.json(detail({ status: "diajukan", peran_penetap: "rektor" })),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Beri catatan" }));
    const dialog = await screen.findByRole("dialog", { name: "Beri catatan Dekan" });
    await userEvent.type(within(dialog).getByRole("textbox", { name: "Catatan" }), "FST siap.");
    await userEvent.click(within(dialog).getByRole("button", { name: "Kirim catatan" }));
    await waitFor(() => expect(kirim(panggilan, "POST")).toHaveLength(1));
    expect(kirim(panggilan, "POST")[0]).toMatchObject({ path: "/api/gate/paket/p1/catatan", body: { isi: "FST siap." } });
    expect(await screen.findByText("Catatan terkirim")).toBeInTheDocument();
  });

  it("penolakan server (orang yang sama) ditampilkan di dialog dan tidak ada perubahan", async () => {
    pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () =>
        Response.json({ kode: "dilarang", pesan: "Anda terlibat dalam menyusun, mengajukan, atau merekomendasikan paket ini, sehingga tidak dapat menetapkannya." }, { status: 403 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan paket" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Anda terlibat dalam menyusun");
    expect(screen.queryByText("Paket ditetapkan")).toBeNull();
  });

  it("berkas yang tidak lagi memenuhi kriteria: pesan 422 menjelaskan cara memperbaiki", async () => {
    pasang(REKTOR, detail({ status: "direkomendasikan", peran_penetap: "rektor" }), {
      "POST /api/gate/paket/p1/aksi": () =>
        Response.json({ kode: "data_tidak_valid", pesan: "1 berkas dalam paket tidak lagi memenuhi kriteria gate. Coret nama tersebut dengan alasan, atau kembalikan paket ke Biro Immersion." }, { status: 422 }),
    });
    tampil();
    await userEvent.click(await screen.findByRole("button", { name: "Tetapkan paket" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tetapkan paket" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Coret nama tersebut dengan alasan");
  });
});
