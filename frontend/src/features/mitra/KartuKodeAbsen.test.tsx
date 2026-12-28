import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { components } from "../../api/schema";
import { pasangServer, tampilRute } from "../../test-utils";
import { KartuKodeAbsen } from "./KartuKodeAbsen";

type Detail = components["schemas"]["DetailLowongan"];
const L: Detail = {
  id: "l1", mitra_id: "m1", mitra: "PT Alfa", program_id: "p1", skema: "Internship/Co-op", periode: "Periode 2026", judul: "Analis Data",
  kuota: 1, status: "dipublikasikan", status_label: "Dipublikasikan", pks_berlaku: true, titik: [], aksi_tersedia: [], boleh_ubah: false,
  mentor_aktif: false, boleh_tautkan_mentor: false, wajib_kode_absen: true, boleh_atur_kode_absen: true,
};
const tampil = (l: Detail) => tampilRute([{ path: "/", element: <KartuKodeAbsen l={l} /> }], "/");

afterEach(() => vi.unstubAllGlobals());

describe("Kartu kode absen", () => {
  it("Staf Biro membebaskan kode dengan alasan wajib", async () => {
    const panggilan = pasangServer({ "PUT /api/lowongan/l1/kode-absen": () => Response.json({ ...L, wajib_kode_absen: false }) });
    tampil(L);
    await userEvent.click(screen.getByRole("button", { name: "Bebaskan kode absen" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Bebaskan kode absen" }));
    expect(within(dialog).getByText(/Tulis alasannya/)).toBeInTheDocument();
    expect(panggilan).toHaveLength(0);
    await userEvent.type(within(dialog).getByLabelText("Alasan"), "Lokasi berpindah");
    await userEvent.click(within(dialog).getByRole("button", { name: "Bebaskan kode absen" }));
    expect(await screen.findByText("Pengaturan kode absen disimpan")).toBeInTheDocument();
    expect(panggilan[0]!.body).toEqual({ wajib: false, alasan: "Lokasi berpindah" });
  });

  it("peran lain hanya membaca", () => {
    tampil({ ...L, boleh_atur_kode_absen: false });
    expect(screen.getByText(/Wajib\. Mahasiswa memindai QR/)).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
