import { ArrowDown, ArrowUp, Briefcase, CircleCheck, Plus, Search, X } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { usePreferensi, useSimpanPreferensi } from "../../api/matching";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { pesanGalat } from "../../lib/galat";

type Lowongan = components["schemas"]["LowonganPilihan"];
type Data = components["schemas"]["PreferensiBerkas"];

function Rincian({ l }: { l: Lowongan }) {
  return (
    <>
      <span className="font-semibold text-text">{l.judul}</span>
      <span className="block text-sm text-text-muted">
        {l.mitra}
        {l.lokasi ? ` · ${l.lokasi}` : ""}
      </span>
      {l.kompetensi && <span className="block text-sm text-text-muted">Kompetensi: {l.kompetensi}</span>}
    </>
  );
}

function Isi({ data, simpan }: { data: Data; simpan: ReturnType<typeof useSimpanPreferensi> }) {
  const awal = data.dipilih.map((l) => l.id);
  const [pilihan, setPilihan] = useState<string[]>(awal);
  const semua = new Map<string, Lowongan>([...data.dipilih, ...data.tersedia].map((l) => [l.id, l]));
  const berubah = pilihan.length !== awal.length || pilihan.some((id, i) => id !== awal[i]);
  const penuh = pilihan.length >= data.maks;
  const tersisa = data.tersedia.filter((l) => !pilihan.includes(l.id));

  const geser = (i: number, arah: -1 | 1) =>
    setPilihan((p) => {
      const j = i + arah;
      if (j < 0 || j >= p.length) return p;
      const baru = [...p];
      [baru[i], baru[j]] = [baru[j]!, baru[i]!];
      return baru;
    });

  if (!data.boleh_ubah) {
    return (
      <CardBody>
        {data.dipilih.length === 0 ? (
          <p className="text-sm text-text-muted">Tidak ada preferensi yang dipilih.</p>
        ) : (
          <ol className="flex list-decimal flex-col gap-3 pl-6">
            {data.dipilih.map((l) => (
              <li key={l.id}>
                <Rincian l={l} />
              </li>
            ))}
          </ol>
        )}
      </CardBody>
    );
  }

  return (
    <CardBody className="flex flex-col gap-6">
      <div>
        <h3 className="text-base font-bold text-text">
          Pilihan Anda ({pilihan.length} dari {data.maks})
        </h3>
        {pilihan.length === 0 ? (
          <p className="mt-2 text-sm text-text-muted">Belum ada pilihan. Pilih lowongan dari daftar di bawah; urutan pertama adalah yang paling Anda inginkan.</p>
        ) : (
          <ol className="mt-3 flex flex-col gap-3" aria-label="Pilihan Anda, urut dari yang paling diinginkan">
            {pilihan.map((id, i) => {
              const l = semua.get(id);
              if (!l) return null;
              return (
                <li key={id} className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface p-3">
                  <div className="flex min-w-0 items-start gap-3">
                    <span aria-hidden="true" className="flex size-8 shrink-0 items-center justify-center rounded-full bg-primary text-sm font-bold text-white">
                      {i + 1}
                    </span>
                    <div className="min-w-0">
                      <Rincian l={l} />
                    </div>
                  </div>
                  <div className="flex gap-1">
                    <Button varian="ghost" aria-label={`Naikkan ${l.judul}`} disabled={i === 0} onClick={() => geser(i, -1)}>
                      <ArrowUp className="size-4" aria-hidden="true" />
                    </Button>
                    <Button varian="ghost" aria-label={`Turunkan ${l.judul}`} disabled={i === pilihan.length - 1} onClick={() => geser(i, 1)}>
                      <ArrowDown className="size-4" aria-hidden="true" />
                    </Button>
                    <Button varian="ghost" aria-label={`Hapus ${l.judul} dari pilihan`} onClick={() => setPilihan((p) => p.filter((x) => x !== id))}>
                      <X className="size-4" aria-hidden="true" />
                    </Button>
                  </div>
                </li>
              );
            })}
          </ol>
        )}
      </div>

      <div>
        <h3 className="text-base font-bold text-text">Lowongan tersedia</h3>
        {data.tersedia.length === 0 ? (
          <EmptyState
            ikon={Briefcase}
            judul="Belum ada lowongan untuk program Anda"
            deskripsi="Lowongan dipublikasikan Biro Immersion setelah diajukan mitra. Cek kembali nanti; preferensi yang sudah Anda pilih tetap tersimpan."
          />
        ) : tersisa.length === 0 ? (
          <p className="mt-2 text-sm text-text-muted">Semua lowongan yang tersedia sudah Anda pilih.</p>
        ) : (
          <ul className="mt-3 flex flex-col gap-3">
            {tersisa.map((l) => (
              <li key={l.id} className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border p-3">
                <div className="min-w-0">
                  <Rincian l={l} />
                  <span className="block text-sm text-text-muted">Kuota {l.kuota}</span>
                </div>
                <Button varian="outline" aria-label={`Pilih ${l.judul}`} disabled={penuh} onClick={() => setPilihan((p) => [...p, l.id])}>
                  <Plus className="size-4" aria-hidden="true" />
                  Pilih
                </Button>
              </li>
            ))}
          </ul>
        )}
        {penuh && tersisa.length > 0 && <p className="mt-2 text-sm text-text-muted">Anda sudah memilih {data.maks} lowongan. Hapus satu pilihan bila ingin menggantinya.</p>}
      </div>

      {simpan.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(simpan.error)}
        </p>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button memproses={simpan.isPending} disabled={!berubah} onClick={() => simpan.mutate(pilihan)}>
          Simpan preferensi
        </Button>
        <p role="status" aria-live="polite" className="flex items-center gap-1.5 text-sm text-text-muted">
          {simpan.isSuccess && !berubah && (
            <>
              <CircleCheck className="size-4 text-success" aria-hidden="true" />
              Preferensi tersimpan.
            </>
          )}
        </p>
      </div>
    </CardBody>
  );
}

/**
 * Preferensi lowongan (maksimal 3) bagi mahasiswa berstatus Eligible atau Matching. Preferensi hanya masukan:
 * keputusan akhir ada pada shortlist Biro Immersion, keputusan mitra, dan penetapan Kepala Biro.
 */
export function KartuPreferensi({ berkasId }: { berkasId: string }) {
  const q = usePreferensi(berkasId);
  // Mutasi dipegang di sini agar pesan "tersimpan" bertahan walau daftar dimuat ulang dari server.
  const simpan = useSimpanPreferensi(berkasId);
  return (
    <Card aria-labelledby="judul-preferensi">
      <CardHeader
        id="judul-preferensi"
        judul="Preferensi lowongan"
        deskripsi="Pilih sampai 3 lowongan sesuai urutan keinginan Anda. Biro Immersion memakainya sebagai masukan; keputusan akhir ada pada mitra dan Biro."
        aksi={
          <Link to="/modul/lowongan" className={kelasButton("outline")}>
            <Search className="size-4" aria-hidden="true" />
            Bandingkan di Cari Magang
          </Link>
        }
      />
      {q.isPending ? (
        <p role="status" className="px-4 py-4 text-sm text-text-muted sm:px-6">
          Memuat lowongan…
        </p>
      ) : q.isError ? (
        <p role="alert" className="px-4 py-4 text-sm font-medium text-danger sm:px-6">
          {pesanGalat(q.error)}
        </p>
      ) : (
        <Isi key={q.data.dipilih.map((l) => l.id).join(",")} data={q.data} simpan={simpan} />
      )}
    </Card>
  );
}
