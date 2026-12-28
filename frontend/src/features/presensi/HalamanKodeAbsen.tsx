import { Maximize } from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { useRef } from "react";
import { useSaya } from "../../api/kueri";
import { useKodeAbsen } from "../../api/presensi";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { TautanKembali } from "../../components/ui/TautanKembali";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { tampilanKode } from "./kode";

function Layar() {
  const q = useKodeAbsen();
  const layar = useRef<HTMLDivElement>(null);
  return (
    <Card aria-labelledby="judul-kode">
      <CardHeader
        id="judul-kode"
        judul="Tampilkan di tempat magang"
        deskripsi="Mahasiswa memindai QR dengan kamera HP, atau mengetik kodenya saat absen. Kode berganti tiap 30 detik."
        aksi={
          <Button varian="outline" onClick={() => void layar.current?.requestFullscreen?.()}>
            <Maximize className="size-4" aria-hidden="true" />
            Layar penuh
          </Button>
        }
      />
      <CardBody>
        {q.isPending ? (
          <p role="status" className="text-sm text-text-muted">
            Memuat kode…
          </p>
        ) : q.isError ? (
          // Kode lama tidak ditampilkan saat gagal memuat: mahasiswa akan ditolak bila memakainya.
          <div role="alert" className="text-sm">
            <p className="font-medium text-danger">{pesanGalat(q.error)}</p>
            <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
              Coba lagi
            </Button>
          </div>
        ) : (
          <div ref={layar} className="flex flex-col items-center justify-center gap-6 bg-card p-4 text-center">
            <p className="text-lg font-bold text-navy">Absen Immersion di {q.data.mitra}</p>
            <QRCodeSVG value={`${window.location.origin}/modul/presensi?kode=${q.data.kode}`} title="QR kode absen" size={280} marginSize={2} className="h-auto w-full max-w-[min(70vw,34vh)]" />
            <p className="font-mono text-4xl font-bold tracking-widest text-text sm:text-6xl" data-testid="kode-absen">
              {tampilanKode(q.data.kode)}
            </p>
          </div>
        )}
      </CardBody>
    </Card>
  );
}

/** `/modul/presensi/kode`: kode absen yang berganti, ditampilkan Mentor atau PIC di layar tempat magang. */
export function HalamanKodeAbsen() {
  const saya = useSaya().data;
  if (!saya) return null;
  if (!punyaPeran(saya, "mentor_mitra", "pic_mitra")) return <HalamanModul kode="presensi" />;
  return (
    <div className="flex flex-col gap-4">
      <TautanKembali path="/modul/pelaksanaan" label="Kembali ke Pelaksanaan" />
      <div>
        <h1 className="mb-1 text-2xl font-extrabold text-navy">Kode absen</h1>
        <p className="text-sm text-text-muted">
          Akun Anda tetap masuk selama halaman ini terbuka, jadi jangan tinggalkan perangkatnya tanpa pengawasan. Tidak ada layar? Buka halaman ini di HP Anda dan
          tunjukkan kepada mahasiswa saat datang dan pulang.
        </p>
      </div>
      <Layar />
    </div>
  );
}
