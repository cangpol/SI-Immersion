import { afterEach, describe, expect, it } from "vitest";
import { bacaDraf, hapusSemuaDraf, simpanDraf } from "./drafLokal";

const DRAF = { versiDasar: 1, kegiatan: { "2026-11-16": "Belajar" }, cplId: ["c1"], kendala: "Rahasia", refleksi: "Pribadi" };

afterEach(() => window.localStorage.clear());

describe("hapusSemuaDraf", () => {
  it("menghapus semua draf logbook di perangkat, dari berkas dan minggu mana pun", () => {
    simpanDraf("b1", "2026-11-09", DRAF);
    simpanDraf("b1", "2026-11-16", DRAF);
    simpanDraf("b2", "2026-11-16", DRAF);
    hapusSemuaDraf();
    expect(bacaDraf("b1", "2026-11-09")).toBeNull();
    expect(bacaDraf("b1", "2026-11-16")).toBeNull();
    expect(bacaDraf("b2", "2026-11-16")).toBeNull();
    expect(window.localStorage.length).toBe(0);
  });

  it("tidak menyentuh data situs lain di perangkat yang sama", () => {
    window.localStorage.setItem("tema", "gelap");
    simpanDraf("b1", "2026-11-09", DRAF);
    hapusSemuaDraf();
    expect(window.localStorage.getItem("tema")).toBe("gelap");
  });
});
