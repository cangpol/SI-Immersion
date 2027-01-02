import * as Dialog from "@radix-ui/react-dialog";
import { Loader2, LogOut, Menu, Settings, X } from "lucide-react";
import { useState } from "react";
import { Link, Navigate, NavLink, Outlet, useLocation } from "react-router-dom";
import { useSaya } from "../api/kueri";
import { Button, kelasButton } from "../components/ui/Button";
import { cn } from "../lib/cn";
import { HalamanDepan } from "../features/depan/HalamanDepan";
import { wajibGantiSandi } from "../features/auth/sandi";
import { useKeluar } from "../features/auth/useKeluar";
import { LABEL_PERAN } from "../lib/peran";
import { BERANDA, itemMenu, type ItemMenu } from "./menu";

function TautanMenu({ item, gaya }: { item: ItemMenu; gaya: "samping" | "bawah" }) {
  return (
    <NavLink
      to={item.path}
      end={item.path === "/"}
      className={({ isActive }) =>
        cn(
          gaya === "samping"
            ? "flex min-h-11 items-center gap-3 rounded-xl px-3 text-[15px] font-medium transition-colors"
            : "flex min-h-14 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-xs font-medium",
          gaya === "samping"
            ? isActive
              ? "bg-primary/10 font-semibold text-primary"
              : "text-text-muted hover:bg-surface hover:text-navy"
            : isActive
              ? "text-primary"
              : "text-text-muted",
        )
      }
    >
      <item.ikon className="size-5 shrink-0" aria-hidden="true" />
      {item.label}
    </NavLink>
  );
}

