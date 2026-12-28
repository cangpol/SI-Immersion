import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, CircleAlert, MapPin, MapPinned, Plus, TriangleAlert } from "lucide-react";
import { lazy, Suspense, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { klien } from "../../api/klien";
import { useLowongan } from "../../api/lowongan";
import type { SlotJadwal } from "../../api/presensi";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { useToast } from "../../components/ui/Toast";
import { formatRupiah } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";
import { JadwalKerja, ringkasJadwal } from "./JadwalKerja";
import { FieldUangSaku, uangSakuDariTeks } from "./FieldUangSaku";
import { KartuKodeAbsen } from "./KartuKodeAbsen";
import { KartuMentorLowongan } from "./KartuMentorLowongan";
import { LencanaLowongan, labelAksiLowongan } from "./lencana";

const PetaTitik = lazy(() => import("./PetaTitik"));

type Detail = components["schemas"]["DetailLowongan"];
type Titik = components["schemas"]["TitikDto"];
type AksiLowongan = components["schemas"]["AksiLowongan"];

const KEMBALI = (
  <Link to="/modul/mitra/lowongan" className={kelasButton("ghost", "-ml-3 w-fit")}>
    <ArrowLeft className="size-4" aria-hidden="true" />
    Kembali ke Lowongan
  </Link>
);

/** Koordinat ditampilkan dengan titik desimal 6 digit (sesuai penyimpanan); bukan angka akademik. */
const fmtKoordinat = (n: number) => n.toFixed(6);

// ------------------------------------------------------------------ isi lowongan (PIC, Draf)

function FormIsi({ l }: { l: Detail }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [judul, setJudul] = useState(l.judul);
  const [deskripsi, setDeskripsi] = useState(l.deskripsi ?? "");
  const [kompetensi, setKompetensi] = useState(l.kompetensi ?? "");
  const [kuota, setKuota] = useState(String(l.kuota));
  const [lokasi, setLokasi] = useState(l.lokasi ?? "");
  const [uangSaku, setUangSaku] = useState(l.uang_saku == null ? "" : String(l.uang_saku));
  const [jadwal, setJadwal] = useState<SlotJadwal[]>(l.jadwal_kerja ?? []);
  const [galatLokal, setGalatLokal] = useState<string>();

  const simpan = useMutation({
    mutationFn: async () =>
      pastikan(
        await klien.PUT("/api/lowongan/{id}", {
          params: { path: { id: l.id } },
          body: { judul: judul.trim(), deskripsi: deskripsi.trim() || null, kompetensi: kompetensi.trim() || null, kuota: Number(kuota), lokasi: lokasi.trim() || null, jadwal_kerja: jadwal.length ? jadwal : null, uang_saku: uangSakuDariTeks(uangSaku) },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["lowongan"] });
      tampilkan({ judul: "Lowongan disimpan" });
    },
  });

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        const n = Number(kuota);
        if (!judul.trim()) return setGalatLokal("Isi judul lowongan.");
        if (!Number.isInteger(n) || n < 1) return setGalatLokal("Kuota harus bilangan bulat minimal 1.");
        setGalatLokal(undefined);
        simpan.mutate();
      }}
    >
      <FormField label="Judul lowongan">{(p) => <Input {...p} value={judul} onChange={(e) => setJudul(e.target.value)} maxLength={150} />}</FormField>
      <FormField label="Deskripsi pekerjaan atau proyek">{(p) => <Textarea {...p} rows={4} value={deskripsi} onChange={(e) => setDeskripsi(e.target.value)} />}</FormField>
      <FormField label="Kompetensi yang dibutuhkan">{(p) => <Textarea {...p} rows={2} value={kompetensi} onChange={(e) => setKompetensi(e.target.value)} />}</FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Kuota">{(p) => <Input {...p} type="number" inputMode="numeric" min={1} value={kuota} onChange={(e) => setKuota(e.target.value)} />}</FormField>
        <FormField label="Lokasi">{(p) => <Input {...p} value={lokasi} onChange={(e) => setLokasi(e.target.value)} />}</FormField>
      </div>
      <FieldUangSaku nilai={uangSaku} onUbah={setUangSaku} />
      <JadwalKerja nilai={jadwal} onUbah={setJadwal} />
      {(galatLokal || simpan.isError) && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {galatLokal ?? pesanGalat(simpan.error)}
        </p>
      )}
      <div>
        <Button type="submit" varian="outline" memproses={simpan.isPending}>
          Simpan isi lowongan
        </Button>
      </div>
    </form>
  );
}

