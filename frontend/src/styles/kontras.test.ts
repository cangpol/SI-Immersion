/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** Menghitung rasio kontras WCAG 2.x antara dua warna heks. */
function luminans(heks: string): number {
  const n = heks.replace("#", "");
  const kanal = (i: number) => {
    const c = parseInt(n.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * kanal(0) + 0.7152 * kanal(2) + 0.0722 * kanal(4);
}
function rasio(a: string, b: string): number {
  const [la, lb] = [luminans(a), luminans(b)];
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

// Token dibaca dari CSS (satu sumber), bukan disalin ke tes. Tes dijalankan dari folder frontend/ (npm run test).
const css = readFileSync("src/styles/index.css", "utf8");
const token = (nama: string): string => {
  const cocok = css.match(new RegExp(`--color-${nama}:\\s*(#[0-9a-fA-F]{6})`));
  if (!cocok?.[1]) throw new Error(`token --color-${nama} tidak ditemukan di index.css`);
  return cocok[1];
};

// Latar tinta badge (kelas Tailwind bawaan yang dipakai StatusBadge).
const LATAR_BADGE = { biru: "#eff6ff", hijau: "#f0fdf4", kuning: "#fffbeb", merah: "#fef2f2", abu: "#f1f5f9" };

describe("kontras warna (WCAG AA, teks normal minimal 4,5:1)", () => {
  const pasangan: Array<[string, string, string]> = [
    ["teks di atas kartu", token("text"), token("card")],
    ["teks di atas latar halaman", token("text"), token("surface")],
    ["teks redup di atas kartu", token("text-muted"), token("card")],
    ["teks redup di atas latar halaman", token("text-muted"), token("surface")],
    ["teks putih di atas tombol primary", "#ffffff", token("primary")],
    ["teks putih di atas tombol primary (hover)", "#ffffff", token("primary-hover")],
    ["teks putih di atas tombol bahaya", "#ffffff", token("danger")],
    ["teks putih di atas navy", "#ffffff", token("navy")],
    ["tautan primary di atas kartu", token("primary"), token("card")],
    ["tautan primary di atas latar halaman", token("primary"), token("surface")],
    ["teks navy di atas kuning aksen", token("navy"), token("aksen")],
    ["teks navy di atas biru langit (kartu angka)", token("navy"), token("sky")],
    ["teks navy di atas awal gradasi langit", token("navy"), "#84cee7"],
    ["teks putih di atas ujung gelap gradasi tombol", "#ffffff", "#18218c"],
    ["teks judul gradasi (awal) di atas kartu", "#18238d", token("card")],
    ["teks judul gradasi (akhir) di atas kartu", "#016abd", token("card")],
    ["teks judul gradasi (akhir) di atas latar halaman", "#016abd", token("surface")],
    ["teks galat di atas kartu", token("danger"), token("card")],
    ["badge info", token("primary"), LATAR_BADGE.biru],
    ["badge sukses", token("success"), LATAR_BADGE.hijau],
    ["badge peringatan", token("warning"), LATAR_BADGE.kuning],
    ["badge bahaya", token("danger"), LATAR_BADGE.merah],
    ["badge netral", "#334155", LATAR_BADGE.abu],
    ["navy di atas sky (angka tahap selesai)", token("navy"), token("sky")],
  ];
  it.each(pasangan)("%s", (_nama, depan, belakang) => {
    expect(rasio(depan, belakang)).toBeGreaterThanOrEqual(4.5);
  });
});
