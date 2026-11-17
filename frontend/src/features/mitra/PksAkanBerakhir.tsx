import { CalendarClock, CircleCheck } from "lucide-react";
import { Link } from "react-router-dom";
import { usePksAkanBerakhir } from "../../api/mitra";
import { Card, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Lencana } from "../../components/ui/Lencana";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";

/** PKS berlaku yang berakhir dalam 90 hari. Urgensi ditandai teks dan ikon, tidak hanya warna. */
export function PksAkanBerakhir() {
  const q = usePksAkanBerakhir();
  return (
    <Card aria-labelledby="judul-pks-berakhir">
      <CardHeader id="judul-pks-berakhir" judul="PKS yang akan berakhir" deskripsi="Berlaku yang berakhir dalam 90 hari ke depan; perpanjang sebelum kedaluwarsa." />
      {q.isPending ? (
        <p role="status" className="px-4 py-6 text-sm text-text-muted sm:px-6">
          Memuat…
        </p>
      ) : q.isError ? (
        <p role="alert" className="px-4 py-6 text-sm font-medium text-danger sm:px-6">
          {pesanGalat(q.error)}
        </p>
      ) : q.data.length === 0 ? (
        <EmptyState ikon={CircleCheck} judul="Tidak ada PKS yang segera berakhir" deskripsi="Semua PKS berlaku masih lebih dari 90 hari. Peringatan muncul di sini otomatis." />
      ) : (
        <ul className="divide-y divide-border">
          {q.data.map((p) => (
            <li key={p.pks_id} className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
              <div>
                <Link to={`/modul/mitra/${p.mitra_id}`} className="font-semibold text-primary hover:underline">
                  {p.mitra}
                </Link>
                <p className="text-sm text-text-muted">
                  {p.nomor} · berakhir {formatTanggal(p.tanggal_berakhir)}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <Lencana ikon={CalendarClock} nada={p.sisa_hari <= 30 ? "bahaya" : "peringatan"}>
                  {p.sisa_hari === 0 ? "Berakhir hari ini" : `${p.sisa_hari} hari lagi`}
                </Lencana>
                {p.sudah_diperpanjang && <span className="text-sm font-semibold text-success">Perpanjangan sudah dibuat</span>}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