function RingkasIsi({ l }: { l: Detail }) {
  return (
    <dl className="grid gap-3 text-[15px] sm:grid-cols-2">
      <div className="sm:col-span-2">
        <dt className="text-sm text-text-muted">Deskripsi</dt>
        <dd className="whitespace-pre-line">{l.deskripsi || <span className="text-text-muted">Belum diisi</span>}</dd>
      </div>
      <div>
        <dt className="text-sm text-text-muted">Kompetensi</dt>
        <dd className="whitespace-pre-line">{l.kompetensi || <span className="text-text-muted">-</span>}</dd>
      </div>
      <div>
        <dt className="text-sm text-text-muted">Kuota · lokasi</dt>
        <dd>
          {l.kuota} mahasiswa · {l.lokasi || "-"}
        </dd>
      </div>
      <div>
        <dt className="text-sm text-text-muted">Uang saku per bulan</dt>
        <dd>{l.uang_saku == null ? "Belum diumumkan" : l.uang_saku === 0 ? "Tidak ada" : formatRupiah(l.uang_saku)}</dd>
      </div>
      <div>
        <dt className="text-sm text-text-muted">Jadwal kerja (WIB)</dt>
        <dd>{ringkasJadwal(l.jadwal_kerja)}</dd>
      </div>
    </dl>
  );
}

// ------------------------------------------------------------------ titik absen

type Rancangan = { id?: string; nama: string; latitude: string; longitude: string; radius: string };

