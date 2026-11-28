import { afterEach, describe, expect, it, vi } from "vitest";
import { bacaDraf, bersihkanDrafKedaluwarsa, hapusSemuaDraf, MASA_DRAF_MS, simpanDraf } from "./drafLokal";

const DRAF = { versiDasar: 1, kegiatan: { "2026-11-16": "Belajar" }, cplId: ["c1"], kendala: "Rahasia", refleksi: "Pribadi" };

afterEach(() => {
  window.localStorage.clear();
  vi.useRealTimers();
});

const HARI = 24 * 60 * 60 * 1000;
const KUNCI = "pelaksanaan:draf:b1:2026-11-09";
const mulai = new Date("2026-11-09T08:00:00+07:00").getTime();
const pada = (hari: number) => vi.setSystemTime(mulai + hari * HARI);

describe("masa berlaku draf 7 hari", () => {
  it("masa berlakunya tujuh hari", () => expect(MASA_DRAF_MS).toBe(7 * HARI));

  it("dibaca sampai hari ketujuh, lalu dibuang", () => {
    vi.useFakeTimers();
    pada(0);
    simpanDraf("b1", "2026-11-09", DRAF);
    pada(7);
    expect(bacaDraf("b1", "2026-11-09")).toEqual(DRAF);
    pada(7.01);
    expect(bacaDraf("b1", "2026-11-09")).toBeNull();
    expect(window.localStorage.getItem(KUNCI)).toBeNull();
  });

  it("dihitung sejak suntingan terakhir", () => {
    vi.useFakeTimers();
    pada(0);
    simpanDraf("b1", "2026-11-09", DRAF);
    pada(5);
    simpanDraf("b1", "2026-11-09", DRAF);
    pada(11);
    expect(bacaDraf("b1", "2026-11-09")).toEqual(DRAF);
  });

  it("pembersihan saat aplikasi dibuka membuang draf lama dan rusak, tanpa menyentuh data lain", () => {
    vi.useFakeTimers();
    pada(0);
    simpanDraf("b1", "2026-11-09", DRAF);
    pada(6);
    simpanDraf("b1", "2026-11-16", DRAF);
    window.localStorage.setItem("pelaksanaan:draf:rusak", "{bukan json");
    window.localStorage.setItem("tema", "gelap");
    pada(8);
    bersihkanDrafKedaluwarsa();
    expect(Object.keys(window.localStorage).sort()).toEqual(["pelaksanaan:draf:b1:2026-11-16", "tema"]);
  });

  it("draf lama tanpa waktu simpan atau bertanggal masa depan diberi 7 hari lagi, bukan langsung dibuang", () => {
    vi.useFakeTimers();
    pada(100);
    window.localStorage.setItem(KUNCI, JSON.stringify(DRAF));
    window.localStorage.setItem("pelaksanaan:draf:b2:2026-11-09", JSON.stringify({ ...DRAF, disimpanPada: mulai + 500 * HARI }));
    bersihkanDrafKedaluwarsa();
    expect(bacaDraf("b1", "2026-11-09")).toEqual(DRAF);
    pada(107.01);
    bersihkanDrafKedaluwarsa();
    expect(window.localStorage.length).toBe(0);
  });
});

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
