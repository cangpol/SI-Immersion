import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanDetailMitra } from "./HalamanDetailMitra";
import { HalamanMitra } from "./HalamanMitra";

const SAYA_BKS = {
  id: "u1",
  nama: "Staf BKS",
  email: "bks@contoh.test",
  tipe: "kampus",
  peran: [{ peran: "biro_kerja_sama", cakupan: { jenis: "global" } }],
  menu: ["mitra"],
};
const SAYA_PIC = {
  ...SAYA_BKS,
  nama: "PIC A",
  tipe: "mitra",
  peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", mitra_id: "m1" } }],
};
const SAYA_STAF = { ...SAYA_BKS, nama: "Staf Biro", peran: [{ peran: "staf_biro_immersion", cakupan: { jenis: "global" } }] };

const RINGKASAN = { id: "m1", nama: "PT Maju", jenis: "industri", status: "aktif", status_label: "Aktif", pks_berlaku_sampai: "2027-03-01" };
const HALAMAN = { mitra: [RINGKASAN], total: 1, halaman: 1, ukuran: 10 };
const BERAKHIR = [{ pks_id: "k1", mitra_id: "m1", mitra: "PT Maju", nomor: "PKS-1", tanggal_berakhir: "2027-01-10", sisa_hari: 20, sudah_diperpanjang: false }];

function dasar(saya: object, ekstra: PetaServer = {}): PetaServer {
  return {
    "GET /api/saya": () => Response.json(saya),
    "GET /api/mitra": () => Response.json(HALAMAN),
    "GET /api/pks/akan-berakhir": () => Response.json(BERAKHIR),
    ...ekstra,
  };
}

const RUTE = [
  { path: "/modul/mitra", element: <HalamanMitra /> },
  { path: "/modul/mitra/:id", element: <HalamanDetailMitra /> },
];

afterEach(() => vi.unstubAllGlobals());

