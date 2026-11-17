import { Lock } from "lucide-react";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { formatDesimal, formatTanggalJam } from "../../lib/format";

export type DataAkademikTampil = {
  nim: string;
  nama: string;
  prodi: string;
  ipk: number;
  sks_lulus: number;
  semester: number;
  status_aktif: boolean;
  disinkronkan_pada: string;
};

/**
 * Data akademik dari SIAKAD. Ditampilkan sebagai teks terkunci, BUKAN kolom isian: satu-satunya sumber data
 * ini adalah SIAKAD, dan tidak ada tempat di portal untuk mengetik atau mengubahnya.
 */
export function KartuAkademik({ d }: { d: DataAkademikTampil }) {
  const baris: [string, string][] = [
    ["NIM", d.nim],
    ["Program studi", d.prodi],
    ["Semester", String(d.semester)],
    ["SKS lulus", String(d.sks_lulus)],
    ["IPK", formatDesimal(d.ipk)],
    ["Status di SIAKAD", d.status_aktif ? "Aktif" : "Tidak aktif"],
  ];
  return (
    <Card aria-labelledby="judul-akademik">
      <CardHeader
        id="judul-akademik"
        judul="Data akademik"
        deskripsi={`Dari SIAKAD, terakhir disinkronkan ${formatTanggalJam(d.disinkronkan_pada)}.`}
        aksi={
          <span className="inline-flex items-center gap-1.5 rounded-full bg-slate-100 px-2.5 py-1 text-sm font-semibold text-slate-700">
            <Lock className="size-4" aria-hidden="true" />
            Terkunci
          </span>
        }
      />
      <CardBody>
        <dl className="grid grid-cols-2 gap-x-4 gap-y-3 sm:grid-cols-3">
          {baris.map(([k, v]) => (
            <div key={k}>
              <dt className="text-sm text-text-muted">{k}</dt>
              <dd className="font-semibold text-text">{v}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-4 text-sm text-text-muted">
          Data ini berasal dari SIAKAD dan tidak dapat diubah di portal. Bila ada yang keliru, hubungi BAA agar SIAKAD diperbaiki; portal akan mengikuti sinkronisasi berikutnya.
        </p>
      </CardBody>
    </Card>
  );
}
