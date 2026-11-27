import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "vitest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pasangServer, tampilRute, type PetaServer } from "../../test-utils";
import { HalamanBeranda } from "../beranda/HalamanBeranda";
import { HalamanTimMentor } from "./HalamanTimMentor";
import { KartuMentorLowongan } from "./KartuMentorLowongan";

const SAYA_PIC = {
  id: "pic-id",
  nama: "PIC Alfa",
  email: "pic@alfa.test",
  tipe: "mitra",
  menu: ["mitra", "matching"],
  peran: [{ peran: "pic_mitra", cakupan: { jenis: "mitra", nilai: "m1" } }],
};
const anggota = (id: string, nama: string, aktif = true, jumlah_mahasiswa = 0) => ({
  id,
  nama,
  email: `${id}@alfa.test`,
  jabatan: "Analis",
  aktif,
  akun_sendiri: false,
  jumlah_mahasiswa,
  jumlah_lowongan: 1,
  tugas_menunggu: 2,
});
const penempatan = (id: string, mahasiswa: string, mentor_id: string | null, perlu_mentor = false) => ({
  id,
  mahasiswa,
  lowongan: "Analis Data",
  status: "berjalan",
  status_label: "Berjalan",
  mentor_id,
  mentor: mentor_id ? "Mentor Lama" : null,
  perlu_mentor,
});
const TIM = {
  mentor: [anggota("a", "Andi", true, 1), anggota("b", "Bela"), anggota("z", "Zaki", false)],
  penempatan: [penempatan("p1", "Citra", null, true), penempatan("p2", "Dedi", "a")],
};

const RUTE = [
  { path: "/modul/mitra/tim-mentor", element: <HalamanTimMentor /> },
  { path: "/", element: <HalamanBeranda /> },
];

function server(tambahan: PetaServer = {}) {
  return pasangServer({
    "GET /api/saya": () => Response.json(SAYA_PIC),
    "GET /api/mitra/m1/mentor": () => Response.json(TIM),
    ...tambahan,
  });
}

const kirimanPost = (panggilan: ReturnType<typeof server>) => panggilan.filter((p) => p.metode === "POST");

afterEach(() => vi.unstubAllGlobals());

