import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Layout } from "../../app/Layout";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanPengaturan } from "../monitoring/HalamanPengaturan";
import { HalamanGantiSandi } from "./HalamanGantiSandi";
import { HalamanLupaSandi } from "./HalamanLupaSandi";
import { HalamanMasuk } from "./HalamanMasuk";

const SAYA_MITRA = { id: "m1", nama: "Mentor", email: "mentor@mitra.test", tipe: "mitra", peran: [], menu: [] };
const WAJIB = () => Response.json({ kode: "wajib_ganti_sandi", pesan: "Anda masih memakai kata sandi sementara." }, { status: 403 });
const BELUM_MASUK = () => Response.json({ kode: "belum_masuk", pesan: "Masuk dulu." }, { status: 401 });
const KOSONG = () => new Response(null, { status: 204 });
const BARU = "beberapa kata yang panjang";
const AXE = { rules: { "color-contrast": { enabled: false } } }; // jsdom tidak menghitung warna; dicek di kontras.test.ts

const RUTE = [
  { path: "/login", element: <HalamanMasuk /> },
  { path: "/lupa-sandi", element: <HalamanLupaSandi /> },
  { path: "/ganti-sandi", element: <HalamanGantiSandi /> },
  { path: "/", element: <p>Beranda</p> },
];

afterEach(() => vi.unstubAllGlobals());

async function isiSandiBaru(baru: string, ulangi = baru) {
  await userEvent.type(screen.getByLabelText("Kata sandi baru"), baru);
  await userEvent.type(screen.getByLabelText("Ulangi kata sandi baru"), ulangi);
}

describe("pengalihan akun berkata sandi sementara", () => {
  it("aplikasi dan halaman masuk mengalihkan ke layar ganti kata sandi", async () => {
    for (const awal of ["/modul/berkas", "/login", "/lupa-sandi"]) {
      pasangServer({ "GET /api/saya": WAJIB });
      const { router, unmount } = tampilRute(
        [
          { element: <Layout />, children: [{ path: "/modul/berkas", element: <p>Isi modul</p> }] },
          ...RUTE.filter((r) => r.path !== "/"),
        ],
        awal,
      );
      await waitFor(() => expect(router.state.location.pathname).toBe("/ganti-sandi"));
      expect(await screen.findByRole("heading", { name: "Ganti kata sandi" })).toBeInTheDocument();
      expect(screen.queryByText("Isi modul")).toBeNull();
      unmount();
      vi.unstubAllGlobals();
    }
  });
});

