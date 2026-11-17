import * as Dialog from "@radix-ui/react-dialog";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "./Button";

type Props = {
  terbuka: boolean;
  onTutup: () => void;
  judul: string;
  deskripsi: string;
  labelKonfirmasi: string;
  /** Aksi merusak atau tidak mudah dibalik: tombol konfirmasi merah. */
  bahaya?: boolean;
  memproses?: boolean;
  onKonfirmasi: () => void;
  /** Isian tambahan, mis. alasan. */
  children?: ReactNode;
  /** Pesan galat dari server bila konfirmasi gagal. */
  galat?: string | null;
};

/**
 * Fokus terkunci di dalam dialog dan Esc menutup (Radix Dialog). Dialog dipasang hanya saat terbuka; elemen yang
 * fokus saat dibuka (mis. tombol baris tabel) dicatat dan fokus dikembalikan ke sana saat ditutup.
 */
export function ConfirmDialog(props: Props) {
  return props.terbuka ? <IsiDialog {...props} /> : null;
}

function IsiDialog({ onTutup, judul, deskripsi, labelKonfirmasi, bahaya, memproses, onKonfirmasi, children, galat }: Props) {
  const [pemicu] = useState(() => (document.activeElement instanceof HTMLElement ? document.activeElement : null));
  useEffect(() => () => pemicu?.focus(), [pemicu]);
  return (
    <Dialog.Root open onOpenChange={(buka) => !buka && !memproses && onTutup()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[calc(100%-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 rounded-kartu border border-border bg-card p-5 shadow-xl sm:p-6">
          <Dialog.Title className="font-judul text-lg font-bold text-text">{judul}</Dialog.Title>
          <Dialog.Description className="mt-1.5 text-sm text-text-muted">{deskripsi}</Dialog.Description>
          {children && <div className="mt-4">{children}</div>}
          {galat && (
            <p role="alert" className="mt-3 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {galat}
            </p>
          )}
          <div className="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button varian="outline" onClick={onTutup} disabled={memproses}>
              Batal
            </Button>
            <Button varian={bahaya ? "danger" : "primary"} onClick={onKonfirmasi} memproses={memproses}>
              {labelKonfirmasi}
            </Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