function DialogTitik({ lowonganId, awal, onTutup }: { lowonganId: string; awal: Rancangan; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [nama, setNama] = useState(awal.nama);
  const [lintang, setLintang] = useState(awal.latitude);
  const [bujur, setBujur] = useState(awal.longitude);
  const [radius, setRadius] = useState(awal.radius);
  const [galatLokal, setGalatLokal] = useState<string>();

  const simpan = useMutation({
    mutationFn: async () => {
      const body = { nama: nama.trim(), latitude: Number(lintang.replace(",", ".")), longitude: Number(bujur.replace(",", ".")), radius_m: Number(radius) };
      return awal.id
        ? pastikan(await klien.PUT("/api/titik-absen/{id}", { params: { path: { id: awal.id } }, body }))
        : pastikan(await klien.POST("/api/lowongan/{id}/titik", { params: { path: { id: lowonganId } }, body }));
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["lowongan"] });
      tampilkan({ judul: awal.id ? "Titik diperbarui" : "Titik ditambahkan", pesan: "Titik diverifikasi Biro Immersion setelah lowongan diajukan." });
      onTutup();
    },
  });

  return (
    <DialogForm
      judul={awal.id ? "Ubah titik absen" : "Titik absen baru"}
      deskripsi="Mahasiswa hanya dapat absen di dalam radius titik ini. Klik peta untuk mengisi koordinat, atau ketik langsung."
      labelKirim="Simpan titik"
      onTutup={onTutup}
      onKirim={() => {
        const la = Number(lintang.replace(",", "."));
        const lo = Number(bujur.replace(",", "."));
        const r = Number(radius);
        if (!nama.trim()) return setGalatLokal("Isi nama titik, mis. Gerbang utama.");
        if (!lintang.trim() || !Number.isFinite(la) || la < -90 || la > 90) return setGalatLokal("Lintang harus angka antara -90 dan 90.");
        if (!bujur.trim() || !Number.isFinite(lo) || lo < -180 || lo > 180) return setGalatLokal("Bujur harus angka antara -180 dan 180.");
        if (!Number.isInteger(r) || r < 10 || r > 5000) return setGalatLokal("Radius harus bilangan bulat 10 sampai 5000 meter.");
        setGalatLokal(undefined);
        simpan.mutate();
      }}
      memproses={simpan.isPending}
      galat={galatLokal ?? (simpan.isError ? pesanGalat(simpan.error) : null)}
    >
      <FormField label="Nama titik">{(p) => <Input {...p} value={nama} onChange={(e) => setNama(e.target.value)} maxLength={150} />}</FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Lintang">{(p) => <Input {...p} inputMode="decimal" value={lintang} onChange={(e) => setLintang(e.target.value)} />}</FormField>
        <FormField label="Bujur">{(p) => <Input {...p} inputMode="decimal" value={bujur} onChange={(e) => setBujur(e.target.value)} />}</FormField>
      </div>
      <FormField label="Radius (meter)" petunjuk="Usulan awal 100 meter; boleh 10 sampai 5000.">
        {(p) => <Input {...p} type="number" inputMode="numeric" min={10} max={5000} value={radius} onChange={(e) => setRadius(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}

function BarisTitik({ t, dipilih, onPilih, onUbah, onHapus, onVerifikasi }: { t: Titik; dipilih: boolean; onPilih: () => void; onUbah: () => void; onHapus: () => void; onVerifikasi: () => void }) {
  const aksi = t.aksi_tersedia;
  return (
    <li className={`flex flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6 ${dipilih ? "bg-surface" : ""}`}>
      <div className="min-w-0">
        <button type="button" onClick={onPilih} className="min-h-11 text-left font-semibold text-primary hover:underline" aria-label={`Tampilkan ${t.nama} di peta`}>
          {t.nama}
        </button>
        <p className="text-sm text-text-muted">
          {fmtKoordinat(t.latitude)}, {fmtKoordinat(t.longitude)} · radius {t.radius_m} m
        </p>
        <div className="mt-1">
          {t.terverifikasi ? (
            <Lencana ikon={MapPinned} nada="sukses">
              Terverifikasi
            </Lencana>
          ) : (
            <Lencana ikon={MapPin} nada="peringatan">
              Belum diverifikasi
            </Lencana>
          )}
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        {aksi.includes("verifikasi") && (
          <Button varian="outline" onClick={onVerifikasi} aria-label={`Verifikasi titik ${t.nama}`}>
            Verifikasi
          </Button>
        )}
        {aksi.includes("ubah") && (
          <Button varian="outline" onClick={onUbah} aria-label={`Ubah titik ${t.nama}`}>
            Ubah
          </Button>
        )}
        {aksi.includes("hapus") && (
          <Button varian="outline" onClick={onHapus} aria-label={`Hapus titik ${t.nama}`}>
            Hapus
          </Button>
        )}
      </div>
    </li>
  );
}

// ------------------------------------------------------------------ halaman

type Konfirmasi =
  | { jenis: "aksi"; aksi: AksiLowongan }
  | { jenis: "verifikasi"; titik: Titik }
  | { jenis: "hapus"; titik: Titik };

export function HalamanDetailLowongan() {
  const { id = "" } = useParams();
  const q = useLowongan(id);
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [dialogTitik, setDialogTitik] = useState<Rancangan | null>(null);
  const [konfirmasi, setKonfirmasi] = useState<Konfirmasi | null>(null);
  const [alasan, setAlasan] = useState("");
  const [dipilihId, setDipilihId] = useState<string>();

  const jalankan = useMutation({
    mutationFn: async (k: Konfirmasi) => {
      if (k.jenis === "aksi") {
        return pastikan(
          await klien.POST("/api/lowongan/{id}/aksi", { params: { path: { id } }, body: { aksi: k.aksi, alasan: k.aksi === "kembalikan" ? alasan.trim() || null : null } }),
        );
      }
      if (k.jenis === "verifikasi") {
        return pastikan(await klien.POST("/api/titik-absen/{id}/verifikasi", { params: { path: { id: k.titik.id } } }));
      }
      return pastikan(await klien.DELETE("/api/titik-absen/{id}", { params: { path: { id: k.titik.id } } }));
    },
    onSuccess: async (_, k) => {
      await klienKueri.invalidateQueries({ queryKey: ["lowongan"] });
      tampilkan({ judul: k.jenis === "aksi" ? `${labelAksiLowongan(k.aksi)} berhasil` : k.jenis === "verifikasi" ? "Titik diverifikasi" : "Titik dihapus" });
      setKonfirmasi(null);
      setAlasan("");
    },
  });

  if (q.isPending) {
    return (
      <p role="status" className="text-sm text-text-muted">
        Memuat lowongan…
      </p>
    );
  }
  if (q.isError) {
    return (
      <div className="flex flex-col gap-3">
        {KEMBALI}
        <p role="alert" className="font-medium text-danger">
          {pesanGalat(q.error)}
        </p>
      </div>
    );
  }
  const l = q.data;
  const aksiHeader = l.aksi_tersedia as AksiLowongan[];
  const perluPeringatanPks = !l.pks_berlaku && (l.status === "draf" || l.status === "diajukan");

  const tutupKonfirmasi = () => {
    jalankan.reset();
    setKonfirmasi(null);
    setAlasan("");
  };

  return (
    <div className="flex flex-col gap-6">
      {KEMBALI}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">{l.judul}</h1>
          <p className="mt-1 text-sm text-text-muted">
            <Link to={`/modul/mitra/${l.mitra_id}`} className="text-primary hover:underline">
              {l.mitra}
            </Link>{" "}
            · {l.skema} · {l.periode}
          </p>
          <div className="mt-2">
            <LencanaLowongan status={l.status} label={l.status_label} />
          </div>
        </div>
        {aksiHeader.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {aksiHeader.map((a, i) => (
              <Button key={a} varian={i === 0 ? "primary" : "outline"} onClick={() => setKonfirmasi({ jenis: "aksi", aksi: a })}>
                {labelAksiLowongan(a)}
              </Button>
            ))}
          </div>
        )}
      </div>

      {l.alasan_pengembalian && l.status === "draf" && (
        <p role="status" className="flex items-start gap-2 rounded-lg border border-border bg-amber-50 px-4 py-3 text-sm text-warning">
          <CircleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>
            <strong>Dikembalikan Biro Immersion.</strong> {l.alasan_pengembalian} Perbaiki lalu ajukan kembali.
          </span>
        </p>
      )}
      {perluPeringatanPks && (
        <p role="alert" className="flex items-start gap-2 rounded-lg border border-border bg-red-50 px-4 py-3 text-sm text-danger">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>Mitra belum memiliki PKS yang berlaku hari ini, sehingga lowongan tidak dapat diajukan atau dipublikasikan. Hubungi Biro Kerja Sama untuk menerbitkan atau memperpanjang PKS.</span>
        </p>
      )}

      <Card aria-labelledby="judul-isi-lowongan">
        <CardHeader id="judul-isi-lowongan" judul="Isi lowongan" deskripsi={l.boleh_ubah ? "Dapat diubah selama berstatus Draf." : undefined} />
        <CardBody>{l.boleh_ubah ? <FormIsi key={`${l.id}-${l.judul}-${l.kuota}`} l={l} /> : <RingkasIsi l={l} />}</CardBody>
      </Card>

      <KartuMentorLowongan l={l} />

      <KartuKodeAbsen l={l} />

      <Card aria-labelledby="judul-titik">
        <CardHeader
          id="judul-titik"
          judul="Titik absen"
          deskripsi="Mahasiswa absen dengan foto di dalam radius titik. Staf Biro Immersion memverifikasi tiap titik sebelum lowongan dipublikasikan."
          aksi={
            l.boleh_ubah && (
              <Button varian="outline" onClick={() => setDialogTitik({ nama: "", latitude: "", longitude: "", radius: "100" })}>
                <Plus className="size-4" aria-hidden="true" />
                Titik baru
              </Button>
            )
          }
        />
        <CardBody className="flex flex-col gap-2">
          <Suspense
            fallback={
              <p role="status" className="flex h-72 items-center justify-center rounded-lg border border-border bg-surface text-sm text-text-muted sm:h-96">
                Memuat peta…
              </p>
            }
          >
            <PetaTitik
              titik={l.titik}
              dipilihId={dipilihId}
              onKlik={l.boleh_ubah ? (la, lo) => setDialogTitik({ nama: "", latitude: String(la), longitude: String(lo), radius: "100" }) : undefined}
            />
          </Suspense>
          {l.boleh_ubah && <p className="text-sm text-text-muted">Klik lokasi di peta untuk menambah titik, atau gunakan tombol Titik baru untuk mengetik koordinat.</p>}
        </CardBody>
        {l.titik.length === 0 ? (
          <EmptyState
            ikon={MapPin}
            judul="Belum ada titik absen"
            deskripsi={l.boleh_ubah ? "Klik lokasi tempat magang di peta, beri nama, lalu simpan. Minimal satu titik diperlukan sebelum diajukan." : "PIC mitra menandai titik absen sebelum lowongan diajukan."}
            aksi={l.boleh_ubah ? <Button onClick={() => setDialogTitik({ nama: "", latitude: "", longitude: "", radius: "100" })}>Titik baru</Button> : undefined}
          />
        ) : (
          <ul className="divide-y divide-border border-t border-border">
            {l.titik.map((t) => (
              <BarisTitik
                key={t.id}
                t={t}
                dipilih={t.id === dipilihId}
                onPilih={() => setDipilihId(t.id)}
                onUbah={() => setDialogTitik({ id: t.id, nama: t.nama, latitude: String(t.latitude), longitude: String(t.longitude), radius: String(t.radius_m) })}
                onHapus={() => setKonfirmasi({ jenis: "hapus", titik: t })}
                onVerifikasi={() => setKonfirmasi({ jenis: "verifikasi", titik: t })}
              />
            ))}
          </ul>
        )}
      </Card>

      {dialogTitik && <DialogTitik key={`${dialogTitik.id ?? "baru"}-${dialogTitik.latitude}-${dialogTitik.longitude}`} lowonganId={l.id} awal={dialogTitik} onTutup={() => setDialogTitik(null)} />}
      {konfirmasi && (
        <ConfirmDialog
          terbuka
          onTutup={tutupKonfirmasi}
          judul={
            konfirmasi.jenis === "aksi" ? `${labelAksiLowongan(konfirmasi.aksi)}?` : konfirmasi.jenis === "verifikasi" ? `Verifikasi titik ${konfirmasi.titik.nama}?` : `Hapus titik ${konfirmasi.titik.nama}?`
          }
          deskripsi={
            konfirmasi.jenis === "aksi"
              ? `${l.judul} (${l.mitra}). Tindakan ini tercatat.`
              : konfirmasi.jenis === "verifikasi"
                ? "Pastikan koordinat dan radius titik sesuai lokasi tempat magang. Tindakan ini tercatat."
                : "Titik ini dihapus dari lowongan."
          }
          labelKonfirmasi={konfirmasi.jenis === "aksi" ? labelAksiLowongan(konfirmasi.aksi) : konfirmasi.jenis === "verifikasi" ? "Verifikasi" : "Hapus"}
          bahaya={konfirmasi.jenis === "hapus"}
          memproses={jalankan.isPending}
          onKonfirmasi={() => jalankan.mutate(konfirmasi)}
          galat={jalankan.isError ? pesanGalat(jalankan.error) : null}
        >
          {konfirmasi.jenis === "aksi" && konfirmasi.aksi === "kembalikan" && (
            <FormField label="Alasan pengembalian" petunjuk="Jelaskan apa yang harus diperbaiki PIC.">
              {(p) => <Textarea {...p} rows={3} value={alasan} onChange={(e) => setAlasan(e.target.value)} />}
            </FormField>
          )}
        </ConfirmDialog>
      )}
    </div>
  );
}
