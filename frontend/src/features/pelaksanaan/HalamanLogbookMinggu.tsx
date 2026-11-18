import { useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, CloudOff, Download, Info, Trash2, Upload, WifiOff } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useParams } from "react-router-dom";
import {
  useAjukanLogbook,
  useDetailLogbook,
  useHapusBukti,
  useSimpanLogbook,
  useUnduhBukti,
  useUnggahBukti,
  type DetailLogbook,
} from "../../api/pelaksanaan";
import { usePendaftaranSaya } from "../../api/pendaftaran";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, formatTanggalJam, formatUkuran } from "../../lib/format";
import { GalatPermintaan, pesanGalat } from "../../lib/galat";
import { bacaDraf, hapusDraf, simpanDraf, type DrafLokal } from "./drafLokal";
import { LencanaLogbook, LencanaTerlambat } from "./lencana";

const MAKS_BYTE = 5 * 1024 * 1024;
const MAKS_URAIAN = 2000;
const MAKS_TEKS = 3000;
const NAMA_HARI = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
const TIDAK_DARING =
  "Tidak ada koneksi ke server. Draf Anda tetap tersimpan di perangkat ini; simpan lagi ke server saat sudah daring.";

type Isi = { kegiatan: Record<string, string>; cplId: string[]; kendala: string; refleksi: string };

function dariServer(d: DetailLogbook): Isi {
  return {
    kegiatan: Object.fromEntries(d.kegiatan.map((k) => [k.tanggal, k.uraian])),
    cplId: d.cpl_id,
    kendala: d.kendala,
    refleksi: d.refleksi,
  };
}

function tambahHari(iso: string, n: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(Date.UTC(y!, m! - 1, d! + n)).toISOString().slice(0, 10);
}

function useDaring(): boolean {
  const [daring, setDaring] = useState(() => navigator.onLine);
  useEffect(() => {
    const hidup = () => setDaring(true);
    const mati = () => setDaring(false);
    window.addEventListener("online", hidup);
    window.addEventListener("offline", mati);
    return () => {
      window.removeEventListener("online", hidup);
      window.removeEventListener("offline", mati);
    };
  }, []);
  return daring;
}

function KeteranganStatus({ d }: { d: DetailLogbook }) {
  let teks: string | null = null;
  if (d.status === "diajukan") teks = "Logbook ini menunggu konfirmasi Mentor Mitra. Isinya terkunci selama diperiksa; bila dikembalikan, Anda bisa merevisinya.";
  else if (d.status === "dikonfirmasi_mentor") teks = "Mentor Mitra sudah mengonfirmasi. Logbook ini menunggu validasi Dosen Pembimbing dan isinya terkunci selama diperiksa.";
  else if (d.status === "divalidasi_pembimbing") teks = "Logbook ini sudah divalidasi Dosen Pembimbing dan terkunci. Isinya tidak bisa diubah lagi.";
  else if (!d.boleh_diisi) teks = "Logbook minggu ini tidak bisa diisi sekarang: berkas Anda belum atau tidak lagi dalam pelaksanaan, atau minggu ini di luar masa penempatan.";
  if (!teks) return null;
  return (
    <p className="flex items-start gap-2 rounded-lg bg-blue-50 px-3 py-2 text-sm text-primary">
      <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {teks}
    </p>
  );
}

