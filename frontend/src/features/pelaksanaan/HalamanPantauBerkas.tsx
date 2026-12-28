import { CalendarCheck } from "lucide-react";
import type { ReactNode } from "react";
import { Link, useParams } from "react-router-dom";
import { useDaftarLaporan, useDaftarLogbook } from "../../api/pelaksanaan";
import { useBerkas } from "../../api/pendaftaran";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { TautanKembali } from "../../components/ui/TautanKembali";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaLaporan, LencanaLogbook, LencanaTerlambat } from "./lencana";

function Baris({ judul, keterangan, lencana, tautan }: { judul: string; keterangan: string; lencana: ReactNode; tautan: ReactNode }) {
  return (
    <li className="flex flex-col gap-2 border-b border-border py-3 last:border-0 sm:flex-row sm:items-center sm:justify-between">
      <div>
        <h3 className="text-[15px] font-semibold text-text">{judul}</h3>
        <p className="text-sm text-text-muted">{keterangan}</p>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {lencana}
        {tautan}
      </div>
    </li>
  );
}

/** Keadaan memuat, galat, dan kosong yang sama untuk kartu Logbook dan Laporan. */
function IsiDaftar({ q, nama, jumlah, kosong, children }: { q: { isPending: boolean; error: unknown }; nama: string; jumlah: number; kosong: string; children: ReactNode }) {
  if (q.isPending) return <p className="text-sm text-text-muted">Memuat {nama}…</p>;
  if (q.error)
    return (
      <p role="alert" className="text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  if (jumlah === 0) return <p className="text-sm text-text-muted">{kosong}</p>;
  return <ul aria-label={`Daftar ${nama}`}>{children}</ul>;
}

/**
 * Logbook dan laporan satu mahasiswa bagi Biro Immersion dan Kaprodi. Hanya membaca: isinya dibuka di halaman tinjau
 * yang sama dengan Mentor dan Dosen, dan tombol persetujuan di sana hanya muncul bila server mengizinkan.
 */
export function HalamanPantauBerkas() {
  const { berkasId = "" } = useParams();
  const berkas = useBerkas(berkasId);
  const logbook = useDaftarLogbook(berkasId);
  const laporan = useDaftarLaporan(berkasId);
  const dari = { path: `/modul/pelaksanaan/berkas/${berkasId}`, label: "Kembali ke daftar logbook" };
  const minggu = logbook.data?.minggu ?? [];
  const slot = laporan.data?.slot ?? [];

  return (
    <div className="flex flex-col">
      <TautanKembali path="/modul/pelaksanaan" label="Kembali ke Pelaksanaan" />
      <div className="mb-4 flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">{berkas.data?.mahasiswa ?? "Logbook mahasiswa"}</h1>
          <p className="text-sm text-text-muted">{berkas.data ? `${berkas.data.nim} · ${berkas.data.prodi}` : "Logbook, laporan, dan kehadiran"}</p>
        </div>
        <Link to={`/modul/pelaksanaan/kehadiran/${berkasId}`} state={{ dari }} className={kelasButton("outline", "w-full sm:w-auto")}>
          <CalendarCheck className="size-4" aria-hidden="true" />
          Lihat kehadiran
        </Link>
      </div>
      <div className="flex flex-col gap-4">
        <Card aria-labelledby="judul-logbook">
          <CardHeader id="judul-logbook" judul="Logbook mingguan" deskripsi="Terbaru di atas. Mentor Mitra mengonfirmasi, lalu Dosen Pembimbing memvalidasi." />
          <CardBody>
            <IsiDaftar q={logbook} nama="logbook" jumlah={minggu.length} kosong="Belum ada minggu logbook. Minggu muncul sejak penempatan dimulai.">
              {minggu.map((m) => (
                <Baris
                  key={m.minggu_mulai}
                  judul={`Minggu ke-${m.nomor}`}
                  keterangan={`${formatTanggal(m.minggu_mulai)} sampai ${formatTanggal(m.minggu_selesai)} · ${m.jumlah_hari_terisi} dari 7 hari terisi`}
                  lencana={
                    <>
                      <LencanaLogbook status={m.status} label={m.status_label} />
                      {m.terlambat && m.status !== "divalidasi_pembimbing" && <LencanaTerlambat />}
                    </>
                  }
                  tautan={
                    m.logbook_id && (
                      <Link to={`/modul/pelaksanaan/tinjau/logbook/${berkasId}/${m.minggu_mulai}`} state={{ dari }} aria-label={`Baca logbook minggu ke-${m.nomor}`} className={kelasButton("outline")}>
                        Baca
                      </Link>
                    )
                  }
                />
              ))}
            </IsiDaftar>
          </CardBody>
        </Card>
        <Card aria-labelledby="judul-laporan">
          <CardHeader id="judul-laporan" judul="Laporan berkala" deskripsi="Jenis dan jadwalnya mengikuti Aturan Skema program." />
          <CardBody>
            <IsiDaftar q={laporan} nama="laporan" jumlah={slot.length} kosong="Belum ada laporan yang diminta program ini.">
              {slot.map((s) => (
                <Baris
                  key={`${s.jenis}:${s.nomor}`}
                  judul={`${s.jenis} #${s.nomor}`}
                  keterangan={`Mulai ${formatTanggal(s.periode_mulai)}`}
                  lencana={<LencanaLaporan status={s.status} label={s.status_label} />}
                  tautan={
                    s.laporan_id && (
                      <Link to={`/modul/pelaksanaan/tinjau/laporan/${berkasId}/${s.laporan_id}`} state={{ dari }} aria-label={`Baca ${s.jenis} #${s.nomor}`} className={kelasButton("outline")}>
                        Baca
                      </Link>
                    )
                  }
                />
              ))}
            </IsiDaftar>
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
