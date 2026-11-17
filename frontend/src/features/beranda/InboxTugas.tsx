import { Inbox } from "lucide-react";
import { useState } from "react";
import { useInbox } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { labelAksi } from "../../lib/aksi";
import { lamaMenunggu } from "../../lib/format";
import { DialogAksi } from "./DialogAksi";

type Tugas = components["schemas"]["TugasInbox"];
type AksiTersedia = components["schemas"]["AksiTersedia"];

const UKURAN = 10;

/** Aksi yang menjadi "tugas" (mundur dan batalkan adalah jalan keluar, bukan tugas berikutnya). */
const BUKAN_TUGAS = new Set(["mundur", "batalkan", "kedaluwarsa"]);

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
          <p className="font-semibold text-text">{t.mahasiswa}</p>
          <p className="text-sm text-text-muted">
            {t.nim} <span className="hidden sm:inline">· {t.prodi}</span>
          </p>
          <StatusBadge status={t.status} label={t.status_label} className="mt-1.5 md:hidden" />
        </div>
      ),
    },
    { id: "status", judul: "Status", sembunyikanDiHp: true, render: (t) => <StatusBadge status={t.status} label={t.status_label} /> },
    { id: "lama", judul: "Menunggu", sembunyikanDiHp: true, render: (t) => lamaMenunggu(t.status_sejak) },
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

  return (
    <Card aria-labelledby="judul-inbox">
      <CardHeader id="judul-inbox" judul="Inbox tugas" deskripsi="Berkas yang menunggu tindakan Anda, yang paling lama menunggu di atas." />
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
