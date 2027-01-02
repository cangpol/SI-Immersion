export type BarisBatang = { label: string; nilai: number | null; teks: string };

/**
 * Grafik batang horizontal berwarna biru DENGAN tabel data di sampingnya: angka selalu terbaca sebagai teks, batangnya
 * hanya penguat visual (`aria-hidden`). Skala batang 0 sampai `maks`. Nilai kosong tampil sebagai "Belum ada data".
 */
export function TabelBatang({ keterangan, kolomLabel, kolomNilai, baris, maks = 100 }: { keterangan: string; kolomLabel: string; kolomNilai: string; baris: BarisBatang[]; maks?: number }) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[28rem] border-collapse text-left text-[15px]">
        <caption className="sr-only">{keterangan}</caption>
        <thead>
          <tr className="border-b border-border text-sm text-text-muted">
            <th scope="col" className="py-2 pr-3 font-semibold">
              {kolomLabel}
            </th>
            <th scope="col" className="w-1/2 py-2 pr-3 font-semibold">
              <span className="sr-only">Grafik</span>
            </th>
            <th scope="col" className="py-2 text-right font-semibold">
              {kolomNilai}
            </th>
          </tr>
        </thead>
        <tbody>
          {baris.map((b) => (
            <tr key={b.label} className="border-b border-border last:border-b-0">
              <th scope="row" className="py-2 pr-3 font-medium text-text">
                {b.label}
              </th>
              <td className="py-2 pr-3" aria-hidden="true">
                <div className="h-3 w-full rounded-full bg-surface">
                  {b.nilai !== null && <div className="h-3 rounded-full bg-primary bg-gradient-to-r from-primary to-sky" style={{ width: `${Math.min(100, Math.max(0, (b.nilai / maks) * 100))}%` }} />}
                </div>
              </td>
              <td className="py-2 text-right font-semibold text-text">{b.nilai === null ? <span className="font-normal text-text-muted">Belum ada data</span> : b.teks}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
