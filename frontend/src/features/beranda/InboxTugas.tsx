import { Clock, Inbox, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { useInbox } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { Link } from "react-router-dom";
import { BUKAN_TUGAS, labelAksi } from "../../lib/aksi";
import { formatTanggal, lamaMenunggu } from "../../lib/format";
import { DialogAksi } from "./DialogAksi";

type Tugas = components["schemas"]["TugasInbox"];
type AksiTersedia = components["schemas"]["AksiTersedia"];

const UKURAN = 10;

/** Peringatan di atas daftar tugas: teks tebal, penjelasan, dan satu tautan ke tempat memperbaikinya. */
function Peringatan({ judul, penjelasan, ke, tombol }: { judul: string; penjelasan: string; ke: string; tombol: string }) {
  return (
    <div className="flex flex-col gap-3 border-b border-border bg-amber-50 px-4 py-3 sm:flex-row sm:items-center sm:justify-between sm:px-6">
      <p className="flex items-start gap-2 text-sm text-text">
        <TriangleAlert className="mt-0.5 size-5 shrink-0 text-warning" aria-hidden="true" />
        <span>
          <strong>{judul}</strong> {penjelasan}
        </span>
      </p>
      <Link to={ke} className={kelasButton("outline", "w-full shrink-0 bg-card sm:w-auto")}>
        {tombol}
      </Link>
    </div>
  );
}

/** Tenggat pemeriksa dari server. Penanda lewat tenggat memakai teks dan ikon, tidak hanya warna. */
function Tenggat({ t, className = "" }: { t: Tugas; className?: string }) {
  if (!t.tenggat) return null;
  return t.lewat_tenggat ? (
    <p className={`flex items-center gap-1 text-sm font-semibold text-danger ${className}`}>
      <Clock className="size-4 shrink-0" aria-hidden="true" />
      Lewat tenggat {formatTanggal(t.tenggat)}
    </p>
  ) : (
    <p className={`text-sm text-text-muted ${className}`}>Tenggat {formatTanggal(t.tenggat)}</p>
  );
}

export function InboxTugas() {
  const [halaman, setHalaman] = useState(1);
  const [cari, setCari] = useState("");
  const [terpilih, setTerpilih] = useState<{ tugas: Tugas; aksi: AksiTersedia } | null>(null);
  const inbox = useInbox({ halaman, ukuran: UKURAN, cari });

  const kolom: Kolom<Tugas>[] = [
    {
      id: "mahasiswa",
      judul: "Berkas",
      render: (t) => (
        <div>
          <Link to={`/modul/berkas/${t.berkas_id}`} className="font-semibold text-primary hover:underline">
            {t.mahasiswa}
          </Link>
          <p className="text-sm text-text-muted">
            {t.nim} <span className="hidden sm:inline">· {t.prodi}</span>
          </p>
          <StatusBadge status={t.status} label={t.status_label} className="mt-1.5 md:hidden" />
          <Tenggat t={t} className="mt-1 md:hidden" />
        </div>
      ),
    },
    { id: "status", judul: "Status", sembunyikanDiHp: true, render: (t) => <StatusBadge status={t.status} label={t.status_label} /> },
    {
      id: "lama",
      judul: "Menunggu",
      sembunyikanDiHp: true,
      render: (t) => (
        <div>
          <p>{lamaMenunggu(t.status_sejak)}</p>
          <Tenggat t={t} />
        </div>
      ),
    },
    {
      id: "aksi",
      judul: "Tindakan",
      kanan: true,
      render: (t) => (
        <div className="flex flex-wrap justify-end gap-2">
          {t.aksi_tersedia
            .filter((a) => !BUKAN_TUGAS.has(a.aksi))
            .map((a) => (
              <Button key={a.aksi} varian="outline" onClick={() => setTerpilih({ tugas: t, aksi: a })} aria-label={`${labelAksi(a.aksi)}: ${t.mahasiswa}`}>
                {labelAksi(a.aksi)}
              </Button>
            ))}
        </div>
      ),
    },
  ];

  const tanpaPembimbing = inbox.data?.berjalan_tanpa_pembimbing ?? 0;
  const tanpaMentor = inbox.data?.penempatan_tanpa_mentor ?? 0;

  return (
    <Card aria-labelledby="judul-inbox">
      <CardHeader id="judul-inbox" judul="Selesaikan tugas yang menunggu Anda" deskripsi="Berkas yang menunggu tindakan Anda, yang paling lama menunggu di atas." />
      {tanpaPembimbing > 0 && (
        <Peringatan
          judul={`${tanpaPembimbing} berkas berjalan belum punya Dosen Pembimbing.`}
          penjelasan="Logbook dan laporannya tidak bisa divalidasi."
          ke="/modul/berkas/pembimbing"
          tombol="Tunjuk pembimbing"
        />
      )}
      {tanpaMentor > 0 && (
        <Peringatan
          judul={`${tanpaMentor} mahasiswa belum punya Mentor aktif.`}
          penjelasan="Logbook dan laporannya tidak bisa dikonfirmasi."
          ke="/modul/mitra/tim-mentor"
          tombol="Kelola Mentor"
        />
      )}
      {inbox.isError ? (
        <div role="alert" className="px-4 py-6 text-sm sm:px-6">
          <p className="font-semibold text-danger">Inbox belum dapat dimuat.</p>
          <p className="mt-1 text-text-muted">Periksa sambungan Anda, lalu coba lagi.</p>
          <Button varian="outline" className="mt-3" onClick={() => void inbox.refetch()}>
            Coba lagi
          </Button>
        </div>
      ) : (
        <Tabel
          keterangan="Daftar tugas menunggu tindakan"
          kolom={kolom}
          data={inbox.data?.tugas ?? []}
          kunci={(t) => t.berkas_id}
          memuat={inbox.isPending || inbox.isPlaceholderData}
          cari={{
            nilai: cari,
            onUbah: (n) => {
              setCari(n);
              setHalaman(1);
            },
            placeholder: "Cari nama atau NIM",
          }}
          halaman={{ nomor: halaman, ukuran: UKURAN, total: inbox.data?.total ?? 0, onUbah: setHalaman }}
          kosong={
            <EmptyState
              ikon={Inbox}
              judul="Tidak ada tugas yang menunggu Anda"
              deskripsi="Semua berkas yang menjadi tanggung jawab Anda sudah ditindaklanjuti. Tugas baru muncul di sini otomatis begitu ada berkas yang menunggu peran Anda."
            />
          }
        />
      )}
      {terpilih && <DialogAksi tugas={terpilih.tugas} aksi={terpilih.aksi} onTutup={() => setTerpilih(null)} />}
    </Card>
  );
}