describe("Tim Mentor", () => {
  it("mengundang Mentor dan menampilkan kata sandi sementara sekali", async () => {
    const panggilan = server({
      "POST /api/mitra/m1/mentor": () => Response.json({ mentor_id: "n", kata_sandi_sementara: "Abcd2345Efgh6789" }, { status: 201 }),
    });
    const { container } = tampilRute(RUTE, "/modul/mitra/tim-mentor");
    const daftar = await screen.findByRole("list", { name: "Daftar Mentor" });
    expect(daftar).toHaveTextContent("1 mahasiswa · 1 lowongan · 2 tugas menunggu");
    expect(daftar).toHaveTextContent("Nonaktif");
    const hasil = await axe(container, { rules: { "color-contrast": { enabled: false } } }); // jsdom tidak menghitung warna
    expect(hasil.violations).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Undang Mentor" }));
    const dialog = screen.getByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Undang Mentor" }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Lengkapi nama, email, dan jabatan");
    expect(kirimanPost(panggilan)).toHaveLength(0);
    await userEvent.type(within(dialog).getByLabelText("Nama Mentor"), "Nia");
    await userEvent.type(within(dialog).getByLabelText("Email Mentor"), "nia@alfa.test");
    await userEvent.type(within(dialog).getByLabelText("Jabatan"), "Manajer");
    await userEvent.click(within(dialog).getByRole("button", { name: "Undang Mentor" }));
    expect(await screen.findByLabelText("Kata sandi sementara")).toHaveTextContent("Abcd2345Efgh6789");
    expect(kirimanPost(panggilan)[0]?.body).toEqual({ nama: "Nia", email: "nia@alfa.test", jabatan: "Manajer" });
    await userEvent.click(screen.getByRole("button", { name: "Sudah saya catat" }));
    expect(screen.queryByLabelText("Kata sandi sementara")).not.toBeInTheDocument();
  });

  it("memakai email sendiri tidak meminta nama", async () => {
    const panggilan = server({
      "POST /api/mitra/m1/mentor": () => Response.json({ mentor_id: "pic-id", kata_sandi_sementara: null }, { status: 201 }),
    });
    tampilRute(RUTE, "/modul/mitra/tim-mentor");
    await userEvent.click(await screen.findByRole("button", { name: "Undang Mentor" }));
    const dialog = screen.getByRole("dialog");
    await userEvent.type(within(dialog).getByLabelText("Email Mentor"), "PIC@alfa.test");
    expect(within(dialog).getByLabelText("Nama Mentor")).toBeDisabled();
    await userEvent.type(within(dialog).getByLabelText("Jabatan"), "Pemilik");
    await userEvent.click(within(dialog).getByRole("button", { name: "Undang Mentor" }));
    expect(await screen.findByText("Anda kini juga Mentor")).toBeInTheDocument();
    expect(kirimanPost(panggilan)).toHaveLength(1);
  });

  it("menonaktifkan Mentor wajib beralasan dan menjelaskan akibatnya", async () => {
    const panggilan = server({ "POST /api/mitra/m1/mentor/a/aksi": () => Response.json({ kata_sandi_sementara: null }) });
    tampilRute(RUTE, "/modul/mitra/tim-mentor");
    await userEvent.click(await screen.findByRole("button", { name: "Nonaktifkan Andi" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent("1 mahasiswa akan ditandai perlu Mentor baru");
    await userEvent.click(within(dialog).getByRole("button", { name: "Nonaktifkan Mentor" }));
    expect(within(dialog).getByText(/Tulis alasan singkat/)).toBeInTheDocument();
    expect(kirimanPost(panggilan)).toHaveLength(0);
    await userEvent.type(within(dialog).getByLabelText("Alasan"), "Pindah divisi");
    await userEvent.click(within(dialog).getByRole("button", { name: "Nonaktifkan Mentor" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(kirimanPost(panggilan)[0]?.body).toEqual({ aksi: "nonaktifkan_mentor", alasan: "Pindah divisi" });
  });

  it("menunjuk tanpa alasan, mengganti dengan alasan, dan menolak pilihan campuran", async () => {
    const panggilan = server({ "POST /api/penempatan/mentor": () => Response.json({ jumlah: 1, mentor: "Bela" }) });
    tampilRute(RUTE, "/modul/mitra/tim-mentor");
    const pilih = await screen.findByLabelText("Mentor untuk pilihan");
    // Mentor nonaktif tidak ditawarkan.
    expect(within(pilih).queryByRole("option", { name: /Zaki/ })).not.toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Mentor tiap mahasiswa" })).toHaveTextContent("Perlu Mentor baru");

    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Citra" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Dedi" }));
    await userEvent.selectOptions(pilih, "b");
    expect(screen.getByText(/sama-sama sudah, atau sama-sama belum/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tunjuk Mentor" })).toBeDisabled();

    await userEvent.click(screen.getByRole("checkbox", { name: "Pilih Dedi" }));
    await userEvent.click(screen.getByRole("button", { name: "Tunjuk Mentor" }));
    await waitFor(() => expect(kirimanPost(panggilan)).toHaveLength(1));
    expect(kirimanPost(panggilan)[0]?.body).toEqual({ aksi: "tunjuk_mentor", penempatan_ids: ["p1"], mentor_id: "b" });

    await userEvent.click(await screen.findByRole("checkbox", { name: "Pilih Dedi" }));
    await userEvent.selectOptions(screen.getByLabelText("Mentor untuk pilihan"), "b");
    await userEvent.click(screen.getByRole("button", { name: "Ganti Mentor" }));
    const dialog = screen.getByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ganti Mentor" }));
    expect(within(dialog).getByText(/Tulis alasan penggantian/)).toBeInTheDocument();
    await userEvent.type(within(dialog).getByLabelText("Alasan penggantian"), "Rotasi");
    await userEvent.click(within(dialog).getByRole("button", { name: "Ganti Mentor" }));
    await waitFor(() => expect(kirimanPost(panggilan)).toHaveLength(2));
    expect(kirimanPost(panggilan)[1]?.body).toEqual({ aksi: "ganti_mentor", penempatan_ids: ["p2"], mentor_id: "b", alasan: "Rotasi" });
  });

  it("empty state mengarahkan ke undangan", async () => {
    server({ "GET /api/mitra/m1/mentor": () => Response.json({ mentor: [], penempatan: [] }) });
    tampilRute(RUTE, "/modul/mitra/tim-mentor");
    expect(await screen.findByText("Belum ada Mentor")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Undang Mentor" })).toHaveLength(1);
    expect(screen.getByRole("link", { name: "Lihat kandidat di Matching" })).toBeInTheDocument();
  });

  it("Inbox PIC memperingatkan mahasiswa tanpa Mentor aktif", async () => {
    server({
      "GET /api/inbox": () =>
        Response.json({ tugas: [], total: 0, halaman: 1, ukuran: 10, per_status: [], berjalan_tanpa_pembimbing: 0, penempatan_tanpa_mentor: 3 }),
    });
    tampilRute(RUTE, "/");
    expect(await screen.findByText("3 mahasiswa belum punya Mentor aktif.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kelola Mentor" })).toHaveAttribute("href", "/modul/mitra/tim-mentor");
  });
});

describe("Mentor lowongan", () => {
  const lowongan = (ubah: object) => ({ id: "l1", mitra_id: "m1", mentor_id: null, mentor: null, mentor_aktif: false, boleh_tautkan_mentor: true, ...ubah });
  const kartu = (ubah: object) => [{ path: "/", element: <KartuMentorLowongan l={lowongan(ubah) as never} /> }];

  it("menautkan Mentor tanpa alasan, dan mewajibkan alasan saat mengganti", async () => {
    const panggilan = server({ "POST /api/lowongan/l1/mentor": () => new Response(null, { status: 204 }) });
    tampilRute(kartu({ mentor_id: "a", mentor: "Andi", mentor_aktif: true }), "/");
    const pilih = await screen.findByLabelText("Mentor pengganti");
    await waitFor(() => expect(within(pilih).getByRole("option", { name: "Bela" })).toBeInTheDocument());
    expect(within(pilih).queryByRole("option", { name: "Andi" })).not.toBeInTheDocument();
    await userEvent.selectOptions(pilih, "b");
    await userEvent.click(screen.getByRole("button", { name: "Tautkan Mentor" }));
    expect(screen.getByText("Tulis alasan penggantian Mentor.")).toBeInTheDocument();
    expect(kirimanPost(panggilan)).toHaveLength(0);
    await userEvent.type(screen.getByLabelText("Alasan penggantian"), "Rotasi");
    await userEvent.click(screen.getByRole("button", { name: "Tautkan Mentor" }));
    expect(await screen.findByText("Mentor ditautkan")).toBeInTheDocument();
    expect(kirimanPost(panggilan)[0]?.body).toEqual({ mentor_id: "b", alasan: "Rotasi" });
  });

  it("selain PIC hanya membaca", () => {
    server();
    tampilRute(kartu({ boleh_tautkan_mentor: false }), "/");
    expect(screen.getByText("Belum ada Mentor")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Tautkan Mentor" })).not.toBeInTheDocument();
  });
});
