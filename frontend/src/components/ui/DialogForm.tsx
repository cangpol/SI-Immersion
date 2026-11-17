import * as Dialog from "@radix-ui/react-dialog";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { Button } from "./Button";

type Props = {
  judul: string;
  deskripsi: string;
  labelKirim: string;
  onTutup: () => void;
  onKirim: () => void;
  memproses?: boolean;
  /** Pesan galat dari server. */
  galat?: string | null;
  children: ReactNode;
};

/**
 * Dialog berisi formulir. Dipasang hanya saat terbuka (pemanggil yang merender kondisinya); fokus kembali ke elemen
 * yang memicunya saat ditutup.
 */
export function DialogForm({ judul, deskripsi, labelKirim, onTutup, onKirim, memproses, galat, children }: Props) {
  const [pemicu] = useState(() => (document.activeElement instanceof HTMLElement ? document.activeElement : null));
  useEffect(() => () => pemicu?.focus(), [pemicu]);
  const kirim = (e: FormEvent) => {
    e.preventDefault();
    onKirim();
  };
  return (
    <Dialog.Root open onOpenChange={(buka) => !buka && !memproses && onTutup()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 max-h-[90vh] w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-kartu border border-border bg-card p-5 shadow-xl sm:p-6">
          <Dialog.Title className="font-judul text-lg font-bold text-text">{judul}</Dialog.Title>
          <Dialog.Description className="mt-1.5 text-sm text-text-muted">{deskripsi}</Dialog.Description>
          <form onSubmit={kirim} className="mt-4 flex flex-col gap-4" noValidate>
            {children}
            {galat && (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {galat}
              </p>
            )}
            <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
              <Button varian="outline" onClick={onTutup} disabled={memproses}>
                Batal
              </Button>
              <Button type="submit" memproses={memproses}>
                {labelKirim}
              </Button>
            </div>
          </form>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
