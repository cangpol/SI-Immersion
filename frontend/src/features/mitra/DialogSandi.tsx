import * as Dialog from "@radix-ui/react-dialog";
import { Copy } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { useToast } from "../../components/ui/Toast";

/** Kata sandi sementara hanya tampil sekali, tidak disimpan di server maupun di peramban. */
export function DialogSandi({ judul, deskripsi, sandi, onTutup }: { judul: string; deskripsi: string; sandi: string; onTutup: () => void }) {
  const { tampilkan } = useToast();
  const salin = async () => {
    try {
      await navigator.clipboard.writeText(sandi);
      tampilkan({ judul: "Kata sandi disalin" });
    } catch {
      tampilkan({ jenis: "galat", judul: "Tidak dapat menyalin", pesan: "Salin kata sandi secara manual dari kotak di atas." });
    }
  };
  return (
    <Dialog.Root open onOpenChange={(buka) => !buka && onTutup()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[calc(100%-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 rounded-kartu border border-border bg-card p-5 shadow-xl sm:p-6">
          <Dialog.Title className="font-judul text-lg font-bold text-text">{judul}</Dialog.Title>
          <Dialog.Description className="mt-1.5 text-sm text-text-muted">{deskripsi}</Dialog.Description>
          <p className="mt-4 select-all break-all rounded-lg border border-border bg-surface px-3 py-3 text-center font-mono text-lg font-bold tracking-wide" aria-label="Kata sandi sementara">
            {sandi}
          </p>
          <div className="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button varian="outline" onClick={() => void salin()}>
              <Copy className="size-4" aria-hidden="true" />
              Salin
            </Button>
            <Button onClick={onTutup}>Sudah saya catat</Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