/** Kerangka halaman setelah masuk: sidebar navy (desktop), bottom navigation (mahasiswa di HP), header nama + peran. */
export function Layout() {
  const saya = useSaya();
  const lokasi = useLocation();
  const [drawer, setDrawer] = useState(false);
  const keluar = useKeluar();

  if (saya.isPending) {
    return (
      <div className="flex min-h-screen items-center justify-center" role="status">
        <Loader2 className="size-6 animate-spin text-primary" aria-hidden="true" />
        <span className="sr-only">Memuat…</span>
      </div>
    );
  }
  // Akun dengan kata sandi sementara: server menolak semua hal lain, jadi langsung ke layar ganti kata sandi.
  if (wajibGantiSandi(saya.error)) return <Navigate to="/ganti-sandi" replace />;
  if (saya.isError) {
    return (
      <div className="mx-auto flex min-h-screen max-w-md flex-col items-center justify-center gap-3 px-4 text-center">
        <h1 className="text-xl font-bold">Server tidak terjangkau</h1>
        <p className="text-text-muted">Periksa sambungan Anda, lalu muat ulang halaman ini.</p>
        <Button onClick={() => void saya.refetch()}>Coba lagi</Button>
      </div>
    );
  }
  // Belum masuk: alamat utama menampilkan halaman depan publik; alamat lain dialihkan ke halaman login.
  if (!saya.data) return lokasi.pathname === "/" ? <HalamanDepan /> : <Navigate to="/login" replace />;

  const pengguna = saya.data;
  const hanyaMahasiswa = pengguna.peran.every((p) => p.peran === "mahasiswa");
  const menu: ItemMenu[] = [BERANDA, ...pengguna.menu.map((kode) => itemMenu(kode, hanyaMahasiswa))];
  const peran = pengguna.peran.map((p) => LABEL_PERAN[p.peran]).join(", ");

  const isiMenu = (gaya: "samping" | "bawah") => menu.map((m) => <TautanMenu key={m.kode} item={m} gaya={gaya} />);

  return (
    <div className="min-h-screen md:pl-64">
      <a
        href="#konten"
        className="sr-only focus:not-sr-only focus:fixed focus:left-2 focus:top-2 focus:z-[70] focus:rounded-lg focus:bg-card focus:px-4 focus:py-2 focus:font-semibold focus:text-primary"
      >
        Lewati ke konten utama
      </a>

      <aside className="fixed inset-y-0 left-0 hidden w-64 flex-col border-r border-border bg-card p-4 md:flex" aria-label="Navigasi utama">
        <div className="flex items-center gap-3 border-b border-border px-3 pb-4 pt-2">
          <img src="/logo.png" alt="" aria-hidden="true" className="size-9 rounded-lg" />
          <p className="leading-tight">
            <span className="teks-gradasi block font-judul text-lg font-extrabold tracking-wide">IMMERSION</span>
            <span className="block text-xs text-text-muted">Universitas Pignatelli Triputra</span>
          </p>
        </div>
        <p className="mt-4 px-3 text-xs font-semibold uppercase tracking-widest text-text-muted">Menu</p>
        <nav className="mt-2 flex flex-1 flex-col gap-1 overflow-y-auto" aria-label="Menu">
          {isiMenu("samping")}
        </nav>
      </aside>

      <header className="sticky top-0 z-30 flex items-center gap-3 border-b border-border bg-card/95 px-4 py-2.5 backdrop-blur sm:px-6">
        {!hanyaMahasiswa && (
          <Dialog.Root open={drawer} onOpenChange={setDrawer}>
            <Dialog.Trigger asChild>
              <Button varian="ghost" className="md:hidden" aria-label="Buka menu">
                <Menu className="size-5" aria-hidden="true" />
              </Button>
            </Dialog.Trigger>
            <Dialog.Portal>
              <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
              <Dialog.Content className="fixed inset-y-0 left-0 z-50 flex w-72 max-w-[85%] flex-col bg-card p-4" onClick={(e) => e.target instanceof HTMLAnchorElement && setDrawer(false)}>
                <div className="flex items-center justify-between px-3 py-2">
                  <div className="flex items-center gap-3">
                    <img src="/logo.png" alt="" aria-hidden="true" className="size-9 rounded-lg" />
                    <Dialog.Title className="leading-tight">
                      <span className="teks-gradasi block font-judul text-lg font-extrabold tracking-wide">IMMERSION</span>
                      <span className="block text-xs font-normal text-text-muted">Universitas Pignatelli Triputra</span>
                    </Dialog.Title>
                  </div>
                  <Dialog.Close aria-label="Tutup menu" className="flex size-11 items-center justify-center rounded-lg text-navy hover:bg-surface">
                    <X className="size-5" aria-hidden="true" />
                  </Dialog.Close>
                </div>
                <Dialog.Description className="sr-only">Daftar modul yang boleh Anda buka</Dialog.Description>
                <nav className="mt-2 flex flex-col gap-1" aria-label="Menu">
                  {isiMenu("samping")}
                </nav>
              </Dialog.Content>
            </Dialog.Portal>
          </Dialog.Root>
        )}
        {hanyaMahasiswa && (
          <div className="flex shrink-0 items-center gap-2 md:hidden">
            <img src="/logo.png" alt="" aria-hidden="true" className="size-7" />
            <p className="teks-gradasi font-judul text-base font-extrabold tracking-wide">IMMERSION</p>
          </div>
        )}
        <div className="ml-auto flex min-w-0 items-center gap-1.5 sm:gap-3">
          <div className="min-w-0 text-right">
            <p className="truncate text-sm font-bold text-text">{pengguna.nama}</p>
            <p className="truncate text-xs text-text-muted">{peran}</p>
          </div>
          <span aria-hidden="true" className="gradasi-tombol hidden size-10 shrink-0 items-center justify-center rounded-full font-judul text-base font-bold text-white sm:flex">
            {pengguna.nama.trim().charAt(0).toUpperCase()}
          </span>
          <Link to="/pengaturan" aria-label="Pengaturan" className={kelasButton("ghost", "shrink-0 px-2.5 sm:px-4")}>
            <Settings className="size-4" aria-hidden="true" />
            <span className="hidden sm:inline">Pengaturan</span>
          </Link>
          <Button varian="outline" onClick={() => keluar.mutate()} memproses={keluar.isPending} aria-label="Keluar" className="shrink-0 px-2.5 sm:px-4">
            <LogOut className="size-4" aria-hidden="true" />
            <span className="hidden sm:inline">Keluar</span>
          </Button>
        </div>
      </header>

      <main id="konten" tabIndex={-1} className={cn("mx-auto max-w-6xl px-4 py-5 sm:px-6 sm:py-8", hanyaMahasiswa && "pb-24 md:pb-8")}>
        <Outlet />
        <footer className="mt-8 flex flex-col gap-1 border-t border-border pt-4 text-xs text-text-muted sm:flex-row sm:items-center sm:justify-between">
          <span>Portal Immersion Universitas Pignatelli Triputra</span>
          {/* Syarat lisensi template DropX Admin: kredit dan tautan ini wajib tetap terlihat. */}
          <span>
            Designed &amp; developed by{" "}
            <a href="https://datadropx.net" target="_blank" rel="noopener" className="font-semibold text-primary underline-offset-2 hover:underline">
              DataDropX
            </a>
          </span>
        </footer>
      </main>

      {hanyaMahasiswa && (
        <nav className="fixed inset-x-0 bottom-0 z-30 flex border-t border-border bg-card md:hidden" aria-label="Menu mahasiswa">
          {isiMenu("bawah")}
        </nav>
      )}
    </div>
  );
}
