import * as RadixToast from "@radix-ui/react-toast";
import { CircleAlert, CircleCheck, X } from "lucide-react";
import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import { cn } from "../../lib/cn";

type Jenis = "sukses" | "galat";
type Isi = { id: number; jenis: Jenis; judul: string; pesan?: string; urungkan?: () => void };

type Konteks = { tampilkan: (isi: Omit<Isi, "id" | "jenis"> & { jenis?: Jenis }) => void };
const KonteksToast = createContext<Konteks | null>(null);

export function useToast(): Konteks {
  const k = useContext(KonteksToast);
  if (!k) throw new Error("useToast harus dipakai di dalam <ToastProvider>");
  return k;
}

let penghitung = 0;

/**
 * Toast dengan tombol "Urungkan" opsional. Urungkan HANYA untuk perubahan yang memang dibalik oleh klien
 * (mis. menyembunyikan tampilan). Aksi status Berkas tidak diberi Urungkan: pembalikannya adalah aksi lain
 * di mesin status, bukan jalan pintas dari antarmuka.
 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [daftar, setDaftar] = useState<Isi[]>([]);
  const tampilkan = useCallback<Konteks["tampilkan"]>((isi) => {
    penghitung += 1;
    setDaftar((d) => [...d, { ...isi, id: penghitung, jenis: isi.jenis ?? "sukses" }]);
  }, []);
  const nilai = useMemo(() => ({ tampilkan }), [tampilkan]);
  const hapus = (id: number) => setDaftar((d) => d.filter((x) => x.id !== id));

  return (
    <KonteksToast.Provider value={nilai}>
      <RadixToast.Provider swipeDirection="right" label="Pemberitahuan">
        {children}
        {daftar.map((t) => (
          <RadixToast.Root
            key={t.id}
            duration={t.urungkan || t.jenis === "galat" ? 8000 : 5000}
            onOpenChange={(buka) => !buka && hapus(t.id)}
            className={cn(
              "flex items-start gap-3 rounded-kartu border bg-card p-4 shadow-lg [animation:geser-masuk_.2s_ease-out]",
              t.jenis === "galat" ? "border-danger" : "border-border",
            )}
          >
            {t.jenis === "galat" ? (
              <CircleAlert className="mt-0.5 size-5 shrink-0 text-danger" aria-hidden="true" />
            ) : (
              <CircleCheck className="mt-0.5 size-5 shrink-0 text-success" aria-hidden="true" />
            )}
            <div className="min-w-0 flex-1">
              <RadixToast.Title className="text-sm font-bold text-text">{t.judul}</RadixToast.Title>
              {t.pesan && <RadixToast.Description className="mt-0.5 text-sm text-text-muted">{t.pesan}</RadixToast.Description>}
              {t.urungkan && (
                <RadixToast.Action altText="Urungkan perubahan ini" asChild>
                  <button
                    type="button"
                    onClick={t.urungkan}
                    className="mt-2 inline-flex min-h-11 items-center rounded-lg px-2 text-sm font-semibold text-primary hover:bg-surface"
                  >
                    Urungkan
                  </button>
                </RadixToast.Action>
              )}
            </div>
            <RadixToast.Close aria-label="Tutup pemberitahuan" className="flex size-11 shrink-0 items-center justify-center rounded-lg text-text-muted hover:bg-surface">
              <X className="size-4" aria-hidden="true" />
            </RadixToast.Close>
          </RadixToast.Root>
        ))}
        <RadixToast.Viewport className="fixed bottom-20 right-4 z-[60] flex w-[calc(100%-2rem)] max-w-sm flex-col gap-2 outline-none md:bottom-4" />
      </RadixToast.Provider>
    </KonteksToast.Provider>
  );
}