describe("Ganti kata sandi", () => {
  it("dipaksa: menjelaskan sebabnya, memeriksa isian, mengirim kata sandi lama dan baru, lalu ke Beranda", async () => {
    let sudahDiganti = false;
    const panggilan = pasangServer({
      "GET /api/saya": () => (sudahDiganti ? Response.json(SAYA_MITRA) : WAJIB()),
      "POST /api/auth/mitra/sandi": () => {
        sudahDiganti = true;
        return KOSONG();
      },
    });
    const { router, container } = tampilRute(RUTE, "/ganti-sandi");
    expect(await screen.findByText("kata sandi sementara")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Keluar" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Kembali ke Pengaturan" })).toBeNull();
    expect((await axe(container, AXE)).violations).toEqual([]);

    await userEvent.type(screen.getByLabelText("Kata sandi sementara"), "Abcd2345Efgh6789");
    await isiSandiBaru("pendek", "lain");
    await userEvent.click(screen.getByRole("button", { name: "Simpan kata sandi baru" }));
    expect(await screen.findByText("Kata sandi baru minimal 12 karakter.")).toBeInTheDocument();
    expect(screen.getByText("Ketikan ulang belum sama dengan kata sandi baru.")).toBeInTheDocument();
    expect(panggilan.some((p) => p.metode === "POST")).toBe(false);

    await userEvent.clear(screen.getByLabelText("Kata sandi baru"));
    await userEvent.clear(screen.getByLabelText("Ulangi kata sandi baru"));
    await isiSandiBaru(BARU);
    await userEvent.click(screen.getByRole("button", { name: "Simpan kata sandi baru" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
    expect(panggilan.find((p) => p.metode === "POST")!.body).toEqual({ sandi_lama: "Abcd2345Efgh6789", sandi_baru: BARU });
  });

  it("pesan server ditampilkan dan pengguna tetap di layar ini", async () => {
    pasangServer({
      "GET /api/saya": () => Response.json(SAYA_MITRA),
      "POST /api/auth/mitra/sandi": () => Response.json({ kode: "data_tidak_valid", pesan: "Kata sandi lama salah. Periksa kembali." }, { status: 422 }),
    });
    const { router } = tampilRute(RUTE, "/ganti-sandi");
    // Dibuka sendiri: label dan jalan kembali berbeda dari mode dipaksa.
    await userEvent.type(await screen.findByLabelText("Kata sandi lama"), "keliru");
    expect(screen.getByRole("link", { name: "Kembali ke Pengaturan" })).toHaveAttribute("href", "/pengaturan");
    expect(screen.queryByRole("button", { name: "Keluar" })).toBeNull();
    await isiSandiBaru(BARU);
    await userEvent.click(screen.getByRole("button", { name: "Simpan kata sandi baru" }));
    expect(await screen.findByText("Kata sandi lama salah. Periksa kembali.")).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/ganti-sandi");
  });

  it("tombol Keluar mengakhiri sesi", async () => {
    let keluar = false;
    const panggilan = pasangServer({
      "GET /api/saya": () => (keluar ? BELUM_MASUK() : WAJIB()),
      "POST /api/auth/keluar": () => {
        keluar = true;
        return Response.json({ ok: true });
      },
    });
    const { router } = tampilRute(RUTE, "/ganti-sandi");
    await userEvent.click(await screen.findByRole("button", { name: "Keluar" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/login"));
    expect(panggilan.some((p) => p.path === "/api/auth/keluar")).toBe(true);
  });

  it("belum masuk diarahkan ke halaman masuk; akun kampus ke Beranda", async () => {
    const kasus: Array<[PetaServer, string]> = [
      [{ "GET /api/saya": BELUM_MASUK }, "/login"],
      [{ "GET /api/saya": () => Response.json({ ...SAYA_MITRA, tipe: "kampus" }) }, "/"],
    ];
    for (const [server, tujuan] of kasus) {
      pasangServer(server);
      const { router, unmount } = tampilRute(RUTE, "/ganti-sandi");
      await waitFor(() => expect(router.state.location.pathname).toBe(tujuan));
      unmount();
      vi.unstubAllGlobals();
    }
  });
});

describe("Lupa kata sandi", () => {
  const TANTANGAN = "44444444-4444-4444-4444-444444444444";

  it("tautan dari tab Akun Mitra", async () => {
    pasangServer({ "GET /api/saya": BELUM_MASUK });
    tampilRute(RUTE, "/login?cara=mitra");
    expect(await screen.findByRole("link", { name: "Lupa kata sandi?" })).toHaveAttribute("href", "/lupa-sandi");
  });

  it("dua langkah: minta kode, lalu pasang kata sandi baru", async () => {
    let percobaan = 0;
    const panggilan = pasangServer({
      "GET /api/saya": BELUM_MASUK,
      "POST /api/auth/mitra/lupa-sandi": () => Response.json({ tantangan_id: TANTANGAN, berlaku_detik: 600 }, { status: 202 }),
      "POST /api/auth/mitra/reset-sandi": () =>
        percobaan++ === 0 ? Response.json({ kode: "otp_salah", pesan: "Kode OTP salah atau sudah kedaluwarsa." }, { status: 401 }) : KOSONG(),
    });
    const { container } = tampilRute(RUTE, "/lupa-sandi");
    expect((await axe(container, AXE)).violations).toEqual([]);
    await userEvent.type(await screen.findByLabelText("Email akun mitra"), "mentor@mitra.test");
    await userEvent.click(screen.getByRole("button", { name: "Kirim kode" }));

    // Layar tidak menyatakan email itu terdaftar atau tidak.
    expect(await screen.findByRole("status")).toHaveTextContent("Bila mentor@mitra.test terdaftar sebagai akun mitra aktif");
    await userEvent.type(screen.getByLabelText("Kode dari email"), "123456");
    await isiSandiBaru(BARU);
    expect((await axe(container, AXE)).violations).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Simpan kata sandi baru" }));
    expect(await screen.findByText("Kode OTP salah atau sudah kedaluwarsa.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Simpan kata sandi baru" }));

    expect(await screen.findByRole("link", { name: "Masuk dengan kata sandi baru" })).toHaveAttribute("href", "/login?cara=mitra");
    expect(panggilan.find((p) => p.path === "/api/auth/mitra/lupa-sandi")!.body).toEqual({ email: "mentor@mitra.test" });
    expect(panggilan.find((p) => p.path === "/api/auth/mitra/reset-sandi")!.body).toEqual({
      email: "mentor@mitra.test",
      tantangan_id: TANTANGAN,
      kode: "123456",
      sandi_baru: BARU,
    });
  });

  it("Minta kode baru kembali ke langkah email", async () => {
    pasangServer({
      "GET /api/saya": BELUM_MASUK,
      "POST /api/auth/mitra/lupa-sandi": () => Response.json({ tantangan_id: TANTANGAN, berlaku_detik: 600 }, { status: 202 }),
    });
    tampilRute(RUTE, "/lupa-sandi");
    await userEvent.type(await screen.findByLabelText("Email akun mitra"), "mentor@mitra.test");
    await userEvent.click(screen.getByRole("button", { name: "Kirim kode" }));
    await userEvent.click(await screen.findByRole("button", { name: "Minta kode baru" }));
    expect(screen.getByLabelText("Email akun mitra")).toBeInTheDocument();
  });
});

describe("Pengaturan: kartu Kata sandi", () => {
  const pasang = (tipe: string) =>
    pasangServer({
      "GET /api/saya": () => Response.json({ ...SAYA_MITRA, tipe }),
      "GET /api/saya/whatsapp": () => Response.json({ nomor_tersamar: null }),
    });

  it("hanya untuk akun mitra", async () => {
    pasang("mitra");
    const { unmount } = tampilRute([{ path: "/pengaturan", element: <HalamanPengaturan /> }], "/pengaturan");
    expect(await screen.findByRole("link", { name: "Ganti kata sandi" })).toHaveAttribute("href", "/ganti-sandi");
    unmount();
    vi.unstubAllGlobals();

    const panggilan = pasang("kampus");
    tampilRute([{ path: "/pengaturan", element: <HalamanPengaturan /> }], "/pengaturan");
    expect(await screen.findByText("Belum ada nomor tersimpan.")).toBeInTheDocument();
    await waitFor(() => expect(panggilan.some((p) => p.path === "/api/saya")).toBe(true));
    expect(screen.queryByRole("link", { name: "Ganti kata sandi" })).toBeNull();
  });
});
