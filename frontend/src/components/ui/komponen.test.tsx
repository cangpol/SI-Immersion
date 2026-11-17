import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Inbox } from "lucide-react";
import { useState } from "react";
import { axe } from "vitest-axe";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";
import { ConfirmDialog } from "./ConfirmDialog";
import { EmptyState } from "./EmptyState";
import { FormField } from "./FormField";
import { Input } from "./Input";
import { StatusBadge, type StatusBerkas } from "./StatusBadge";
import { Stepper } from "./Stepper";
import { Tabel } from "./Tabel";
import { ToastProvider, useToast } from "./Toast";

const SEMUA_STATUS: StatusBerkas[] = [
  "draf", "diajukan", "terverifikasi", "eligible", "matching", "diterima_mitra", "ditempatkan", "la_lengkap", "berjalan",
  "intervensi", "selesai", "dinilai", "direkognisi", "ditutup", "tidak_lolos", "kedaluwarsa", "mengundurkan_diri", "dibatalkan",
];

describe("Button", () => {
  it("memiliki empat varian dan tinggi sentuh minimal 44 px", () => {
    render(
      <>
        <Button varian="primary">A</Button>
        <Button varian="outline">B</Button>
        <Button varian="ghost">C</Button>
        <Button varian="danger">D</Button>
      </>,
    );
    for (const t of screen.getAllByRole("button")) expect(t.className).toContain("min-h-11");
  });
  it("tidak bisa diklik saat memproses", async () => {
    const klik = vi.fn();
    render(<Button memproses onClick={klik}>Simpan</Button>);
    await userEvent.click(screen.getByRole("button"));
    expect(klik).not.toHaveBeenCalled();
  });
});

describe("StatusBadge", () => {
  it("setiap status tampil sebagai teks + ikon", () => {
    const { container } = render(
      <ul>
        {SEMUA_STATUS.map((s) => (
          <li key={s}>
            <StatusBadge status={s} label={`Label ${s}`} />
          </li>
        ))}
      </ul>,
    );
    for (const s of SEMUA_STATUS) expect(screen.getByText(`Label ${s}`)).toBeInTheDocument();
    expect(container.querySelectorAll("svg[aria-hidden='true']")).toHaveLength(SEMUA_STATUS.length);
  });
});

