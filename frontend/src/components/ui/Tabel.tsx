import { ChevronLeft, ChevronRight, Search } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { cn } from "../../lib/cn";
import { Button } from "./Button";
import { Input } from "./Input";

export type Kolom<T> = {
  id: string;
  judul: string;
  render: (baris: T) => ReactNode;
  /** Disembunyikan di layar sempit (HP) agar tidak perlu menggulir ke samping. */
  sembunyikanDiHp?: boolean;
  /** Rata kanan, mis. kolom aksi. */
  kanan?: boolean;
};

type Props<T> = {
  /** Nama tabel untuk pembaca layar. */
  keterangan: string;
  kolom: Kolom<T>[];
  data: T[];
  kunci: (baris: T) => string;
  /** Pencarian dan paginasi dijalankan server (daftar bisa besar); tabel hanya menampilkan. */
  cari: { nilai: string; onUbah: (nilai: string) => void; placeholder: string };
  halaman: { nomor: number; ukuran: number; total: number; onUbah: (nomor: number) => void };
  memuat?: boolean;
  /** Ditampilkan bila data kosong. */
  kosong: ReactNode;
};

export function Tabel<T>({ keterangan, kolom, data, kunci, cari, halaman, memuat, kosong }: Props<T>) {
  // Pencarian ditunda 300 ms agar tidak mengirim request di setiap ketukan.
  const [teks, setTeks] = useState(cari.nilai);
  const { nilai: nilaiCari, onUbah: ubahCari } = cari;
  useEffect(() => {
    if (teks === nilaiCari) return;
    const t = setTimeout(() => ubahCari(teks), 300);
    return () => clearTimeout(t);
  }, [teks, nilaiCari, ubahCari]);

  const jumlahHalaman = Math.max(1, Math.ceil(halaman.total / halaman.ukuran));
  const awal = halaman.total === 0 ? 0 : (halaman.nomor - 1) * halaman.ukuran + 1;
  const akhir = Math.min(halaman.nomor * halaman.ukuran, halaman.total);
  const sedangMencari = nilaiCari.trim() !== "";

  return (
    <div>
      <div className="relative border-b border-border px-4 py-3 sm:px-6">
        <label htmlFor="cari-tabel" className="sr-only">
          Cari
        </label>
        <Search className="pointer-events-none absolute left-7 top-1/2 size-4 -translate-y-1/2 text-text-muted sm:left-9" aria-hidden="true" />
        <Input id="cari-tabel" type="search" value={teks} onChange={(e) => setTeks(e.target.value)} placeholder={cari.placeholder} className="pl-9" />
      </div>

      {data.length === 0 && !memuat && !sedangMencari ? (
        kosong
      ) : data.length === 0 && !memuat ? (
        <p className="px-4 py-8 text-center text-sm text-text-muted sm:px-6" role="status">
          Tidak ada hasil untuk &ldquo;{nilaiCari}&rdquo;. Periksa ejaan nama atau NIM, atau hapus kata pencarian.
        </p>
      ) : (
        <div className="overflow-x-auto" aria-busy={memuat || undefined}>
          <table className="w-full text-left text-[15px]">
            <caption className="sr-only">{keterangan}</caption>
            <thead>
              <tr className="border-b border-border text-sm text-text-muted">
                {kolom.map((k) => (
                  <th key={k.id} scope="col" className={cn("px-4 py-2.5 font-semibold sm:px-6", k.sembunyikanDiHp && "hidden md:table-cell", k.kanan && "text-right")}>
                    {k.judul}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className={cn(memuat && "opacity-60")}>
              {data.map((baris) => (
                <tr key={kunci(baris)} className="border-b border-border last:border-0">
                  {kolom.map((k) => (
                    <td key={k.id} className={cn("px-4 py-3 align-middle sm:px-6", k.sembunyikanDiHp && "hidden md:table-cell", k.kanan && "text-right")}>
                      {k.render(baris)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {halaman.total > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 text-sm text-text-muted sm:px-6">
          <p aria-live="polite">
            Menampilkan {awal}-{akhir} dari {halaman.total}
          </p>
          <div className="flex items-center gap-1">
            <Button varian="ghost" aria-label="Halaman sebelumnya" disabled={halaman.nomor <= 1} onClick={() => halaman.onUbah(halaman.nomor - 1)}>
              <ChevronLeft className="size-4" aria-hidden="true" />
            </Button>
            <span>
              Halaman {halaman.nomor} dari {jumlahHalaman}
            </span>
            <Button varian="ghost" aria-label="Halaman berikutnya" disabled={halaman.nomor >= jumlahHalaman} onClick={() => halaman.onUbah(halaman.nomor + 1)}>
              <ChevronRight className="size-4" aria-hidden="true" />
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
