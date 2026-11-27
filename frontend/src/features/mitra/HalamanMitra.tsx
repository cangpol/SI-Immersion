import { useMutation, useQueryClient } from "@tanstack/react-query";
import { BriefcaseBusiness, Building2, UserPlus, Users } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { klien } from "../../api/klien";
import { useMitraPic } from "../../api/lowongan";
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
import { formatTanggal } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";
import { DialogSandi } from "./DialogSandi";
import { JENIS_MITRA, LencanaMitra } from "./lencana";
import { PksAkanBerakhir } from "./PksAkanBerakhir";

type Ringkasan = components["schemas"]["RingkasanMitra"];
type JenisMitra = components["schemas"]["JenisMitra"];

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
  const pic = !!useMitraPic();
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
        <div className="flex flex-wrap gap-2">
          {pic && (
            <Link to="/modul/mitra/tim-mentor" className={kelasButton("outline")}>
              <Users className="size-4" aria-hidden="true" />
              Tim Mentor
            </Link>
          )}
          <Link to="/modul/mitra/lowongan" className={kelasButton("outline")}>
            <BriefcaseBusiness className="size-4" aria-hidden="true" />
            Lowongan
          </Link>
        </div>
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
      {sandi && (
        <DialogSandi
          judul="Mitra diundang"
          deskripsi={`Serahkan kata sandi sementara ini kepada PIC (${sandi.email}) lewat jalur yang aman. Kata sandi hanya tampil sekali ini dan tidak dapat dilihat lagi.`}
          sandi={sandi.sandi}
          onTutup={() => setSandi(null)}
        />
      )}
    </div>
  );
}