describe("Daftar mitra", () => {
  it("BKS melihat daftar, tombol undang, dan peringatan PKS dengan teks dan ikon", async () => {
    pasangServer(dasar(SAYA_BKS));
    tampilRute(RUTE, "/modul/mitra");
    expect(await screen.findByRole("link", { name: "PT Maju" })).toHaveAttribute("href", "/modul/mitra/m1");
    expect(screen.getByRole("button", { name: "Undang mitra" })).toBeInTheDocument();
    expect(await screen.findByText("20 hari lagi")).toBeInTheDocument();
    expect(screen.getByText(/PKS-1 · berakhir 10 Jan 2027/)).toBeInTheDocument();
  });

  it("Staf Biro hanya melihat: tanpa tombol undang dan tanpa peringatan PKS", async () => {
    pasangServer(dasar(SAYA_STAF));
    tampilRute(RUTE, "/modul/mitra");
    expect(await screen.findByRole("link", { name: "PT Maju" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Undang mitra" })).toBeNull();
    expect(screen.queryByText("PKS yang akan berakhir")).toBeNull();
  });

  it("mengundang mitra menampilkan kata sandi sementara sekali dan mengirim data PIC", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_BKS, { "POST /api/mitra": () => Response.json({ mitra: { ...RINGKASAN, pks: [], aksi_tersedia: [] }, kata_sandi_sementara: "Abcd2345Efgh6789" }, { status: 201 }) }),
    );
    tampilRute(RUTE, "/modul/mitra");
    await userEvent.click(await screen.findByRole("button", { name: "Undang mitra" }));
    const dialog = await screen.findByRole("dialog");

    await userEvent.click(within(dialog).getByRole("button", { name: "Undang mitra" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Lengkapi nama mitra");
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.type(within(dialog).getByLabelText("Nama mitra"), "PT Baru");
    await userEvent.type(within(dialog).getByLabelText("Nama PIC"), "Sari");
    await userEvent.type(within(dialog).getByLabelText("Email PIC"), "sari@ptbaru.test");
    await userEvent.click(within(dialog).getByRole("button", { name: "Undang mitra" }));

    expect(await screen.findByLabelText("Kata sandi sementara")).toHaveTextContent("Abcd2345Efgh6789");
    expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ nama: "PT Baru", jenis: "industri", pic_nama: "Sari", pic_email: "sari@ptbaru.test" });
    await userEvent.click(screen.getByRole("button", { name: "Sudah saya catat" }));
    await waitFor(() => expect(screen.queryByLabelText("Kata sandi sementara")).toBeNull());
    expect(document.body.textContent).not.toContain("Abcd2345Efgh6789");
  });

  it("belum ada mitra: empty state menunjukkan langkah berikutnya", async () => {
    pasangServer(dasar(SAYA_BKS, { "GET /api/mitra": () => Response.json({ mitra: [], total: 0, halaman: 1, ukuran: 10 }) }));
    tampilRute(RUTE, "/modul/mitra");
    expect(await screen.findByText("Belum ada mitra")).toBeInTheDocument();
  });
});

const PKS_DRAF = { id: "k1", mitra_id: "m1", nomor: "PKS-1", ruang_lingkup: null, tanggal_mulai: "2026-01-01", tanggal_berakhir: "2027-01-01", status: "draf", status_label: "Draf", versi: 1, menggantikan_id: null, sisa_hari: null, aksi_tersedia: ["tandatangani"] };
const DETAIL = {
  id: "m1",
  nama: "PT Maju",
  jenis: "industri",
  status: "mengisi_profil",
  status_label: "Mengisi Profil",
  alamat: "Jl. A",
  latitude: null,
  longitude: null,
  kontak_nama: "Budi",
  kontak_email: "budi@maju.test",
  kontak_telepon: null,
  pks: [PKS_DRAF],
  aksi_tersedia: ["verifikasi"],
};

describe("Detail mitra", () => {
  it("BKS memverifikasi profil lewat aksi, bukan mengirim status", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_BKS, {
        "GET /api/mitra/m1": () => Response.json(DETAIL),
        "POST /api/mitra/m1/aksi": () => Response.json({ ...DETAIL, status: "diverifikasi_bks" }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/m1");
    await userEvent.click(await screen.findByRole("button", { name: "Verifikasi profil" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Verifikasi profil" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST")?.body).toEqual({ aksi: "verifikasi" }));
  });

  it("BKS menandatangani PKS dan galat server tampil di dialog", async () => {
    pasangServer(
      dasar(SAYA_BKS, {
        "GET /api/mitra/m1": () => Response.json(DETAIL),
        "POST /api/pks/k1/aksi": () => Response.json({ kode: "urutan_tidak_sah", pesan: "Aksi \"tandatangani\" tidak dapat dilakukan saat PKS berstatus \"Berlaku\"." }, { status: 409 }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/m1");
    await userEvent.click(await screen.findByRole("button", { name: "Tandatangani PKS PKS-1" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Tandatangani PKS" }));
    expect(await within(dialog).findByText(/tidak dapat dilakukan saat PKS berstatus/)).toBeInTheDocument();
  });

  it("PIC mengisi profil sendiri; tombol BKS tidak tampil", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_PIC, {
        "GET /api/mitra/m1": () => Response.json({ ...DETAIL, status: "diundang", status_label: "Diundang", alamat: null, kontak_nama: null, kontak_email: null, pks: [], aksi_tersedia: ["isi_profil"] }),
        "PUT /api/mitra/m1/profil": () => Response.json(DETAIL),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/m1");
    const alamat = await screen.findByLabelText("Alamat");
    expect(screen.queryByRole("button", { name: "Verifikasi profil" })).toBeNull();
    expect(screen.queryByRole("button", { name: "PKS baru" })).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Simpan profil" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Lengkapi alamat");
    expect(panggilan.some((p) => p.metode === "PUT")).toBe(false);

    await userEvent.type(alamat, "Jl. Merdeka 1");
    await userEvent.type(screen.getByLabelText("Nama kontak"), "Budi");
    await userEvent.type(screen.getByLabelText("Email kontak"), "budi@maju.test");
    await userEvent.click(screen.getByRole("button", { name: "Simpan profil" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "PUT")?.body).toMatchObject({ alamat: "Jl. Merdeka 1", kontak_nama: "Budi", kontak_email: "budi@maju.test" }));
  });

  it("PKS baru dikirim dengan nomor dan tanggal", async () => {
    const panggilan = pasangServer(
      dasar(SAYA_BKS, {
        "GET /api/mitra/m1": () => Response.json({ ...DETAIL, pks: [] }),
        "POST /api/mitra/m1/pks": () => Response.json(PKS_DRAF, { status: 201 }),
      }),
    );
    tampilRute(RUTE, "/modul/mitra/m1");
    await userEvent.click((await screen.findAllByRole("button", { name: "PKS baru" }))[0]!);
    const dialog = await screen.findByRole("dialog");
    await userEvent.type(within(dialog).getByLabelText("Nomor PKS"), "PKS-9");
    await userEvent.type(within(dialog).getByLabelText("Tanggal mulai"), "2026-01-01");
    await userEvent.type(within(dialog).getByLabelText("Tanggal berakhir"), "2027-01-01");
    await userEvent.click(within(dialog).getByRole("button", { name: "Simpan" }));
    await waitFor(() => expect(panggilan.find((p) => p.metode === "POST" && p.path.endsWith("/pks"))?.body).toMatchObject({ nomor: "PKS-9", tanggal_mulai: "2026-01-01", tanggal_berakhir: "2027-01-01" }));
  });

  it("mitra di luar cakupan: pesan server tampil dengan tombol kembali", async () => {
    pasangServer(dasar(SAYA_PIC, { "GET /api/mitra/m9": () => Response.json({ kode: "dilarang", pesan: "Mitra ini di luar cakupan akses Anda." }, { status: 403 }) }));
    tampilRute(RUTE, "/modul/mitra/m9");
    expect(await screen.findByRole("alert")).toHaveTextContent("di luar cakupan akses Anda");
    expect(screen.getByRole("link", { name: "Kembali ke Mitra" })).toBeInTheDocument();
  });
});
