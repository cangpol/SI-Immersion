import { Download, FileText, Upload } from "lucide-react";
import { useRef, useState } from "react";
import type { SlotLaporan } from "../../api/pelaksanaan";
import { useDaftarLaporan, useUnduhLaporan, useUnggahLaporan } from "../../api/pelaksanaan";
import { Button } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, formatTanggalJam, formatUkuran } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaLaporan, LencanaTerlambat } from "./lencana";

const MAKS_BYTE = 5 * 1024 * 1024;

function periode(s: SlotLaporan): string {
  return s.periode_selesai
    ? `${formatTanggal(s.periode_mulai)} sampai ${formatTanggal(s.periode_selesai)}`
    : `mulai ${formatTanggal(s.periode_mulai)}`;
}

function KartuLaporan({ berkasId, s }: { berkasId: string; s: SlotLaporan }) {
  const toast = useToast();
  const unggah = useUnggahLaporan(berkasId);
  const unduh = useUnduhLaporan();
  const input = useRef<HTMLInputElement>(null);
  const [galatLokal, setGalatLokal] = useState<string>();
  const nama = `${s.jenis} nomor ${s.nomor}`;
  const ulang = s.status === "dikembalikan";

  const pilih = (berkas: File | undefined) => {
    if (!berkas) return;
    if (berkas.size > MAKS_BYTE) {
      setGalatLokal("Berkas lebih dari 5 MB. Kecilkan ukurannya (misalnya kompres PDF) lalu unggah lagi.");
      return;
    }
    setGalatLokal(undefined);
    unggah.mutate(
      { jenis: s.jenis, nomor: s.nomor, berkas },
      { onSuccess: () => toast.tampilkan({ judul: "Laporan diunggah", pesan: "Menunggu pemeriksaan Mentor Mitra." }) },
    );
  };

  const galat = galatLokal ?? (unggah.isError ? pesanGalat(unggah.error) : unduh.isError ? pesanGalat(unduh.error) : undefined);

  return (
    <li>
      <Card className="flex flex-col gap-3 p-4">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h2 className="text-base font-bold text-text">
              {s.jenis} #{s.nomor}
            </h2>
            <p className="text-sm text-text-muted">Periode {periode(s)}</p>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <LencanaLaporan status={s.status} label={s.status_label} />
            {s.terlambat && s.status !== "diterima_pembimbing" && <LencanaTerlambat />}
          </div>
        </div>
        {s.tenggat && <p className="text-sm text-text-muted">Tenggat {formatTanggalJam(s.tenggat)}</p>}
        {s.dokumen && (
          <p className="text-sm text-text">
            {s.dokumen.nama_asli} <span className="text-text-muted">· {formatUkuran(s.dokumen.ukuran_byte)} · versi {s.dokumen.versi}</span>
          </p>
        )}
        {ulang && s.alasan_kembali && (
          <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-text">
            <span className="font-semibold text-warning">
              Dikembalikan oleh {s.dikembalikan_oleh === "dosen_pembimbing" ? "Dosen Pembimbing" : "Mentor Mitra"}:
            </span>{" "}
            {s.alasan_kembali} Perbaiki lalu unggah ulang; pemeriksaan dimulai lagi dari Mentor Mitra.
          </p>
        )}
        <div className="flex flex-col gap-2 sm:flex-row">
          {s.boleh_unggah && (
            <>
              <input
                ref={input}
                type="file"
                accept="application/pdf,image/png,image/jpeg"
                aria-label={`Berkas untuk ${nama}`}
                className="sr-only"
                tabIndex={-1}
                onChange={(e) => {
                  pilih(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              <Button memproses={unggah.isPending} onClick={() => input.current?.click()} aria-label={`${ulang ? "Unggah ulang" : "Unggah"} ${nama}`}>
                <Upload className="size-4" aria-hidden="true" />
                {ulang ? "Unggah ulang" : "Unggah laporan"}
              </Button>
            </>
          )}
          {s.laporan_id && (
            <Button
              varian="outline"
              memproses={unduh.isPending}
              onClick={() => unduh.mutate(s.laporan_id!)}
              aria-label={`Unduh ${nama}`}
            >
              <Download className="size-4" aria-hidden="true" />
              Unduh
            </Button>
          )}
        </div>
        {galat && (
          <p role="alert" className="text-sm font-medium text-danger">
            {galat}
          </p>
        )}
      </Card>
    </li>
  );
}

/** Laporan berkala menurut Aturan Skema program: satu kartu per slot. Unggah adalah pengajuan ke Mentor Mitra. */
export function TabLaporan({ berkasId }: { berkasId: string }) {
  const daftar = useDaftarLaporan(berkasId);
  if (daftar.isPending) return <p className="text-sm text-text-muted">Memuat laporan…</p>;
  if (daftar.isError)
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
        {pesanGalat(daftar.error)}
      </p>
    );
  if (daftar.data.slot.length === 0) {
    return (
      <Card>
        <CardBody>
          <EmptyState
            ikon={FileText}
            judul="Belum ada laporan yang perlu diunggah"
            deskripsi="Jenis dan jadwal laporan ditentukan Aturan Skema program Anda. Laporan muncul di sini begitu periodenya dimulai; bila program Anda tidak meminta laporan, Anda cukup mengisi logbook."
          />
        </CardBody>
      </Card>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm text-text-muted">
        Unggah laporan sebagai PDF, PNG, atau JPEG (maksimal 5 MB). Batas unggah adalah Senin pukul 23.59 WIB sesudah periode berakhir; lewat batas tetap bisa diunggah dan hanya ditandai terlambat.
      </p>
      <ul className="flex flex-col gap-3" aria-label="Laporan berkala">
        {daftar.data.slot.map((s) => (
          <KartuLaporan key={`${s.jenis}:${s.nomor}`} berkasId={berkasId} s={s} />
        ))}
      </ul>
    </div>
  );
}
