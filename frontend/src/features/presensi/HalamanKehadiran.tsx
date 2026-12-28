import * as Dialog from "@radix-ui/react-dialog";
import { FileText, Image as IkonFoto } from "lucide-react";
import { lazy, Suspense, useState } from "react";
import { useLocation, useParams, useSearchParams } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useAksiIzin, useAksiPresensi, useBuktiIzin, useFotoPresensi, usePresensi, type IzinDto, type PresensiDto } from "../../api/presensi";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { TautanKembali } from "../../components/ui/TautanKembali";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { KalenderKehadiran } from "./KalenderKehadiran";

const PetaTitik = lazy(() => import("../mitra/PetaTitik"));

/** Foto dibuka lewat tautan bertanda tangan 5 menit yang tidak disimpan; ditutup, tautannya ikut hilang. */
function TombolFoto({ presensi }: { presensi: PresensiDto }) {
  const foto = useFotoPresensi();
  const [buka, setBuka] = useState(false);
  if (!presensi.foto_tersedia) return <p className="text-sm text-text-muted">Foto sudah dihapus otomatis setelah masa simpan. Catatan absennya tetap ada.</p>;
  return (
    <>
      <Button
        varian="outline"
        className="self-start"
        memproses={foto.isPending}
        onClick={() =>
          foto.mutate(presensi.id, {
            onSuccess: () => setBuka(true),
          })
        }
      >
        <IkonFoto className="size-4" aria-hidden="true" />
        Lihat foto
      </Button>
      {foto.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(foto.error)}
        </p>
      )}
      <Dialog.Root
        open={buka}
        onOpenChange={(b) => {
          setBuka(b);
          if (!b) foto.reset();
        }}
      >
        <Dialog.Portal>
          <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
          <Dialog.Content className="fixed left-1/2 top-1/2 z-50 max-h-[92vh] w-[calc(100%-1.5rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-kartu border border-border bg-card p-4 shadow-xl sm:p-6">
            <Dialog.Title className="font-judul text-lg font-bold text-text">Foto absen</Dialog.Title>
            <Dialog.Description className="mt-1.5 text-sm text-text-muted">
              Foto wajah adalah data pribadi. Jangan disalin atau dibagikan; tautan ini berlaku 5 menit dan pembukaannya tercatat.
            </Dialog.Description>
            {foto.data && <img src={foto.data.url} alt={`Foto absen ${presensi.jenis} pukul ${presensi.jam}`} className="mt-4 max-h-[60vh] w-full rounded-lg border border-border object-contain" />}
            <Dialog.Close asChild>
              <Button className="mt-4 w-full sm:w-auto" varian="outline">
                Tutup
              </Button>
            </Dialog.Close>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </>
  );
}

/** Konfirmasi atau tolak dengan alasan wajib. Hanya dipasang bagi Mentor; server tetap memeriksa peran, status, dan cakupan. */
function KeputusanMentor({
  konfirmasiLabel,
  tolakLabel,
  judul,
  memproses,
  galat,
  onSetuju,
  onTolak,
}: {
  konfirmasiLabel: string;
  tolakLabel: string;
  judul: string;
  memproses: boolean;
  galat?: string;
  onSetuju: () => Promise<unknown>;
  onTolak: (alasan: string) => Promise<unknown>;
}) {
  const [tolak, setTolak] = useState(false);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        <Button memproses={memproses} aria-label={`${konfirmasiLabel} ${judul}`} onClick={() => void onSetuju().catch(() => undefined)}>
          {konfirmasiLabel}
        </Button>
        <Button varian="outline" aria-label={`${tolakLabel} ${judul}`} onClick={() => { setAlasan(""); setGalatAlasan(undefined); setTolak(true); }}>
          {tolakLabel}
        </Button>
      </div>
      {galat && !tolak && (
        <p role="alert" className="text-sm font-medium text-danger">
          {galat}
        </p>
      )}
      <ConfirmDialog
        terbuka={tolak}
        onTutup={() => setTolak(false)}
        judul={`${tolakLabel}?`}
        deskripsi="Keputusan ini final dan tidak bisa diubah. Alasan Anda ditampilkan kepada mahasiswa."
        labelKonfirmasi={tolakLabel}
        bahaya
        memproses={memproses}
        galat={galat}
        onKonfirmasi={() => {
          if (!alasan.trim()) return setGalatAlasan("Tulis alasan penolakan agar mahasiswa tahu cara memperbaikinya.");
          setGalatAlasan(undefined);
          void onTolak(alasan.trim())
            .then(() => setTolak(false))
            .catch(() => undefined);
        }}
      >
        <FormField label="Alasan penolakan" galat={galatAlasan}>
          {(p) => <Textarea {...p} value={alasan} maxLength={500} onChange={(e) => setAlasan(e.target.value)} />}
        </FormField>
      </ConfirmDialog>
    </div>
  );
}

/**
 * Kehadiran satu mahasiswa untuk Mentor Mitra dan Dosen Pembimbing: peta titik absen, kalender, foto per absen, dan
 * (hanya Mentor) keputusan atas absen di luar titik dan izin. Dosen hanya membaca. Tombol mengikuti peran, tetapi
 * server memeriksa ulang peran, status, dan cakupan di setiap permintaan.
 */
