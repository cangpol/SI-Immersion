import { render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { axe } from "vitest-axe";
import { describe, expect, it } from "vitest";
import { HalamanDepan } from "./HalamanDepan";

const tampil = () => render(<MemoryRouter><HalamanDepan /></MemoryRouter>);

describe("Halaman depan publik", () => {
  it("menjelaskan program: empat skema, delapan tahap dengan empat gate, syarat, mitra, dan tanya jawab", () => {
    tampil();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Belajar langsung di dunia industri, diakui 40 SKS");
    const skema = screen.getByRole("region", { name: /Pilih jalur/ });
    for (const nama of ["Internship/Co-op", "Research & Outreach", "Entrepreneurship", "Learning Experience"]) expect(within(skema).getByRole("heading", { name: nama })).toBeInTheDocument();
    const alur = screen.getByRole("list", { name: "Delapan tahap Immersion" });
    expect(alur.querySelectorAll(":scope > li")).toHaveLength(8);
    for (const gate of ["Gate Program Readiness", "Gate Eligibility", "Gate Placement", "Gate Completion"]) expect(within(alur).getByText(new RegExp(gate))).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Bergabung sebagai mitra Immersion" })).toBeInTheDocument();
    expect(screen.getAllByRole("group").length + document.querySelectorAll("details").length).toBeGreaterThanOrEqual(6);
  });

  it("semua tombol masuk menuju /login dan satu tombol primary per blok bertujuan jelas", () => {
    tampil();
    const masuk = screen.getAllByRole("link", { name: /^Masuk( ke portal| dan mulai pendaftaran| sebagai mitra)?$/ });
    expect(masuk.length).toBeGreaterThanOrEqual(4);
    for (const tautan of masuk) expect(tautan).toHaveAttribute("href", "/login");
    expect(screen.getByRole("link", { name: "Hubungi Biro Kerja Sama" })).toHaveAttribute("href", expect.stringContaining("mailto:info@upitra.ac.id"));
  });

  it("footer: ajakan satu tombol primary, kolom tautan, kontak, dan kembali ke atas", () => {
    tampil();
    const footer = screen.getByRole("contentinfo");
    const ajakan = within(footer).getByRole("region", { name: /Siap memulai perjalanan IMMERSION/ });
    expect(within(ajakan).getAllByRole("link")).toHaveLength(1); // satu tombol per kartu
    expect(within(ajakan).getByRole("link", { name: /Masuk ke portal/ })).toHaveAttribute("href", "/login");
    for (const nama of ["Jelajahi", "Bantuan"]) expect(within(footer).getByRole("navigation", { name: nama })).toBeInTheDocument();
    expect(within(footer).getByRole("link", { name: "Empat skema" })).toHaveAttribute("href", "#skema");
    expect(within(footer).getByRole("link", { name: "info@upitra.ac.id" })).toHaveAttribute("href", "mailto:info@upitra.ac.id");
    expect(within(footer).getByRole("link", { name: "Kembali ke atas" })).toHaveAttribute("href", "#konten");
    expect(within(footer).getByText("Universitas Pignatelli Triputra", { selector: "span" })).toBeInTheDocument();
  });

  it("tidak menampilkan angka syarat akademik, statistik peserta, atau nama mitra karangan", () => {
    tampil();
    const teks = document.body.textContent ?? "";
    expect(teks).not.toMatch(/IPK\s*(minimal|minimum)?\s*\d|\b80\s*SKS/i);
    expect(teks).not.toMatch(/\b\d{2,}\s*(mitra|mahasiswa|peserta)\b/i);
  });

  it("tidak punya pelanggaran aksesibilitas", async () => {
    const { container } = tampil();
    expect((await axe(container, { rules: { "color-contrast": { enabled: false } } })).violations).toEqual([]);
  });
});
