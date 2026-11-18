import { ArrowLeft, Download, Info } from "lucide-react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { useAksiLaporanPemeriksa, useDaftarLaporan, useUnduhLaporan } from "../../api/pelaksanaan";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, formatTanggalJam, formatUkuran } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaLaporan, LencanaTerlambat } from "./lencana";
import { PanelAksiPemeriksa, type AksiUtama } from "./PanelAksiPemeriksa";

/** Tinjauan laporan oleh Mentor (periksa) atau Dosen (terima). Hanya baca; aksi mengikuti flag dari server. */
export function TinjauLaporan() {
  const { berkasId = "", laporanId = "" } = useParams();
  const navigasi = useNavigate();
  const toast = useToast();
  const daftar = useDaftarLaporan(berkasId);
  const aksi = useAksiLaporanPemeriksa();
  const unduh = useUnduhLaporan();

  const kembali = (
    <Link to="/modul/pelaksanaan" className={kelasButton("ghost", "mb-2 -ml-3 self-start")}>
      <ArrowLeft className="size-4" aria-hidden="true" />
      Kembali ke antrean
    </Link>
  );

  if (daftar.isPending) {
    return (
      <div className="flex flex-col">
        {kembali}
        <p className="text-sm text-text-muted">Memuat laporan…</p>
      </div>
    );
  }
  const s = daftar.data?.slot.find((x) => x.laporan_id === laporanId);
  if (daftar.isError || !s) {
    return (
      <div className="flex flex-col">
        {kembali}
        <Card>
          <CardBody>
            <EmptyState
              ikon={Info}
              judul="Laporan tidak bisa dibuka"
              deskripsi={daftar.isError ? pesanGalat(daftar.error) : "Laporan tidak ditemukan pada berkas ini. Kembali ke antrean lalu pilih lagi."}
            />
          </CardBody>
        </Card>
      </div>
    );
  }
  const utama: AksiUtama | undefined = s.boleh_periksa
    ? {
        label: "Periksa laporan",
        judulDialog: "Tandai laporan sudah diperiksa?",
        deskripsi: "Anda menyatakan isi laporan sudah Anda periksa. Laporan lalu diteruskan ke Dosen Pembimbing.",
      }
    : s.boleh_terima
      ? {
          label: "Terima laporan",
          judulDialog: "Terima laporan ini?",
          deskripsi: "Setelah diterima, laporan terkunci dan tidak bisa diunggah ulang.",
        }
      : undefined;
  const aksiMaju = s.boleh_periksa ? ("periksa" as const) : ("terima" as const);
  const jalankan = async (a: "periksa" | "terima" | "kembalikan", alasan?: string) => {
    await aksi.mutateAsync({ id: laporanId, aksi: a, alasan });
    toast.tampilkan({ judul: a === "periksa" ? "Laporan diperiksa" : a === "terima" ? "Laporan diterima" : "Laporan dikembalikan" });
    navigasi("/modul/pelaksanaan");
  };

  return (
    <div className="flex flex-col">
      {kembali}
      <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">
            {s.jenis} #{s.nomor}
          </h1>
          <p className="text-sm text-text-muted">
            Periode {formatTanggal(s.periode_mulai)}
            {s.periode_selesai ? ` sampai ${formatTanggal(s.periode_selesai)}` : ""}
            {s.tenggat ? ` · tenggat ${formatTanggalJam(s.tenggat)}` : ""}
          </p>
        </div>
        <div className="flex flex-wrap gap-1.5">
          <LencanaLaporan status={s.status} label={s.status_label} />
          {s.terlambat && <LencanaTerlambat label="Diunggah terlambat" />}
        </div>
      </div>
      <div className="flex flex-col gap-4">
        <Card aria-labelledby="judul-dokumen">
          <CardHeader id="judul-dokumen" judul="Dokumen laporan" />
          <CardBody className="flex flex-col gap-3">
            {s.dokumen ? (
              <>
                <p className="text-[15px] text-text">
                  {s.dokumen.nama_asli}{" "}
                  <span className="text-text-muted">
                    · {formatUkuran(s.dokumen.ukuran_byte)} · versi {s.dokumen.versi}
                  </span>
                </p>
                <Button varian="outline" className="self-start" memproses={unduh.isPending} onClick={() => unduh.mutate(laporanId)} aria-label={`Unduh ${s.dokumen.nama_asli}`}>
                  <Download className="size-4" aria-hidden="true" />
                  Unduh
                </Button>
              </>
            ) : (
              <p className="text-sm text-text-muted">Belum ada dokumen.</p>
            )}
            {unduh.isError && (
              <p role="alert" className="text-sm font-medium text-danger">
                {pesanGalat(unduh.error)}
              </p>
            )}
          </CardBody>
        </Card>
        <PanelAksiPemeriksa
          utama={utama}
          bolehKembalikan={s.boleh_kembalikan}
          memproses={aksi.isPending}
          galat={aksi.isError ? pesanGalat(aksi.error) : undefined}
          onUtama={() => jalankan(aksiMaju)}
          onKembalikan={(alasan) => jalankan("kembalikan", alasan)}
          tanpaTindakan="Tidak ada tindakan yang menunggu Anda untuk laporan ini. Mungkin sudah diperiksa, atau bukan giliran Anda."
        />
      </div>
    </div>
  );
}