export function HalamanKehadiran() {
  const { berkasId = "" } = useParams();
  const [params, setParams] = useSearchParams();
  const { state } = useLocation();
  const bulan = params.get("bulan") ?? undefined;
  const saya = useSaya();
  const toast = useToast();
  const q = usePresensi(berkasId, bulan);
  const aksiPresensi = useAksiPresensi();
  const aksiIzin = useAksiIzin();
  const bukti = useBuktiIzin();
  const mentor = saya.data?.peran.some((p) => p.peran === "mentor_mitra") ?? false;

  const kembali = <TautanKembali path="/modul/pelaksanaan" label="Kembali ke antrean" />;
  if (q.isPending) {
    return (
      <div className="flex flex-col">
        {kembali}
        <p className="text-sm text-text-muted">Memuat kehadiran…</p>
      </div>
    );
  }
  if (q.isError || !q.data) {
    return (
      <div className="flex flex-col">
        {kembali}
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(q.error)}
        </p>
      </div>
    );
  }
  const d = q.data;
  const galatPresensi = aksiPresensi.isError ? pesanGalat(aksiPresensi.error) : undefined;
  const galatIzin = aksiIzin.isError ? pesanGalat(aksiIzin.error) : undefined;

  const barisPresensi = (p: PresensiDto) => (
    <div className="flex flex-col gap-2">
      <TombolFoto presensi={p} />
      {mentor && p.konfirmasi === "menunggu" && (
        <KeputusanMentor
          judul={`absen ${p.jenis} ${p.tanggal}`}
          konfirmasiLabel="Konfirmasi absen"
          tolakLabel="Tolak absen"
          memproses={aksiPresensi.isPending}
          galat={galatPresensi}
          onSetuju={() =>
            aksiPresensi.mutateAsync({ id: p.id, aksi: "konfirmasi" }).then(() => toast.tampilkan({ judul: "Absen dikonfirmasi" }))
          }
          onTolak={(alasan) => aksiPresensi.mutateAsync({ id: p.id, aksi: "tolak", alasan }).then(() => toast.tampilkan({ judul: "Absen ditolak" }))}
        />
      )}
    </div>
  );

  const barisIzin = (i: IzinDto) => (
    <div className="flex flex-col gap-2">
      {i.ada_bukti && (
        <Button
          varian="outline"
          className="self-start"
          aria-label={`Lihat bukti izin ${i.tanggal}`}
          memproses={bukti.isPending}
          onClick={() => bukti.mutate(i.id, { onSuccess: (r) => window.location.assign(r.url) })}
        >
          <FileText className="size-4" aria-hidden="true" />
          Lihat bukti
        </Button>
      )}
      {mentor && i.status === "diajukan" && (
        <KeputusanMentor
          judul={`izin ${i.tanggal}`}
          konfirmasiLabel="Setujui izin"
          tolakLabel="Tolak izin"
          memproses={aksiIzin.isPending}
          galat={galatIzin}
          onSetuju={() => aksiIzin.mutateAsync({ id: i.id, aksi: "setujui" }).then(() => toast.tampilkan({ judul: "Izin disetujui" }))}
          onTolak={(alasan) => aksiIzin.mutateAsync({ id: i.id, aksi: "tolak", alasan }).then(() => toast.tampilkan({ judul: "Izin ditolak" }))}
        />
      )}
    </div>
  );

  return (
    <div className="flex flex-col">
      {kembali}
      <h1 className="text-2xl font-extrabold text-navy">Kehadiran mahasiswa</h1>
      <p className="mb-4 text-sm text-text-muted">
        {mentor
          ? "Cocokkan foto absen yang menunggu dengan mahasiswanya, lalu konfirmasi atau tolak. Putuskan absen dan izin dalam 3 hari kerja. Foto hanya untuk Anda, Dosen Pembimbing, dan Biro Immersion."
          : "Anda dapat melihat kehadiran, peta, dan foto. Keputusan atas absen yang menunggu dan izin ada pada Mentor Mitra."}
      </p>
      <div className="flex flex-col gap-4">
        <Card aria-labelledby="judul-peta">
          <CardHeader id="judul-peta" judul="Titik absen" deskripsi="Titik yang sudah diverifikasi Biro Immersion di tempat magang." />
          <CardBody>
            {d.titik.length === 0 ? (
              <p className="text-sm text-text-muted">Belum ada titik absen terverifikasi, sehingga semua absen menunggu penilaian Mentor.</p>
            ) : (
              <Suspense fallback={<p className="text-sm text-text-muted">Memuat peta…</p>}>
                <PetaTitik titik={d.titik.map((t, n) => ({ id: `titik-${n}`, ...t, terverifikasi: true }))} tinggi="h-56 sm:h-72" />
              </Suspense>
            )}
          </CardBody>
        </Card>
        <Card aria-labelledby="judul-kalender">
          <CardHeader id="judul-kalender" judul="Kalender kehadiran" />
          <CardBody>
            <KalenderKehadiran data={d} onGeser={(b) => setParams({ bulan: b }, { state })} aksiPresensi={barisPresensi} aksiIzin={barisIzin} />
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
