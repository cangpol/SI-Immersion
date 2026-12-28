import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, BriefcaseBusiness, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { klien } from "../../api/klien";
import { useDaftarLowongan, useMitraPic, useProgramUntukLowongan } from "../../api/lowongan";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { pastikan, pesanGalat } from "../../lib/galat";
import type { SlotJadwal } from "../../api/presensi";
import { FieldUangSaku, uangSakuDariTeks } from "./FieldUangSaku";
import { JadwalKerja } from "./JadwalKerja";
import { LencanaLowongan } from "./lencana";

type Ringkasan = components["schemas"]["RingkasanLowongan"];

const UKURAN = 20;
const STATUS = [
  ["", "Semua status"],
  ["draf", "Draf"],
  ["diajukan", "Diajukan"],
  ["dipublikasikan", "Dipublikasikan"],
  ["penuh", "Penuh"],
  ["ditutup", "Ditutup"],
] as const;

function DialogBaru({ mitraId, onTutup }: { mitraId: string; onTutup: () => void }) {
  const navigasi = useNavigate();
  const klienKueri = useQueryClient();
  const program = useProgramUntukLowongan(true);
  const [programId, setProgramId] = useState("");
  const [judul, setJudul] = useState("");
  const [deskripsi, setDeskripsi] = useState("");
  const [kompetensi, setKompetensi] = useState("");
  const [kuota, setKuota] = useState("1");
  const [lokasi, setLokasi] = useState("");
  const [uangSaku, setUangSaku] = useState("");
  const [jadwal, setJadwal] = useState<SlotJadwal[]>([]);
  const [galatLokal, setGalatLokal] = useState<string>();

  const kirim = useMutation({
    mutationFn: async () =>
      pastikan(
        await klien.POST("/api/mitra/{id}/lowongan", {
          params: { path: { id: mitraId } },
          body: {
            program_id: programId || program.data?.[0]?.id || "",
            judul: judul.trim(),
            deskripsi: deskripsi.trim() || null,
            kompetensi: kompetensi.trim() || null,
            kuota: Number(kuota),
            lokasi: lokasi.trim() || null,
            jadwal_kerja: jadwal.length ? jadwal : null,
            uang_saku: uangSakuDariTeks(uangSaku),
          },
        }),
      ),
    onSuccess: async (l) => {
      await klienKueri.invalidateQueries({ queryKey: ["lowongan"] });
      onTutup();
      void navigasi(`/modul/mitra/lowongan/${l.id}`);
    },
  });

  return (
    <DialogForm
      judul="Lowongan baru"
      deskripsi="Lowongan dimulai sebagai Draf. Tandai titik absen di peta, lalu ajukan ke Biro Immersion."
      labelKirim="Buat lowongan"
      onTutup={onTutup}
      onKirim={() => {
        const n = Number(kuota);
        if (!judul.trim()) return setGalatLokal("Isi judul lowongan.");
        if (!Number.isInteger(n) || n < 1) return setGalatLokal("Kuota harus bilangan bulat minimal 1.");
        if (!programId && !program.data?.length) return setGalatLokal("Belum ada program yang menerima lowongan. Hubungi Biro Immersion.");
        setGalatLokal(undefined);
        kirim.mutate();
      }}
      memproses={kirim.isPending}
      galat={galatLokal ?? (kirim.isError ? pesanGalat(kirim.error) : null)}
    >
      <FormField label="Program" petunjuk="Skema dan periode tempat mahasiswa akan ditempatkan.">
        {(p) => (
          <Select {...p} value={programId} onChange={(e) => setProgramId(e.target.value)}>
            {(program.data ?? []).map((x) => (
              <option key={x.id} value={x.id}>
                {x.skema} · {x.periode}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Judul lowongan">{(p) => <Input {...p} value={judul} onChange={(e) => setJudul(e.target.value)} maxLength={150} />}</FormField>
      <FormField label="Deskripsi pekerjaan atau proyek">{(p) => <Textarea {...p} rows={4} value={deskripsi} onChange={(e) => setDeskripsi(e.target.value)} />}</FormField>
      <FormField label="Kompetensi yang dibutuhkan (opsional)">{(p) => <Textarea {...p} rows={2} value={kompetensi} onChange={(e) => setKompetensi(e.target.value)} />}</FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Kuota">{(p) => <Input {...p} type="number" inputMode="numeric" min={1} value={kuota} onChange={(e) => setKuota(e.target.value)} />}</FormField>
        <FormField label="Lokasi (opsional)">{(p) => <Input {...p} value={lokasi} onChange={(e) => setLokasi(e.target.value)} />}</FormField>
      </div>
      <FieldUangSaku nilai={uangSaku} onUbah={setUangSaku} />
      <JadwalKerja nilai={jadwal} onUbah={setJadwal} />
    </DialogForm>
  );
}

function BarisLowongan({ l }: { l: Ringkasan }) {
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
      <div className="min-w-0">
        <Link to={`/modul/mitra/lowongan/${l.id}`} className="font-semibold text-primary hover:underline">
          {l.judul}
        </Link>
        <p className="text-sm text-text-muted">
          {l.mitra} · {l.skema} · {l.periode} · kuota {l.kuota}
        </p>
        <p className="text-sm text-text-muted">
          Titik absen: {l.titik_terverifikasi} dari {l.jumlah_titik} terverifikasi
        </p>
      </div>
      <LencanaLowongan status={l.status} label={l.status_label} />
    </li>
  );
}

export function HalamanLowongan() {
  const [halaman, setHalaman] = useState(1);
  const [status, setStatus] = useState("");
  const [dialog, setDialog] = useState(false);
  const mitraPic = useMitraPic();
  const q = useDaftarLowongan({ halaman, ukuran: UKURAN, status });
  const jumlahHalaman = q.data ? Math.max(1, Math.ceil(q.data.total / UKURAN)) : 1;

  return (
    <div className="flex flex-col gap-6">
      <Link to="/modul/mitra" className={kelasButton("ghost", "-ml-3 w-fit")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Kembali ke Mitra
      </Link>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <h1 className="text-2xl font-extrabold text-navy">Lowongan</h1>
        {mitraPic && (
          <Button onClick={() => setDialog(true)}>
            <Plus className="size-4" aria-hidden="true" />
            Lowongan baru
          </Button>
        )}
      </div>

      <Card aria-labelledby="judul-daftar-lowongan">
        <CardHeader
          id="judul-daftar-lowongan"
          judul="Daftar lowongan"
          deskripsi="Lowongan hanya dapat dibuat dan dipublikasikan bila mitra punya PKS yang berlaku."
          aksi={
            <div className="w-full sm:w-52">
              <label htmlFor="filter-status-lowongan" className="sr-only">
                Filter status
              </label>
              <Select
                id="filter-status-lowongan"
                value={status}
                onChange={(e) => {
                  setStatus(e.target.value);
                  setHalaman(1);
                }}
              >
                {STATUS.map(([nilai, label]) => (
                  <option key={nilai} value={nilai}>
                    {label}
                  </option>
                ))}
              </Select>
            </div>
          }
        />
        {q.isPending ? (
          <p role="status" className="px-6 py-6 text-sm text-text-muted">
            Memuat lowongan…
          </p>
        ) : q.isError ? (
          <p role="alert" className="px-6 py-6 font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
        ) : q.data.lowongan.length === 0 ? (
          <EmptyState
            ikon={BriefcaseBusiness}
            judul={status ? "Tidak ada lowongan dengan status ini" : "Belum ada lowongan"}
            deskripsi={
              mitraPic
                ? "Buat lowongan pertama, tandai titik absennya di peta, lalu ajukan ke Biro Immersion."
                : "Lowongan disusun oleh PIC mitra. Anda akan melihatnya di sini setelah diajukan."
            }
            aksi={mitraPic && !status ? <Button onClick={() => setDialog(true)}>Lowongan baru</Button> : undefined}
          />
        ) : (
          <>
            <ul className="divide-y divide-border">
              {q.data.lowongan.map((l) => (
                <BarisLowongan key={l.id} l={l} />
              ))}
            </ul>
            {jumlahHalaman > 1 && (
              <nav aria-label="Halaman daftar lowongan" className="flex items-center justify-between gap-3 border-t border-border px-4 py-3 sm:px-6">
                <Button varian="outline" disabled={halaman <= 1} onClick={() => setHalaman(halaman - 1)}>
                  Sebelumnya
                </Button>
                <span className="text-sm text-text-muted">
                  Halaman {halaman} dari {jumlahHalaman}
                </span>
                <Button varian="outline" disabled={halaman >= jumlahHalaman} onClick={() => setHalaman(halaman + 1)}>
                  Berikutnya
                </Button>
              </nav>
            )}
          </>
        )}
      </Card>

      {dialog && mitraPic && <DialogBaru mitraId={mitraPic} onTutup={() => setDialog(false)} />}
    </div>
  );
}