function FormLogbook({
  berkasId,
  minggu,
  detail,
  muatUlang,
  onBuangDraf,
}: {
  berkasId: string;
  minggu: string;
  detail: DetailLogbook;
  muatUlang: () => Promise<DetailLogbook>;
  onBuangDraf: () => void;
}) {
  const toast = useToast();
  const klienKueri = useQueryClient();
  const daring = useDaring();
  const simpan = useSimpanLogbook(berkasId, minggu);
  const ajukan = useAjukanLogbook(berkasId);
  const unggah = useUnggahBukti(berkasId);
  const hapus = useHapusBukti(berkasId);
  const unduh = useUnduhBukti();
  const input = useRef<HTMLInputElement>(null);

  // Draf yang belum tersimpan ke server (mis. disunting saat luring) dipulihkan dari perangkat ini.
  const [lokal] = useState<DrafLokal | null>(() => bacaDraf(berkasId, minggu));
  // `suntingan` ada selama ada perubahan yang belum tersimpan ke server; tanpa itu isian mengikuti data server terbaru.
  const [suntingan, setSuntingan] = useState<Isi | null>(() =>
    lokal ? { kegiatan: lokal.kegiatan, cplId: lokal.cplId, kendala: lokal.kendala, refleksi: lokal.refleksi } : null,
  );
  const [versiLokal, setVersiLokal] = useState<number | null>(lokal ? lokal.versiDasar : null);
  const kotor = suntingan !== null;
  const isi = suntingan ?? dariServer(detail);
  const versiDasar = kotor ? versiLokal : (detail.versi ?? null);
  const [dialogAjukan, setDialogAjukan] = useState(false);
  const [galat, setGalat] = useState<string>();
  const [galatAjukan, setGalatAjukan] = useState<string>();

  const bentrok = kotor && versiDasar !== (detail.versi ?? null);
  const bisaUbah = detail.boleh_diisi;

  const ubah = (sebagian: Partial<Isi>) => {
    const baru = { ...isi, ...sebagian };
    const dasar = kotor ? versiLokal : (detail.versi ?? null);
    setSuntingan(baru);
    setVersiLokal(dasar);
    simpanDraf(berkasId, minggu, { versiDasar: dasar, ...baru });
  };

  const badan = (versi: number | null) => ({
    versi,
    kegiatan: Object.entries(isi.kegiatan)
      .filter(([, uraian]) => uraian.trim() !== "")
      .map(([tanggal, uraian]) => ({ tanggal, uraian })),
    cpl_id: isi.cplId,
    kendala: isi.kendala,
    refleksi: isi.refleksi,
  });

  /** Menyimpan ke server dengan versi dasar; sukses menghapus draf perangkat dan memuat ulang isian dari server. */
  const simpanKeServer = async (versi: number | null): Promise<DetailLogbook> => {
    const hasil = await simpan.mutateAsync(badan(versi));
    hapusDraf(berkasId, minggu);
    setSuntingan(null);
    return hasil;
  };

  const tanganiGalatSimpan = (e: unknown) => {
    if (e instanceof GalatPermintaan) {
      setGalat(pesanGalat(e));
      if (e.status === 409) void klienKueri.invalidateQueries({ queryKey: ["pelaksanaan", "logbook", berkasId] });
    } else {
      setGalat(TIDAK_DARING);
    }
  };

  const klikSimpan = async () => {
    setGalat(undefined);
    try {
      await simpanKeServer(versiDasar);
      toast.tampilkan({ judul: "Draf tersimpan", pesan: "Logbook minggu ini sudah tersimpan di server." });
    } catch (e) {
      tanganiGalatSimpan(e);
    }
  };

  const timpa = async () => {
    setGalat(undefined);
    try {
      const terbaru = await muatUlang();
      await simpanKeServer(terbaru.versi ?? null);
      toast.tampilkan({ judul: "Draf tersimpan", pesan: "Isian server digantikan oleh draf Anda." });
    } catch (e) {
      tanganiGalatSimpan(e);
    }
  };

  const kirimAjukan = async () => {
    setGalatAjukan(undefined);
    try {
      const sudah = kotor || !detail.logbook_id ? await simpanKeServer(versiDasar) : detail;
      await ajukan.mutateAsync(sudah.logbook_id!);
      setDialogAjukan(false);
      toast.tampilkan({ judul: "Logbook diajukan", pesan: "Menunggu konfirmasi Mentor Mitra." });
    } catch (e) {
      setGalatAjukan(e instanceof GalatPermintaan ? pesanGalat(e) : TIDAK_DARING);
    }
  };

  const pilihBukti = async (berkas: File | undefined) => {
    if (!berkas) return;
    setGalat(undefined);
    if (berkas.size > MAKS_BYTE) {
      setGalat("Berkas lebih dari 5 MB. Kecilkan ukurannya (misalnya kompres PDF atau foto) lalu unggah lagi.");
      return;
    }
    try {
      // Bukti menempel pada logbook yang sudah ada, jadi isian disimpan dulu bila belum.
      const sudah = kotor || !detail.logbook_id ? await simpanKeServer(versiDasar) : detail;
      await unggah.mutateAsync({ logbookId: sudah.logbook_id!, berkas });
      toast.tampilkan({ judul: "Bukti diunggah" });
    } catch (e) {
      tanganiGalatSimpan(e);
    }
  };

  const hari = NAMA_HARI.map((nama, i) => ({ nama, tanggal: tambahHari(detail.minggu_mulai, i) }));
  const galatLain = unggah.isError ? pesanGalat(unggah.error) : hapus.isError ? pesanGalat(hapus.error) : unduh.isError ? pesanGalat(unduh.error) : undefined;
  const pesanGalatTampil = galat ?? galatLain;

  return (
    <div className="flex flex-col gap-4">
      {detail.alasan_kembali && detail.status === "draf" && (
        <section aria-label="Alasan pengembalian" className="rounded-kartu border border-amber-300 bg-amber-50 p-4">
          <h2 className="text-base font-bold text-warning">
            Dikembalikan oleh {detail.dikembalikan_oleh === "dosen_pembimbing" ? "Dosen Pembimbing" : "Mentor Mitra"}
          </h2>
          <p className="mt-1 text-sm text-text">{detail.alasan_kembali}</p>
          {detail.dikembalikan_pada && <p className="mt-1 text-sm text-text-muted">{formatTanggalJam(detail.dikembalikan_pada)}</p>}
          <p className="mt-2 text-sm text-text-muted">Perbaiki bagian yang dimaksud, lalu ajukan kembali. Pemeriksaan akan dimulai lagi dari Mentor Mitra.</p>
        </section>
      )}

      {!daring && (
        <p role="status" className="flex items-start gap-2 rounded-lg bg-slate-100 px-3 py-2 text-sm text-text">
          <WifiOff className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          Anda sedang luring. Perubahan disimpan di perangkat ini dan bisa dikirim ke server saat sudah daring.
        </p>
      )}

      {kotor && !bentrok && bisaUbah && (
        <p role="status" className="flex flex-wrap items-center gap-2 rounded-lg bg-blue-50 px-3 py-2 text-sm text-primary">
          <CloudOff className="size-4 shrink-0" aria-hidden="true" />
          <span>Draf di perangkat ini belum tersimpan ke server.</span>
        </p>
      )}

      {bentrok && (
        <section role="alert" aria-label="Isian berubah di server" className="rounded-kartu border border-amber-300 bg-amber-50 p-4">
          <h2 className="text-base font-bold text-warning">Isian di server sudah berubah</h2>
          <p className="mt-1 text-sm text-text">
            Logbook minggu ini diubah dari perangkat atau tab lain setelah draf di perangkat ini dimulai. Pilih isian yang dipakai.
          </p>
          <div className="mt-3 flex flex-col gap-2 sm:flex-row">
            <Button
              varian="outline"
              onClick={() => {
                hapusDraf(berkasId, minggu);
                setSuntingan(null);
                onBuangDraf();
              }}
            >
              Pakai isian server
            </Button>
            <Button varian="outline" memproses={simpan.isPending} onClick={() => void timpa()} disabled={!daring}>
              Timpa dengan draf saya
            </Button>
          </div>
        </section>
      )}

      <KeteranganStatus d={detail} />

      <Card aria-labelledby="judul-kegiatan">
        <CardHeader id="judul-kegiatan" judul="Kegiatan harian" deskripsi="Tulis apa yang Anda kerjakan tiap hari. Hari tanpa kegiatan boleh dikosongkan." />
        <CardBody className="flex flex-col gap-4">
          {hari.map((h) => (
            <FormField
              key={h.tanggal}
              label={`${h.nama}, ${formatTanggal(h.tanggal)}`}
              petunjuk={bisaUbah ? `${(isi.kegiatan[h.tanggal] ?? "").length}/${MAKS_URAIAN} karakter` : undefined}
            >
              {(p) => (
                <Textarea
                  {...p}
                  value={isi.kegiatan[h.tanggal] ?? ""}
                  maxLength={MAKS_URAIAN}
                  readOnly={!bisaUbah}
                  onChange={(e) => ubah({ kegiatan: { ...isi.kegiatan, [h.tanggal]: e.target.value } })}
                />
              )}
            </FormField>
          ))}
          <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text-muted">
            Jam kegiatan: belum tersedia. Jam terisi otomatis dari presensi, jadi tidak perlu Anda isi.
          </p>
        </CardBody>
      </Card>

      <Card aria-labelledby="judul-refleksi">
        <CardHeader id="judul-refleksi" judul="CPL, kendala, dan refleksi" />
        <CardBody className="flex flex-col gap-4">
          <fieldset className="flex flex-col gap-1">
            <legend className="mb-1 text-sm font-semibold text-text">CPL yang dilatih minggu ini</legend>
            {detail.pilihan_cpl.length === 0 ? (
              <p className="text-sm text-text-muted">Program studi Anda belum punya daftar CPL. Hubungi Kaprodi agar CPL ditambahkan sebelum Anda mengajukan.</p>
            ) : (
              detail.pilihan_cpl.map((c) => (
                <label key={c.id} className="flex min-h-11 items-start gap-3 rounded-lg px-1 py-2 text-[15px] text-text">
                  <input
                    type="checkbox"
                    className="mt-0.5 size-5 shrink-0"
                    checked={isi.cplId.includes(c.id)}
                    disabled={!bisaUbah}
                    onChange={(e) => ubah({ cplId: e.target.checked ? [...isi.cplId, c.id] : isi.cplId.filter((x) => x !== c.id) })}
                  />
                  <span>
                    <span className="font-semibold">{c.kode}</span> · {c.deskripsi}
                  </span>
                </label>
              ))
            )}
          </fieldset>
          <FormField label="Kendala" petunjuk={bisaUbah ? "Tulis hambatan yang Anda hadapi, atau kosongkan bila tidak ada." : undefined}>
            {(p) => <Textarea {...p} value={isi.kendala} maxLength={MAKS_TEKS} readOnly={!bisaUbah} onChange={(e) => ubah({ kendala: e.target.value })} />}
          </FormField>
          <FormField label="Refleksi" petunjuk={bisaUbah ? "Wajib diisi sebelum diajukan: apa yang Anda pelajari minggu ini?" : undefined}>
            {(p) => <Textarea {...p} value={isi.refleksi} maxLength={MAKS_TEKS} readOnly={!bisaUbah} onChange={(e) => ubah({ refleksi: e.target.value })} />}
          </FormField>
        </CardBody>
      </Card>

      <Card aria-labelledby="judul-bukti">
        <CardHeader
          id="judul-bukti"
          judul="Bukti kegiatan"
          deskripsi={bisaUbah ? "Foto atau dokumen pendukung: PDF, PNG, atau JPEG, maksimal 5 MB, paling banyak 5 berkas." : undefined}
        />
        <CardBody className="flex flex-col gap-3">
          {detail.bukti.length === 0 ? (
            <p className="text-sm text-text-muted">Belum ada bukti.</p>
          ) : (
            <ul className="divide-y divide-border">
              {detail.bukti.map((b) => (
                <li key={b.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                  <span className="text-sm text-text">
                    {b.nama_asli} <span className="text-text-muted">· {formatUkuran(b.ukuran_byte)}</span>
                  </span>
                  <span className="flex gap-1">
                    <Button varian="ghost" aria-label={`Unduh ${b.nama_asli}`} onClick={() => unduh.mutate(b.id)}>
                      <Download className="size-4" aria-hidden="true" />
                      Unduh
                    </Button>
                    {bisaUbah && (
                      <Button varian="ghost" aria-label={`Hapus ${b.nama_asli}`} memproses={hapus.isPending} onClick={() => hapus.mutate(b.id)}>
                        <Trash2 className="size-4" aria-hidden="true" />
                        Hapus
                      </Button>
                    )}
                  </span>
                </li>
              ))}
            </ul>
          )}
          {bisaUbah && (
            <>
              <input
                ref={input}
                type="file"
                accept="application/pdf,image/png,image/jpeg"
                aria-label="Pilih berkas bukti"
                className="sr-only"
                tabIndex={-1}
                onChange={(e) => {
                  void pilihBukti(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              <Button varian="outline" className="self-start" memproses={unggah.isPending} disabled={!daring} onClick={() => input.current?.click()}>
                <Upload className="size-4" aria-hidden="true" />
                Unggah bukti
              </Button>
            </>
          )}
        </CardBody>
      </Card>

      {pesanGalatTampil && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalatTampil}
        </p>
      )}

      {bisaUbah && (
        <Card className="p-4">
          <div className="flex flex-col gap-2 sm:flex-row sm:justify-end">
            <Button varian="outline" memproses={simpan.isPending} disabled={!daring || bentrok} onClick={() => void klikSimpan()}>
              {kotor ? "Simpan draf ke server" : "Simpan draf"}
            </Button>
            <Button
              disabled={!daring || bentrok}
              onClick={() => {
                setGalatAjukan(undefined);
                setDialogAjukan(true);
              }}
            >
              Ajukan ke Mentor
            </Button>
          </div>
        </Card>
      )}

      <ConfirmDialog
        terbuka={dialogAjukan}
        onTutup={() => setDialogAjukan(false)}
        judul="Ajukan logbook ke Mentor?"
        deskripsi="Setelah diajukan, isi logbook terkunci sampai Mentor atau Dosen memeriksanya. Bila dikembalikan, Anda bisa merevisinya dan mengajukan lagi."
        labelKonfirmasi="Ajukan"
        memproses={ajukan.isPending || simpan.isPending}
        onKonfirmasi={() => void kirimAjukan()}
        galat={galatAjukan}
      />
    </div>
  );
}

/** Form logbook satu minggu (`:minggu` = tanggal Senin). Halaman penuh agar nyaman di HP. */
export function HalamanLogbookMinggu() {
  const { minggu = "" } = useParams();
  const pend = usePendaftaranSaya(true);
  const berkasId = pend.data?.berkas_id ?? undefined;
  const detail = useDetailLogbook(berkasId, minggu);
  const [paksa, setPaksa] = useState(0);

  const kembali = (
    <Link to="/modul/pelaksanaan" className={kelasButton("ghost", "mb-2 -ml-3 self-start")}>
      <ArrowLeft className="size-4" aria-hidden="true" />
      Kembali ke Pelaksanaan
    </Link>
  );

  if (pend.isPending || (berkasId && detail.isPending)) {
    return (
      <div className="flex flex-col">
        {kembali}
        <p className="text-sm text-text-muted">Memuat logbook…</p>
      </div>
    );
  }
  if (!berkasId || detail.isError || !detail.data) {
    return (
      <div className="flex flex-col">
        {kembali}
        <Card>
          <CardBody>
            <EmptyState
              ikon={Info}
              judul={berkasId ? "Logbook tidak bisa dibuka" : "Belum ada berkas"}
              deskripsi={
                berkasId
                  ? pesanGalat(detail.error)
                  : "Logbook diisi setelah berkas Anda sampai tahap pelaksanaan. Mulai atau lanjutkan pendaftaran di Berkas Saya."
              }
              aksi={
                <Link to="/modul/pelaksanaan" className={kelasButton("primary")}>
                  Kembali ke daftar logbook
                </Link>
              }
            />
          </CardBody>
        </Card>
      </div>
    );
  }
  const d = detail.data;
  return (
    <div className="flex flex-col">
      {kembali}
      <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">Logbook minggu ke-{d.nomor}</h1>
          <p className="text-sm text-text-muted">
            {formatTanggal(d.minggu_mulai)} sampai {formatTanggal(d.minggu_selesai)} · tenggat {formatTanggalJam(d.tenggat)}
          </p>
        </div>
        <div className="flex flex-wrap gap-1.5">
          <LencanaLogbook status={d.status} label={d.status_label} />
          {d.terlambat && d.status !== "divalidasi_pembimbing" && <LencanaTerlambat />}
        </div>
      </div>
      <FormLogbook
        key={`${d.logbook_id ?? "baru"}:${paksa}`}
        berkasId={berkasId}
        minggu={minggu}
        detail={d}
        muatUlang={async () => {
          const r = await detail.refetch();
          if (!r.data) throw r.error;
          return r.data;
        }}
        onBuangDraf={() => setPaksa((n) => n + 1)}
      />
    </div>
  );
}
