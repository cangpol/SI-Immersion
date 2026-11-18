import { afterEach, describe, expect, it, vi } from "vitest";
import { geserBulan, labelHari, namaBulan, nomorHariIso, tanggalDalamBulan } from "./bulan";
import {
  ambilFoto,
  ambilPosisi,
  bukaKameraDepan,
  GalatPerangkat,
  hentikanKamera,
  pesanGalatPerangkat,
  ukuranKompres,
} from "./perangkat";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("ukuranKompres", () => {
  it("mengecilkan sisi terpanjang ke 1280 px dengan perbandingan tetap", () => {
    expect(ukuranKompres(4000, 3000)).toEqual({ lebar: 1280, tinggi: 960 });
    expect(ukuranKompres(3000, 4000)).toEqual({ lebar: 960, tinggi: 1280 });
    expect(ukuranKompres(1280, 720)).toEqual({ lebar: 1280, tinggi: 720 });
  });
  it("tidak pernah memperbesar dan tidak pernah menghasilkan nol", () => {
    expect(ukuranKompres(640, 480)).toEqual({ lebar: 640, tinggi: 480 });
    expect(ukuranKompres(0, 0)).toEqual({ lebar: 1, tinggi: 1 });
    expect(ukuranKompres(10000, 1)).toEqual({ lebar: 1280, tinggi: 1 });
  });
});

describe("kamera", () => {
  it("membuka kamera depan tanpa audio", async () => {
    const getUserMedia = vi.fn().mockResolvedValue({ getTracks: () => [] });
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia } });
    await bukaKameraDepan();
    expect(getUserMedia).toHaveBeenCalledWith({ video: { facingMode: "user" }, audio: false });
  });

  it("memetakan galat peramban ke kode yang punya petunjuk perbaikan", async () => {
    const coba = async (nama: string) => {
      vi.stubGlobal("navigator", { mediaDevices: { getUserMedia: vi.fn().mockRejectedValue(new DOMException("x", nama)) } });
      return bukaKameraDepan().catch((e: GalatPerangkat) => e.kode);
    };
    expect(await coba("NotAllowedError")).toBe("kamera_ditolak");
    expect(await coba("NotFoundError")).toBe("kamera_tidak_ada");
    expect(await coba("AbortError")).toBe("kamera_gagal");
    vi.stubGlobal("navigator", {});
    expect(await bukaKameraDepan().catch((e: GalatPerangkat) => e.kode)).toBe("kamera_tidak_didukung");
    expect(pesanGalatPerangkat(new GalatPerangkat("kamera_ditolak"))).toContain("izinkan Kamera");
  });

  it("menghentikan semua trek", () => {
    const stop = vi.fn();
    hentikanKamera({ getTracks: () => [{ stop }, { stop }] } as unknown as MediaStream);
    expect(stop).toHaveBeenCalledTimes(2);
    expect(() => hentikanKamera(null)).not.toThrow();
  });

  it("mengambil bingkai, mengecilkannya, dan mengompres ke JPEG kualitas 0,7", async () => {
    const gambar = vi.fn();
    const konteks = { drawImage: gambar };
    const kanvas = { width: 0, height: 0, getContext: vi.fn(() => konteks), toBlob: vi.fn((cb: (b: Blob | null) => void) => cb(new Blob(["jpeg"], { type: "image/jpeg" }))) };
    const asli = document.createElement.bind(document);
    vi.spyOn(document, "createElement").mockImplementation((tag: string) => (tag === "canvas" ? (kanvas as unknown as HTMLCanvasElement) : asli(tag)));
    const video = { videoWidth: 4000, videoHeight: 3000 } as HTMLVideoElement;
    const blob = await ambilFoto(video);
    expect(blob.type).toBe("image/jpeg");
    expect([kanvas.width, kanvas.height]).toEqual([1280, 960]);
    expect(gambar).toHaveBeenCalledWith(video, 0, 0, 1280, 960);
    expect(kanvas.toBlob).toHaveBeenCalledWith(expect.any(Function), "image/jpeg", 0.7);
  });
});

describe("lokasi", () => {
  it("meminta posisi sekali dengan akurasi tinggi dan tanpa posisi lama", async () => {
    const getCurrentPosition = vi.fn((...arg: unknown[]) => (arg[0] as (p: unknown) => void)({ coords: { latitude: -6.2, longitude: 106.8, accuracy: 12.5 } }));
    vi.stubGlobal("navigator", { geolocation: { getCurrentPosition } });
    const p = await ambilPosisi();
    expect(p).toEqual({ latitude: -6.2, longitude: 106.8, akurasiM: 12.5 });
    expect(getCurrentPosition).toHaveBeenCalledTimes(1);
    expect(getCurrentPosition.mock.calls[0]?.[2]).toMatchObject({ enableHighAccuracy: true, maximumAge: 0 });
  });

  it("memetakan penolakan, waktu habis, dan galat lain, dengan petunjuk perbaikan", async () => {
    const galat = (code: number) => {
      vi.stubGlobal("navigator", { geolocation: { getCurrentPosition: (_: unknown, tolak: (e: unknown) => void) => tolak({ code }) } });
      return ambilPosisi().catch((e: GalatPerangkat) => e.kode);
    };
    expect(await galat(1)).toBe("lokasi_ditolak");
    expect(await galat(3)).toBe("lokasi_habis_waktu");
    expect(await galat(2)).toBe("lokasi_gagal");
    vi.stubGlobal("navigator", {});
    expect(await ambilPosisi().catch((e: GalatPerangkat) => e.kode)).toBe("lokasi_tidak_didukung");
    expect(pesanGalatPerangkat(new GalatPerangkat("lokasi_ditolak"))).toContain("nyalakan GPS");
  });
});

describe("bulan", () => {
  it("menggeser bulan melewati batas tahun", () => {
    expect(geserBulan("2026-11", 1)).toBe("2026-12");
    expect(geserBulan("2026-12", 1)).toBe("2027-01");
    expect(geserBulan("2026-01", -1)).toBe("2025-12");
    expect(geserBulan("2026-11", -12)).toBe("2025-11");
  });
  it("menamai bulan dan menghitung hari dalam bulan", () => {
    expect(namaBulan("2026-11")).toBe("November 2026");
    expect(tanggalDalamBulan("2026-02")).toHaveLength(28);
    expect(tanggalDalamBulan("2028-02")).toHaveLength(29);
    expect(tanggalDalamBulan("2026-11").at(-1)).toBe("2026-11-30");
  });
  it("memberi nomor hari ISO dan label hari", () => {
    expect(nomorHariIso("2026-11-16")).toBe(1); // Senin
    expect(nomorHariIso("2026-11-22")).toBe(7); // Minggu
    expect(labelHari("2026-11-18")).toBe("Rab, 18 Nov");
  });
});
