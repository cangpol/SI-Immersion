import { ArrowLeft, CalendarCheck, Download, Info } from "lucide-react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { useAksiLogbookPemeriksa, useDetailLogbook, useUnduhBukti, type DetailLogbook } from "../../api/pelaksanaan";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, formatTanggalJam, formatUkuran } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaLogbook, LencanaTerlambat } from "./lencana";
import { PanelAksiPemeriksa, type AksiUtama } from "./PanelAksiPemeriksa";

const NAMA_HARI = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];

function tambahHari(iso: string, n: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(Date.UTC(y!, m! - 1, d! + n)).toISOString().slice(0, 10);
}

function Isi({ d }: { d: DetailLogbook }) {
  const unduh = useUnduhBukti();
  const peta = new Map(d.kegiatan.map((k) => [k.tanggal, k.uraian]));
  const cpl = d.pilihan_cpl.filter((c) => d.cpl_id.includes(c.id));
  return (
    <div className="flex flex-col gap-4">
      <Card aria-labelledby="judul-kegiatan">
        <CardHeader id="judul-kegiatan" judul="Kegiatan harian" />
        <CardBody>
          {peta.size === 0 ? (
            <p className="text-sm text-text-muted">Tidak ada uraian kegiatan.</p>
          ) : (
            <dl className="flex flex-col gap-3">
              {NAMA_HARI.map((nama, i) => {
                const tanggal = tambahHari(d.minggu_mulai, i);
                const uraian = peta.get(tanggal);
                if (!uraian) return null;
                return (
                  <div key={tanggal}>
                    <dt className="text-sm font-semibold text-text">
                      {nama}, {formatTanggal(tanggal)}
                    </dt>
                    <dd className="whitespace-pre-wrap text-[15px] text-text">{uraian}</dd>
                  </div>
                );
              })}
            </dl>
          )}
        </CardBody>
      </Card>
      <Card aria-labelledby="judul-refleksi">
        <CardHeader id="judul-refleksi" judul="CPL, kendala, dan refleksi" />
        <CardBody className="flex flex-col gap-3">
          <div>
            <h3 className="text-sm font-semibold text-text">CPL yang dilatih</h3>
            {cpl.length === 0 ? (
              <p className="text-sm text-text-muted">Tidak ada CPL dipilih.</p>
            ) : (
              <ul className="list-disc pl-5 text-[15px] text-text">
                {cpl.map((c) => (
                  <li key={c.id}>
                    <span className="font-semibold">{c.kode}</span> · {c.deskripsi}
                  </li>
                ))}
              </ul>
            )}
          </div>
          <div>
            <h3 className="text-sm font-semibold text-text">Kendala</h3>
            <p className="whitespace-pre-wrap text-[15px] text-text">{d.kendala || "Tidak ada kendala dilaporkan."}</p>
          </div>
          <div>
            <h3 className="text-sm font-semibold text-text">Refleksi</h3>
            <p className="whitespace-pre-wrap text-[15px] text-text">{d.refleksi}</p>
          </div>
          <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text-muted">Jam kegiatan: belum tersedia. Jam terisi otomatis dari presensi.</p>
        </CardBody>
      </Card>
      <Card aria-labelledby="judul-bukti">
        <CardHeader id="judul-bukti" judul="Bukti kegiatan" />
        <CardBody>
          {d.bukti.length === 0 ? (
            <p className="text-sm text-text-muted">Tidak ada bukti.</p>
          ) : (
            <ul className="divide-y divide-border">
              {d.bukti.map((b) => (
                <li key={b.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                  <span className="text-sm text-text">
                    {b.nama_asli} <span className="text-text-muted">· {formatUkuran(b.ukuran_byte)}</span>
                  </span>
                  <Button varian="ghost" aria-label={`Unduh ${b.nama_asli}`} onClick={() => unduh.mutate(b.id)}>
                    <Download className="size-4" aria-hidden="true" />
                    Unduh
                  </Button>
                </li>
              ))}
            </ul>
          )}
          {unduh.isError && (
            <p role="alert" className="mt-2 text-sm font-medium text-danger">
              {pesanGalat(unduh.error)}
            </p>
          )}
        </CardBody>
      </Card>
    </div>
  );
}

/** Tinjauan logbook oleh Mentor (konfirmasi) atau Dosen (validasi). Hanya baca; aksi mengikuti flag dari server. */
export function TinjauLogbook() {
  const { berkasId = "", minggu = "" } = useParams();
  const navigasi = useNavigate();
  const toast = useToast();
  const detail = useDetailLogbook(berkasId, minggu);
  const aksi = useAksiLogbookPemeriksa();

  const kembali = (
    <Link to="/modul/pelaksanaan" className={kelasButton("ghost", "mb-2 -ml-3 self-start")}>
      <ArrowLeft className="size-4" aria-hidden="true" />
      Kembali ke antrean
    </Link>
  );

  if (detail.isPending) {
    return (
      <div className="flex flex-col">
        {kembali}
        <p className="text-sm text-text-muted">Memuat logbook…</p>
      </div>
    );
  }
  if (detail.isError || !detail.data) {
    return (
      <div className="flex flex-col">
        {kembali}
        <Card>
          <CardBody>
            <EmptyState ikon={Info} judul="Logbook tidak bisa dibuka" deskripsi={pesanGalat(detail.error)} />
          </CardBody>
        </Card>
      </div>
    );
  }
  const d = detail.data;
  const utama: AksiUtama | undefined = d.boleh_konfirmasi
    ? {
        label: "Konfirmasi logbook",
        judulDialog: "Konfirmasi logbook ini?",
        deskripsi: "Anda menyatakan kegiatan pada logbook ini sesuai dengan yang dikerjakan mahasiswa. Logbook lalu diteruskan ke Dosen Pembimbing.",
      }
    : d.boleh_validasi
      ? {
          label: "Validasi logbook",
          judulDialog: "Validasi logbook ini?",
          deskripsi: "Setelah divalidasi, logbook terkunci dan tidak bisa diubah lagi.",
        }
      : undefined;
  const aksiMaju = d.boleh_konfirmasi ? ("konfirmasi" as const) : ("validasi" as const);
  const jalankan = async (a: "konfirmasi" | "validasi" | "kembalikan", alasan?: string) => {
    await aksi.mutateAsync({ id: d.logbook_id!, aksi: a, alasan });
    toast.tampilkan({
      judul: a === "konfirmasi" ? "Logbook dikonfirmasi" : a === "validasi" ? "Logbook divalidasi" : "Logbook dikembalikan",
    });
    navigasi("/modul/pelaksanaan");
  };

  return (
    <div className="flex flex-col">
      {kembali}
      <Link to={`/modul/pelaksanaan/kehadiran/${berkasId}`} className={kelasButton("ghost", "mb-2 -ml-3 self-start")}>
        <CalendarCheck className="size-4" aria-hidden="true" />
        Lihat kehadiran mahasiswa
      </Link>
      <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">Logbook minggu ke-{d.nomor}</h1>
          <p className="text-sm text-text-muted">
            {formatTanggal(d.minggu_mulai)} sampai {formatTanggal(d.minggu_selesai)} · tenggat {formatTanggalJam(d.tenggat)}
          </p>
        </div>
        <div className="flex flex-wrap gap-1.5">
          <LencanaLogbook status={d.status} label={d.status_label} />
          {d.terlambat && <LencanaTerlambat label="Diajukan terlambat" />}
        </div>
      </div>
      <div className="flex flex-col gap-4">
        <Isi d={d} />
        <PanelAksiPemeriksa
          utama={utama}
          bolehKembalikan={d.boleh_kembalikan}
          memproses={aksi.isPending}
          galat={aksi.isError ? pesanGalat(aksi.error) : undefined}
          onUtama={() => jalankan(aksiMaju)}
          onKembalikan={(alasan) => jalankan("kembalikan", alasan)}
          tanpaTindakan="Tidak ada tindakan yang menunggu Anda untuk logbook ini. Mungkin sudah diperiksa, atau bukan giliran Anda."
        />
      </div>
    </div>
  );
}
