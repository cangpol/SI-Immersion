import { useMutation } from "@tanstack/react-query";
import { CircleCheck, FileSearch, Upload } from "lucide-react";
import { useState, type ReactNode } from "react";
import { pesanGalat } from "../../lib/galat";
import { Button } from "./Button";
import { FormField } from "./FormField";
import { Input } from "./Input";

type Mode = "pratinjau" | "terapkan";

type Props<T> = {
  /** Mengirim berkas ke server; pratinjau tidak menyimpan apa pun. */
  kirim: (berkas: File, mode: Mode) => Promise<T>;
  hasil: (data: T) => ReactNode;
  /** Jumlah baris yang akan tersimpan; 0 mematikan tombol Terapkan. */
  jumlahDapatDiterapkan: (data: T) => number;
  onDiterapkan: (data: T) => void;
};

/** Pilih berkas CSV, lihat pratinjau, lalu terapkan. Mengganti berkas membatalkan pratinjau sebelumnya. */
export function ImporCsv<T>({ kirim, hasil, jumlahDapatDiterapkan, onDiterapkan }: Props<T>) {
  const [berkas, setBerkas] = useState<File>();
  const m = useMutation({
    mutationFn: async ({ file, mode }: { file: File; mode: Mode }) => ({ mode, data: await kirim(file, mode) }),
    onSuccess: ({ mode, data }) => {
      if (mode === "terapkan") onDiterapkan(data);
    },
  });
  const selesai = m.data?.mode === "terapkan";
  const jumlah = m.data ? jumlahDapatDiterapkan(m.data.data) : 0;
  const berjalan = m.isPending ? m.variables?.mode : undefined;

  return (
    <div className="flex flex-col gap-4">
      <div className="w-full sm:max-w-md">
        <FormField label="Berkas CSV" petunjuk="Format CSV dengan penyandian UTF-8.">
          {(p) => (
            <Input
              {...p}
              type="file"
              accept=".csv,text/csv"
              onChange={(e) => {
                setBerkas(e.target.files?.[0]);
                m.reset();
              }}
            />
          )}
        </FormField>
      </div>
      {(!m.data || selesai) && (
        <Button
          className="w-full sm:w-fit"
          varian={selesai ? "outline" : "primary"}
          disabled={!berkas}
          memproses={berjalan === "pratinjau"}
          onClick={() => berkas && m.mutate({ file: berkas, mode: "pratinjau" })}
        >
          <FileSearch className="size-4" aria-hidden="true" />
          Pratinjau
        </Button>
      )}
      {m.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(m.error)}
        </p>
      )}
      {m.data && (
        <section aria-label={selesai ? "Hasil penerapan" : "Hasil pratinjau"} className="flex flex-col gap-3 border-t border-border pt-4">
          <p className="flex items-center gap-2 font-semibold text-text" role="status">
            {selesai && <CircleCheck className="size-5 text-success" aria-hidden="true" />}
            {selesai ? "Sudah diterapkan." : "Pratinjau. Belum ada yang disimpan."}
          </p>
          {hasil(m.data.data)}
          {!selesai && (
            <Button
              className="w-full sm:w-fit"
              disabled={jumlah === 0 || !berkas}
              memproses={berjalan === "terapkan"}
              onClick={() => berkas && m.mutate({ file: berkas, mode: "terapkan" })}
            >
              <Upload className="size-4" aria-hidden="true" />
              {jumlah === 0 ? "Tidak ada yang dapat diterapkan" : `Terapkan ${jumlah} baris`}
            </Button>
          )}
        </section>
      )}
    </div>
  );
}

/** Baris CSV yang ditolak beserta alasannya. */
export function BarisDitolak({ daftar }: { daftar: { nomor: number; alasan: string }[] }) {
  if (daftar.length === 0) return null;
  return (
    <div>
      <h3 className="text-sm font-bold text-danger">{daftar.length} baris ditolak</h3>
      <ul aria-label="Baris ditolak" className="mt-1 max-h-72 overflow-y-auto text-sm">
        {daftar.map((d) => (
          <li key={d.nomor} className="border-b border-border py-1.5 text-text">
            <span className="font-semibold">Baris {d.nomor}:</span> {d.alasan}
          </li>
        ))}
      </ul>
    </div>
  );
}
