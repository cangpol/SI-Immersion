import * as Dialog from "@radix-ui/react-dialog";
import { Camera, LocateFixed, RefreshCw } from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { useAbsen, type JenisPresensi, type PresensiDto } from "../../api/presensi";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { pesanGalat } from "../../lib/galat";
import { LencanaPresensi, penjelasanSebab } from "./lencana";
import { ambilFoto, ambilPosisi, bukaKameraDepan, hentikanKamera, pesanGalatPerangkat, type PosisiPerangkat } from "./perangkat";

const PetaTitik = lazy(() => import("../mitra/PetaTitik"));

type Titik = components["schemas"]["TitikPresensi"];

type Hasil = { foto: Blob; posisi: PosisiPerangkat };

/**
 * Absen dengan foto dari kamera depan. Tidak ada unggah dari galeri: foto selalu diambil di dialog ini. Lokasi diminta
 * sekali, saat tombol Ambil foto ditekan (tidak dilacak terus-menerus), lalu foto dan posisi ditinjau di peta sebelum
 * dikirim. Waktu tidak dikirim; server mencatatnya dari jamnya sendiri.
 */
export function DialogAbsen({
  berkasId,
  jenis,
  titik,
  perluKode,
  kodeAwal,
  onTutup,
}: {
  berkasId: string;
  jenis: JenisPresensi;
  titik: Titik[];
  /** Server meminta kode dari layar tempat magang untuk absen ini. */
  perluKode: boolean;
  /** Kode dari QR yang baru dipindai; kosong bila belum ada. */
  kodeAwal: string;
  onTutup: () => void;
}) {
  const [kode, setKode] = useState(kodeAwal);
  const absen = useAbsen(berkasId);
  const videoRef = useRef<HTMLVideoElement>(null);
  const aliranRef = useRef<MediaStream | null>(null);
  const [percobaan, setPercobaan] = useState(0);
  const [siap, setSiap] = useState(false);
  const [mengambil, setMengambil] = useState(false);
  const [hasil, setHasil] = useState<Hasil | null>(null);
  const [galatPerangkat, setGalatPerangkat] = useState<string>();
  const [terkirim, setTerkirim] = useState<PresensiDto | null>(null);
  const [pemicu] = useState(() => (document.activeElement instanceof HTMLElement ? document.activeElement : null));
  useEffect(() => () => pemicu?.focus(), [pemicu]);

  // Kamera dibuka selama tahap pengambilan foto dan selalu dimatikan saat berpindah tahap atau dialog ditutup.
  useEffect(() => {
    if (hasil || terkirim) return;
    let batal = false;
    bukaKameraDepan()
      .then((aliran) => {
        if (batal) return hentikanKamera(aliran);
        aliranRef.current = aliran;
        if (videoRef.current) videoRef.current.srcObject = aliran;
        setSiap(true);
        setGalatPerangkat(undefined);
      })
      .catch((e: unknown) => {
        if (!batal) setGalatPerangkat(pesanGalatPerangkat(e));
      });
    return () => {
      batal = true;
      setSiap(false);
      hentikanKamera(aliranRef.current);
      aliranRef.current = null;
    };
  }, [percobaan, hasil, terkirim]);

  const urlFoto = useMemo(() => (hasil ? URL.createObjectURL(hasil.foto) : null), [hasil]);
  useEffect(() => () => (urlFoto ? URL.revokeObjectURL(urlFoto) : undefined), [urlFoto]);

  const ambil = async () => {
    const video = videoRef.current;
    if (!video) return;
    setMengambil(true);
    setGalatPerangkat(undefined);
    try {
      // Foto dan lokasi diambil bersamaan pada saat tombol ditekan.
      const [foto, posisi] = await Promise.all([ambilFoto(video), ambilPosisi()]);
      setHasil({ foto, posisi });
    } catch (e) {
      setGalatPerangkat(pesanGalatPerangkat(e));
    } finally {
      setMengambil(false);
    }
  };

  const kirim = () => {
    if (!hasil) return;
    absen.mutate(
      { jenis, latitude: hasil.posisi.latitude, longitude: hasil.posisi.longitude, akurasiM: hasil.posisi.akurasiM, foto: hasil.foto, ...(perluKode && { kode: kode.trim() }) },
      { onSuccess: (p) => setTerkirim(p) },
    );
  };

  const nama = jenis === "masuk" ? "Absen masuk" : "Absen pulang";
  const titikPeta = titik.map((t, i) => ({ id: `titik-${i}`, ...t, terverifikasi: true }));
  const sebab = terkirim ? penjelasanSebab(terkirim) : null;

  return (
    <Dialog.Root open onOpenChange={(buka) => !buka && !absen.isPending && onTutup()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 max-h-[92vh] w-[calc(100%-1.5rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-kartu border border-border bg-card p-4 shadow-xl sm:p-6">
          <Dialog.Title className="font-judul text-lg font-bold text-text">{nama}</Dialog.Title>
          <Dialog.Description className="mt-1.5 text-sm text-text-muted">
            {terkirim
              ? "Absen Anda sudah tercatat. Waktunya dicatat dari jam server."
              : hasil
                ? "Periksa foto dan posisi Anda di peta, lalu kirim. Lokasi hanya diambil saat Anda mengambil foto."
                : "Ambil foto wajah dengan kamera depan. Lokasi Anda dibaca sekali saat foto diambil, tidak dilacak terus-menerus."}
          </Dialog.Description>

          <div className="mt-4 flex flex-col gap-4">
            {terkirim ? (
              <div className="flex flex-col gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <LencanaPresensi p={terkirim} />
                  <span className="text-sm text-text-muted">
                    {terkirim.jenis === "masuk" ? "Masuk" : "Pulang"} pukul {terkirim.jam.replace(":", ".")} WIB
                  </span>
                </div>
                {sebab && <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-warning">{sebab} {terkirim.sebab === "gps_lemah" && "Lain kali absen di tempat terbuka agar posisi lebih tepat. "}Absen tetap tercatat dan menunggu konfirmasi Mentor.</p>}
                <Button className="mt-2 w-full sm:w-auto sm:self-end" onClick={onTutup}>
                  Selesai
                </Button>
              </div>
            ) : hasil ? (
              <>
                {urlFoto && <img src={urlFoto} alt="Foto absen Anda" className="max-h-64 w-full rounded-lg border border-border object-contain" />}
                <Suspense fallback={<p className="text-sm text-text-muted">Memuat peta…</p>}>
                  <PetaTitik titik={titikPeta} posisi={hasil.posisi} tinggi="h-56" />
                </Suspense>
                <p className="flex items-start gap-2 text-sm text-text-muted">
                  <LocateFixed className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                  <span>
                    Akurasi GPS sekitar {Math.round(hasil.posisi.akurasiM)} m.
                    {hasil.posisi.akurasiM > 50 && " Akurasi kurang baik; absen tetap tercatat tetapi menunggu konfirmasi Mentor."}
                    {titik.length === 0 && " Belum ada titik absen terverifikasi, jadi Mentor yang menilai absen ini."}
                  </span>
                </p>
                {perluKode && (
                  <FormField label="Kode di layar tempat magang" petunjuk="Enam huruf dan angka, berganti tiap 30 detik. Tanpa kode, absen tetap tercatat tetapi menunggu konfirmasi Mentor.">
                    {(p) => <Input {...p} value={kode} onChange={(e) => setKode(e.target.value)} maxLength={10} autoCapitalize="characters" autoComplete="off" autoCorrect="off" spellCheck={false} className="font-mono uppercase tracking-widest" />}
                  </FormField>
                )}
                {absen.isError && (
                  <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                    {pesanGalat(absen.error)}
                  </p>
                )}
                <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                  <Button varian="outline" disabled={absen.isPending} onClick={() => setHasil(null)}>
                    <RefreshCw className="size-4" aria-hidden="true" />
                    Ulangi foto
                  </Button>
                  <Button memproses={absen.isPending} onClick={kirim}>
                    Kirim {nama.toLowerCase()}
                  </Button>
                </div>
              </>
            ) : (
              <>
                <div className="overflow-hidden rounded-lg border border-border bg-navy">
                  <video ref={videoRef} autoPlay playsInline muted aria-label="Pratinjau kamera depan" className="aspect-[3/4] w-full -scale-x-100 object-cover sm:aspect-video" />
                </div>
                {galatPerangkat && (
                  <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                    {galatPerangkat}
                  </p>
                )}
                <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                  <Button varian="outline" onClick={onTutup} disabled={mengambil}>
                    Batal
                  </Button>
                  {galatPerangkat && !siap ? (
                    <Button onClick={() => setPercobaan((n) => n + 1)}>Coba lagi</Button>
                  ) : (
                    <Button disabled={!siap} memproses={mengambil} onClick={() => void ambil()}>
                      <Camera className="size-4" aria-hidden="true" />
                      Ambil foto
                    </Button>
                  )}
                </div>
              </>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