describe("Stepper", () => {
  it("menandai tahap berjalan dan tahap yang sudah lewat", () => {
    render(<Stepper tahap={4} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(8);
    expect(screen.getByText(/Tahap 4: sedang berjalan/).closest("li")).toHaveAttribute("aria-current", "step");
    expect(screen.getByText(/Tahap 3: selesai/)).toBeInTheDocument();
    expect(screen.getByText(/Tahap 5: belum/)).toBeInTheDocument();
  });
  it("status akhir: tidak ada tahap berjalan", () => {
    render(<Stepper tahap={null} />);
    expect(document.querySelector("[aria-current='step']")).toBeNull();
  });
});

describe("FormField", () => {
  it("menghubungkan label, pesan galat, dan kontrol", () => {
    render(<FormField label="Email" galat="Email belum benar.">{(p) => <Input {...p} />}</FormField>);
    const input = screen.getByLabelText("Email");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Email belum benar.");
    expect(screen.getByRole("alert")).toHaveTextContent("Email belum benar.");
  });
});

describe("ConfirmDialog", () => {
  function Contoh({ onKonfirmasi }: { onKonfirmasi: () => void }) {
    const [buka, setBuka] = useState(false);
    return (
      <>
        <Button onClick={() => setBuka(true)}>Buka</Button>
        <ConfirmDialog terbuka={buka} onTutup={() => setBuka(false)} judul="Tolak berkas?" deskripsi="Tindakan ini dicatat." labelKonfirmasi="Tolak" bahaya onKonfirmasi={onKonfirmasi} />
      </>
    );
  }
  it("Esc menutup dan fokus kembali ke pemicu", async () => {
    render(<Contoh onKonfirmasi={() => {}} />);
    const pemicu = screen.getByRole("button", { name: "Buka" });
    await userEvent.click(pemicu);
    expect(screen.getByRole("dialog", { name: "Tolak berkas?" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(pemicu).toHaveFocus();
  });
  it("konfirmasi memanggil aksi", async () => {
    const k = vi.fn();
    render(<Contoh onKonfirmasi={k} />);
    await userEvent.click(screen.getByRole("button", { name: "Buka" }));
    await userEvent.click(screen.getByRole("button", { name: "Tolak" }));
    expect(k).toHaveBeenCalledOnce();
  });
});

describe("Toast", () => {
  function Contoh({ urungkan }: { urungkan: () => void }) {
    const { tampilkan } = useToast();
    return <Button onClick={() => tampilkan({ judul: "Disembunyikan", urungkan })}>Tampil</Button>;
  }
  it("tombol Urungkan memanggil pemulihan", async () => {
    const urungkan = vi.fn();
    render(
      <ToastProvider>
        <Contoh urungkan={urungkan} />
      </ToastProvider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Tampil" }));
    await userEvent.click(await screen.findByRole("button", { name: "Urungkan" }));
    expect(urungkan).toHaveBeenCalledOnce();
  });
});

describe("Tabel", () => {
  const data = [{ id: "1", nama: "Ani" }, { id: "2", nama: "Budi" }];
  const kolom = [{ id: "nama", judul: "Nama", render: (b: { nama: string }) => b.nama }];
  function tampil(ubahCari = vi.fn(), ubahHalaman = vi.fn(), total = 25, nomor = 2, isi = data) {
    return render(
      <Tabel
        keterangan="Contoh"
        kolom={kolom}
        data={isi}
        kunci={(b) => b.id}
        cari={{ nilai: "", onUbah: ubahCari, placeholder: "Cari" }}
        halaman={{ nomor, ukuran: 10, total, onUbah: ubahHalaman }}
        kosong={<EmptyState ikon={Inbox} judul="Kosong" deskripsi="Belum ada." />}
      />,
    );
  }
  it("menampilkan rentang dan berpindah halaman", async () => {
    const ubahHalaman = vi.fn();
    tampil(vi.fn(), ubahHalaman);
    expect(screen.getByText("Menampilkan 11-20 dari 25")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Halaman berikutnya" }));
    expect(ubahHalaman).toHaveBeenCalledWith(3);
    await userEvent.click(screen.getByRole("button", { name: "Halaman sebelumnya" }));
    expect(ubahHalaman).toHaveBeenCalledWith(1);
  });
  it("pencarian ditunda lalu dikirim", async () => {
    const ubahCari = vi.fn();
    tampil(ubahCari);
    await userEvent.type(screen.getByRole("searchbox", { name: "Cari" }), "an");
    expect(ubahCari).not.toHaveBeenCalled();
    await waitFor(() => expect(ubahCari).toHaveBeenCalledWith("an"), { timeout: 1500 });
  });
  it("data kosong menampilkan empty state", () => {
    tampil(vi.fn(), vi.fn(), 0, 1, []);
    expect(screen.getByText("Kosong")).toBeInTheDocument();
  });
});

describe("aksesibilitas (axe)", () => {
  it("komponen utama tidak memiliki pelanggaran", async () => {
    const { container } = render(
      <main>
        <h1>Judul</h1>
        <h2>Bagian</h2>
        <Stepper tahap={5} />
        <StatusBadge status="eligible" label="Eligible" />
        <FormField label="Alasan" galat="Isi alasan.">{(p) => <Input {...p} />}</FormField>
        <EmptyState ikon={Inbox} judul="Kosong" deskripsi="Belum ada." aksi={<Button>Mulai</Button>} />
        <Tabel
          keterangan="Contoh"
          kolom={[{ id: "n", judul: "Nama", render: (b: { n: string }) => b.n }]}
          data={[{ n: "Ani" }]}
          kunci={(b) => b.n}
          cari={{ nilai: "", onUbah: () => {}, placeholder: "Cari" }}
          halaman={{ nomor: 1, ukuran: 10, total: 1, onUbah: () => {} }}
          kosong={null}
        />
      </main>,
    );
    const hasil = await axe(container);
    expect(hasil.violations).toEqual([]);
  });
});
