import { CalendarDays, ChevronDown, FolderOpen } from "lucide-react";
import { Link } from "react-router-dom";
import type { MingguLogbook } from "../../api/pelaksanaan";
import { useDaftarLogbook } from "../../api/pelaksanaan";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { formatTanggal, formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaLogbook, LencanaTerlambat } from "./lencana";

function rentang(m: MingguLogbook): string {
  return `${formatTanggal(m.minggu_mulai)} sampai ${formatTanggal(m.minggu_selesai)}`;
}

function KartuMinggu({ m }: { m: MingguLogbook }) {
  const aksi = m.status === "belum_diisi" ? "Isi logbook" : m.status === "draf" ? "Lanjutkan" : "Lihat";
  const utama = m.bisa_diisi;
  return (
    <li>
      <Card className="flex flex-col gap-3 p-4">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h2 className="text-base font-bold text-text">Minggu ke-{m.nomor}</h2>
            <p className="text-sm text-text-muted">{rentang(m)}</p>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <LencanaLogbook status={m.status} label={m.status_label} />
            {m.terlambat && m.status !== "divalidasi_pembimbing" && <LencanaTerlambat />}
          </div>
        </div>
        <p className="text-sm text-text-muted">
          {m.jumlah_hari_terisi} dari 7 hari terisi · tenggat {formatTanggalJam(m.tenggat)}
        </p>
        <Link
          to={`/modul/pelaksanaan/logbook/${m.minggu_mulai}`}
          aria-label={`${aksi} minggu ke-${m.nomor}`}
          className={kelasButton(utama ? "primary" : "outline", "w-full sm:w-auto sm:self-start")}
        >
          {aksi}
        </Link>
      </Card>
    </li>
  );
}

const MINGGU_PER_BULAN = 4;

type FolderBulan = { bulan: number; minggu: MingguLogbook[] };

/** Satu folder per 4 minggu penempatan (Bulan 1 = minggu 1 sampai 4, dst.). Urutan masukan (terbaru di atas) dipertahankan. */
function kelompokkanPerBulan(minggu: MingguLogbook[]): FolderBulan[] {
  const peta = new Map<number, MingguLogbook[]>();
  for (const m of minggu) {
    const bulan = Math.ceil(m.nomor / MINGGU_PER_BULAN);
    peta.set(bulan, [...(peta.get(bulan) ?? []), m]);
  }
  return [...peta.entries()].map(([bulan, isi]) => ({ bulan, minggu: isi }));
}

function FolderBulanLogbook({ f, terbuka }: { f: FolderBulan; terbuka: boolean }) {
  const nomor = f.minggu.map((m) => m.nomor);
  const selesai = f.minggu.filter((m) => m.status === "divalidasi_pembimbing").length;
  const perluTindakan = f.minggu.filter((m) => m.bisa_diisi).length;
  return (
    <li>
      <details open={terbuka} className="group rounded-kartu border border-border bg-card shadow-kartu">
        <summary className="flex min-h-11 cursor-pointer list-none items-center gap-3 rounded-kartu p-4 focus-visible:outline-2 focus-visible:outline-primary [&::-webkit-details-marker]:hidden">
          <FolderOpen className="size-5 shrink-0 text-primary" aria-hidden="true" />
          <span className="flex-1">
            <span className="block text-base font-bold text-text">Bulan {f.bulan}</span>
            <span className="block text-sm text-text-muted">
              Minggu {Math.min(...nomor)}–{Math.max(...nomor)} · {selesai} dari {f.minggu.length} divalidasi
              {perluTindakan > 0 ? ` · ${perluTindakan} bisa diisi` : ""}
            </span>
          </span>
          <ChevronDown className="size-5 shrink-0 text-text-muted transition-transform group-open:rotate-180" aria-hidden="true" />
        </summary>
        <ul className="flex flex-col gap-3 border-t border-border p-3 sm:p-4" aria-label={`Minggu logbook bulan ${f.bulan}`}>
          {f.minggu.map((m) => (
            <KartuMinggu key={m.minggu_mulai} m={m} />
          ))}
        </ul>
      </details>
    </li>
  );
}

/** Kalender logbook mahasiswa: folder per bulan (4 minggu), terbaru di atas; folder terbaru terbuka. Minggu diturunkan server dari penempatan. */
export function TabLogbook({ berkasId }: { berkasId: string }) {
  const daftar = useDaftarLogbook(berkasId);
  if (daftar.isPending) return <p className="text-sm text-text-muted">Memuat logbook…</p>;
  if (daftar.isError)
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
        {pesanGalat(daftar.error)}
      </p>
    );
  const d = daftar.data;
  if (d.minggu.length === 0) {
    return (
      <Card>
        <CardBody>
          <EmptyState
            ikon={CalendarDays}
            judul={d.penempatan_mulai ? "Belum ada minggu yang bisa diisi" : "Logbook dibuka saat pelaksanaan dimulai"}
            deskripsi={
              d.penempatan_mulai
                ? "Minggu logbook muncul mulai minggu penempatan Anda. Periksa lagi setelah penempatan dimulai."
                : "Logbook diisi selama berkas Anda dalam pelaksanaan dan punya penempatan aktif. Bila berkas Anda belum sampai tahap itu, selesaikan langkah sebelumnya di Berkas Saya."
            }
            aksi={
              <Link to="/modul/berkas" className={kelasButton("primary")}>
                Buka Berkas Saya
              </Link>
            }
          />
        </CardBody>
      </Card>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm text-text-muted">
        Isi logbook setiap minggu. Batas pengajuan adalah Senin pukul 23.59 WIB minggu berikutnya; lewat batas tetap bisa diisi dan hanya ditandai terlambat.
      </p>
      <ul className="flex flex-col gap-3" aria-label="Folder bulan logbook">
        {kelompokkanPerBulan(d.minggu).map((f, i) => (
          <FolderBulanLogbook key={f.bulan} f={f} terbuka={i === 0} />
        ))}
      </ul>
    </div>
  );
}
