import { describe, expect, it } from "vitest";
import { formatDesimal, formatTanggal, formatTanggalJam, lamaMenunggu } from "./format";

describe("format", () => {
  it("tanggal gaya Indonesia dalam WIB", () => {
    expect(formatTanggal("2026-11-17T03:00:00Z")).toBe("17 Nov 2026");
    // 20.00 UTC sudah hari berikutnya di WIB.
    expect(formatTanggal("2026-11-17T20:00:00Z")).toBe("18 Nov 2026");
  });
  it("jam 24 jam WIB", () => {
    expect(formatTanggalJam("2026-11-17T07:05:00Z")).toBe("17 Nov 2026, 14.05 WIB");
    expect(formatTanggalJam("rusak")).toBe("-");
  });
  it("desimal koma", () => {
    expect(formatDesimal(3.75)).toBe("3,75");
  });
  it("lama menunggu", () => {
    const sekarang = new Date("2026-11-17T12:00:00Z");
    expect(lamaMenunggu("2026-11-17T01:00:00Z", sekarang)).toBe("hari ini");
    expect(lamaMenunggu("2026-11-14T01:00:00Z", sekarang)).toBe("3 hari");
  });
});
