import { useMutation, useQueryClient } from "@tanstack/react-query";
import { BriefcaseBusiness, Building2, Copy, UserPlus } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { klien } from "../../api/klien";
import { useAdalahBks, useDaftarMitra, useLihatPeringatanPks } from "../../api/mitra";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { useToast } from "../../components/ui/Toast";
import * as Dialog from "@radix-ui/react-dialog";
import { formatTanggal } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";
import { JENIS_MITRA, LencanaMitra } from "./lencana";
import { PksAkanBerakhir } from "./PksAkanBerakhir";

type Ringkasan = components["schemas"]["RingkasanMitra"];
type JenisMitra = components["schemas"]["JenisMitra"];

/** Kata sandi sementara hanya tampil sekali, tidak disimpan di server maupun di peramban. */
function DialogSandi({ email, sandi, onTutup }: { email: string; sandi: string; onTutup: () => void }) {
  const { tampilkan } = useToast();
  const salin = async () => {
    try {
      await navigator.clipboard.writeText(sandi);
      tampilkan({ judul: "Kata sandi disalin" });
    } catch {
      tampilkan({ jenis: "galat", judul: "Tidak dapat menyalin", pesan: "Salin kata sandi secara manual dari kotak di atas." });
    }
  };
  return (
    <Dialog.Root open onOpenChange={(buka) => !buka && onTutup()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-navy/50" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[calc(100%-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 rounded-kartu border border-border bg-card p-5 shadow-xl sm:p-6">
          <Dialog.Title className="font-judul text-lg font-bold text-text">Mitra diundang</Dialog.Title>
          <Dialog.Description className="mt-1.5 text-sm text-text-muted">
            Serahkan kata sandi sementara ini kepada PIC ({email}) lewat jalur yang aman. Kata sandi hanya tampil sekali ini dan tidak dapat dilihat lagi.
          </Dialog.Description>
          <p className="mt-4 select-all break-all rounded-lg border border-border bg-surface px-3 py-3 text-center font-mono text-lg font-bold tracking-wide" aria-label="Kata sandi sementara">
            {sandi}
          </p>
          <div className="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button varian="outline" onClick={() => void salin()}>
              <Copy className="size-4" aria-hidden="true" />
              Salin
            </Button>
            <Button onClick={onTutup}>Sudah saya catat</Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function DialogUndang({ onTutup, onSelesai }: { onTutup: () => void; onSelesai: (email: string, sandi: string) => void }) {
  const klienKueri = useQueryClient();
  const [nama, setNama] = useState("");
  const [jenis, setJenis] = useState<JenisMitra>("industri");
  const [picNama, setPicNama] = useState("");
  const [picEmail, setPicEmail] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();

  const kirim = useMutation({
    mutationFn: async () => pastikan(await klien.POST("/api/mitra", { body: { nama: nama.trim(), jenis, pic_nama: picNama.trim(), pic_email: picEmail.trim() } })),
    onSuccess: async (h) => {
      await klienKueri.invalidateQueries({ queryKey: ["mitra"] });
      onSelesai(picEmail.trim(), h.kata_sandi_sementara);
    },
  });

  return (
    <DialogForm
      judul="Undang mitra"
      deskripsi="Membuat mitra berstatus Diundang beserta akun untuk PIC-nya. PIC kemudian mengisi profil organisasinya sendiri."
      labelKirim="Undang mitra"
      onTutup={onTutup}
      onKirim={() => {
        if (!nama.trim() || !picNama.trim() || !picEmail.trim()) {
          setGalatLokal("Lengkapi nama mitra, nama PIC, dan email PIC.");
          return;
        }
        setGalatLokal(undefined);
        kirim.mutate();
      }}
      memproses={kirim.isPending}
      galat={galatLokal ?? (kirim.isError ? pesanGalat(kirim.error) : null)}
    >
      <FormField label="Nama mitra">{(p) => <Input {...p} value={nama} onChange={(e) => setNama(e.target.value)} maxLength={150} />}</FormField>
      <FormField label="Jenis mitra">
        {(p) => (
          <Select {...p} value={jenis} onChange={(e) => setJenis(e.target.value as JenisMitra)}>
            {Object.entries(JENIS_MITRA).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Nama PIC">{(p) => <Input {...p} value={picNama} onChange={(e) => setPicNama(e.target.value)} maxLength={150} />}</FormField>
      <FormField label="Email PIC" petunjuk="Dipakai untuk masuk dan menerima kode OTP.">
        {(p) => <Input {...p} type="email" value={picEmail} onChange={(e) => setPicEmail(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}

export function HalamanMitra() {
  const bks = useAdalahBks();
  const peringatan = useLihatPeringatanPks();
  const { tampilkan } = useToast();
  const [halaman, setHalaman] = useState(1);
  const [cari, setCari] = useState("");
  const [undang, setUndang] = useState(false);
  const [sandi, setSandi] = useState<{ email: string; sandi: string } | null>(null);
  const q = useDaftarMitra({ halaman, ukuran: 10, cari });

  const kolom: Kolom<Ringkasan>[] = [
    {
      id: "nama",
      judul: "Mitra",
      render: (m) => (
        <div>
          <Link to={`/modul/mitra/${m.id}`} className="font-semibold text-primary hover:underline">
            {m.nama}
          </Link>
          <p className="text-sm text-text-muted">{JENIS_MITRA[m.jenis] ?? m.jenis}</p>
          <LencanaMitra status={m.status} label={m.status_label} />
        </div>
      ),
    },
    {
      id: "pks",
      judul: "PKS berlaku sampai",
      sembunyikanDiHp: true,
      render: (m) => (m.pks_berlaku_sampai ? formatTanggal(`${m.pks_berlaku_sampai}T00:00:00+07:00`) : <span className="text-text-muted">Belum ada</span>),
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-extrabold text-navy">Mitra dan PKS</h1>
        <Link to="/modul/mitra/lowongan" className={kelasButton("outline")}>
          <BriefcaseBusiness className="size-4" aria-hidden="true" />
          Lowongan
        </Link>
      </div>
      {peringatan && <PksAkanBerakhir />}
      <Card aria-labelledby="judul-mitra">
        <CardHeader
          id="judul-mitra"
          judul="Daftar mitra"
          deskripsi="Satu sumber data mitra: diundang dan diverifikasi Biro Kerja Sama, profil diisi PIC mitra."
          aksi={
            bks && (
              <Button onClick={() => setUndang(true)}>
                <UserPlus className="size-4" aria-hidden="true" />
                Undang mitra
              </Button>
            )
          }
        />
        {q.isError ? (
          <p role="alert" className="px-4 py-6 text-sm font-medium text-danger sm:px-6">
            {pesanGalat(q.error)}
          </p>
        ) : (
          <Tabel
            keterangan="Daftar mitra"
            kolom={kolom}
            data={q.data?.mitra ?? []}
            kunci={(m) => m.id}
            memuat={q.isPending || q.isPlaceholderData}
            cari={{ nilai: cari, onUbah: (n) => { setCari(n); setHalaman(1); }, placeholder: "Cari nama mitra" }}
            halaman={{ nomor: halaman, ukuran: 10, total: q.data?.total ?? 0, onUbah: setHalaman }}
            kosong={
              <EmptyState
                ikon={Building2}
                judul="Belum ada mitra"
                deskripsi={bks ? "Undang mitra pertama: Anda membuat mitra dan akun PIC-nya, lalu PIC mengisi profil organisasi." : "Mitra muncul di sini setelah Biro Kerja Sama mengundangnya."}
                aksi={bks ? <Button onClick={() => setUndang(true)}>Undang mitra</Button> : undefined}
              />
            }
          />
        )}
      </Card>
      {undang && (
        <DialogUndang
          onTutup={() => setUndang(false)}
          onSelesai={(email, kataSandi) => {
            setUndang(false);
            setSandi({ email, sandi: kataSandi });
            tampilkan({ judul: "Mitra diundang" });
          }}
        />
      )}
      {sandi && <DialogSandi email={sandi.email} sandi={sandi.sandi} onTutup={() => setSandi(null)} />}
    </div>
  );
}
