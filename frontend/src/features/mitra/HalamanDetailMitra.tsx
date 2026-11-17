import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, FilePlus2 } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { klien } from "../../api/klien";
import { useMitra } from "../../api/mitra";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";
import { JENIS_MITRA, LencanaMitra, LencanaPks, labelAksiMitra } from "./lencana";

type Detail = components["schemas"]["DetailMitra"];
type Pks = components["schemas"]["PksDto"];

const KEMBALI = (
  <Link to="/modul/mitra" className={kelasButton("ghost", "-ml-3 w-fit")}>
    <ArrowLeft className="size-4" aria-hidden="true" />
    Kembali ke Mitra
  </Link>
);

function tanggalWib(ymd: string): string {
  return formatTanggal(`${ymd}T00:00:00+07:00`);
}

// ------------------------------------------------------------------ profil (PIC)

function FormProfil({ mitra }: { mitra: Detail }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [alamat, setAlamat] = useState(mitra.alamat ?? "");
  const [kontakNama, setKontakNama] = useState(mitra.kontak_nama ?? "");
  const [kontakEmail, setKontakEmail] = useState(mitra.kontak_email ?? "");
  const [telepon, setTelepon] = useState(mitra.kontak_telepon ?? "");
  const [galatLokal, setGalatLokal] = useState<string>();

  const simpan = useMutation({
    mutationFn: async () =>
      pastikan(
        await klien.PUT("/api/mitra/{id}/profil", {
          params: { path: { id: mitra.id } },
          body: { alamat: alamat.trim(), kontak_nama: kontakNama.trim(), kontak_email: kontakEmail.trim(), kontak_telepon: telepon.trim() || null },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["mitra"] });
      tampilkan({ judul: "Profil disimpan" });
    },
  });

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (!alamat.trim() || !kontakNama.trim() || !kontakEmail.trim()) {
          setGalatLokal("Lengkapi alamat, nama kontak, dan email kontak.");
          return;
        }
        setGalatLokal(undefined);
        simpan.mutate();
      }}
    >
      <FormField label="Alamat">{(p) => <Textarea {...p} rows={3} value={alamat} onChange={(e) => setAlamat(e.target.value)} />}</FormField>
      <div className="grid gap-4 sm:grid-cols-3">
        <FormField label="Nama kontak">{(p) => <Input {...p} value={kontakNama} onChange={(e) => setKontakNama(e.target.value)} />}</FormField>
        <FormField label="Email kontak">{(p) => <Input {...p} type="email" value={kontakEmail} onChange={(e) => setKontakEmail(e.target.value)} />}</FormField>
        <FormField label="Telepon">{(p) => <Input {...p} inputMode="tel" value={telepon} onChange={(e) => setTelepon(e.target.value)} />}</FormField>
      </div>
      {(galatLokal || simpan.isError) && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {galatLokal ?? pesanGalat(simpan.error)}
        </p>
      )}
      <div>
        <Button type="submit" memproses={simpan.isPending}>
          Simpan profil
        </Button>
      </div>
    </form>
  );
}

// ------------------------------------------------------------------ PKS

function DialogPks({ mitraId, perpanjangDari, onTutup }: { mitraId: string; perpanjangDari?: Pks; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [nomor, setNomor] = useState("");
  const [lingkup, setLingkup] = useState(perpanjangDari?.ruang_lingkup ?? "");
  const [mulai, setMulai] = useState("");
  const [berakhir, setBerakhir] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();

  const simpan = useMutation({
    mutationFn: async () => {
      const body = { nomor: nomor.trim(), ruang_lingkup: lingkup.trim() || null, tanggal_mulai: mulai, tanggal_berakhir: berakhir };
      return perpanjangDari
        ? pastikan(await klien.POST("/api/pks/{id}/perpanjang", { params: { path: { id: perpanjangDari.id } }, body }))
        : pastikan(await klien.POST("/api/mitra/{id}/pks", { params: { path: { id: mitraId } }, body }));
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["mitra"] });
      tampilkan({ judul: perpanjangDari ? "Perpanjangan dibuat" : "PKS dibuat", pesan: "Status Draf. Lanjutkan dengan menandatangani lalu memberlakukannya." });
      onTutup();
    },
  });

  return (
    <DialogForm
      judul={perpanjangDari ? `Perpanjang PKS ${perpanjangDari.nomor}` : "PKS baru"}
      deskripsi={perpanjangDari ? "Perpanjangan adalah PKS baru versi berikutnya yang melewati alur yang sama." : "PKS dimulai sebagai Draf."}
      labelKirim="Simpan"
      onTutup={onTutup}
      onKirim={() => {
        if (!nomor.trim() || !mulai || !berakhir) {
          setGalatLokal("Lengkapi nomor PKS, tanggal mulai, dan tanggal berakhir.");
          return;
        }
        setGalatLokal(undefined);
        simpan.mutate();
      }}
      memproses={simpan.isPending}
      galat={galatLokal ?? (simpan.isError ? pesanGalat(simpan.error) : null)}
    >
      <FormField label="Nomor PKS" petunjuk="Sesuai nomor pada dokumen.">
        {(p) => <Input {...p} value={nomor} onChange={(e) => setNomor(e.target.value)} maxLength={100} />}
      </FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Tanggal mulai">{(p) => <Input {...p} type="date" value={mulai} onChange={(e) => setMulai(e.target.value)} />}</FormField>
        <FormField label="Tanggal berakhir">{(p) => <Input {...p} type="date" value={berakhir} onChange={(e) => setBerakhir(e.target.value)} />}</FormField>
      </div>
      <FormField label="Ruang lingkup (opsional)">{(p) => <Textarea {...p} rows={3} value={lingkup} onChange={(e) => setLingkup(e.target.value)} />}</FormField>
    </DialogForm>
  );
}

function BarisPks({ pks, onAksi, onPerpanjang }: { pks: Pks; onAksi: (a: "tandatangani" | "berlakukan") => void; onPerpanjang: () => void }) {
  const aksi = pks.aksi_tersedia;
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
      <div className="min-w-0">
        <p className="font-semibold text-text">
          {pks.nomor} <span className="font-normal text-text-muted">· versi {pks.versi}</span>
        </p>
        <p className="text-sm text-text-muted">
          {tanggalWib(pks.tanggal_mulai)} sampai {tanggalWib(pks.tanggal_berakhir)}
          {pks.sisa_hari != null && pks.sisa_hari <= 90 && ` · ${pks.sisa_hari === 0 ? "berakhir hari ini" : `${pks.sisa_hari} hari lagi`}`}
        </p>
        <div className="mt-1.5">
          <LencanaPks status={pks.status} label={pks.status_label} />
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        {aksi.includes("tandatangani") && (
          <Button varian="outline" onClick={() => onAksi("tandatangani")} aria-label={`Tandatangani PKS ${pks.nomor}`}>
            Tandatangani
          </Button>
        )}
        {aksi.includes("berlakukan") && (
          <Button varian="outline" onClick={() => onAksi("berlakukan")} aria-label={`Berlakukan PKS ${pks.nomor}`}>
            Berlakukan
          </Button>
        )}
        {aksi.includes("perpanjang") && (
          <Button varian="outline" onClick={onPerpanjang} aria-label={`Perpanjang PKS ${pks.nomor}`}>
            Perpanjang
          </Button>
        )}
      </div>
    </li>
  );
}

// ------------------------------------------------------------------ halaman

export function HalamanDetailMitra() {
  const { id = "" } = useParams();
  const q = useMitra(id);
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [dialogPks, setDialogPks] = useState<{ perpanjang?: Pks } | null>(null);
  const [konfirmasi, setKonfirmasi] = useState<{ jenis: "mitra" | "pks"; aksi: string; pks?: Pks } | null>(null);

  const jalankan = useMutation({
    mutationFn: async (k: { jenis: "mitra" | "pks"; aksi: string; pks?: Pks }) => {
      if (k.jenis === "mitra") {
        return pastikan(await klien.POST("/api/mitra/{id}/aksi", { params: { path: { id } }, body: { aksi: k.aksi as "verifikasi" | "aktifkan" } }));
      }
      return pastikan(await klien.POST("/api/pks/{id}/aksi", { params: { path: { id: k.pks!.id } }, body: { aksi: k.aksi as "tandatangani" | "berlakukan" } }));
    },
    onSuccess: async (_, k) => {
      await klienKueri.invalidateQueries({ queryKey: ["mitra"] });
      tampilkan({ judul: `${labelAksiMitra(k.aksi)} berhasil` });
      setKonfirmasi(null);
    },
  });

  if (q.isPending) {
    return (
      <p role="status" className="text-sm text-text-muted">
        Memuat mitra…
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
  const m = q.data;
  const bisaIsiProfil = m.aksi_tersedia.includes("isi_profil") || (m.status === "mengisi_profil" && m.aksi_tersedia.includes("isi_profil"));
  const aksiMitra = m.aksi_tersedia.filter((a) => a === "verifikasi" || a === "aktifkan");
  const bks = m.pks.some((p) => p.aksi_tersedia.length > 0) || aksiMitra.length > 0;

  return (
    <div className="flex flex-col gap-6">
      {KEMBALI}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">{m.nama}</h1>
          <p className="mt-1 text-sm text-text-muted">{JENIS_MITRA[m.jenis] ?? m.jenis}</p>
          <div className="mt-2">
            <LencanaMitra status={m.status} label={m.status_label} />
          </div>
        </div>
        {aksiMitra.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {aksiMitra.map((a) => (
              <Button key={a} onClick={() => setKonfirmasi({ jenis: "mitra", aksi: a })}>
                {labelAksiMitra(a)}
              </Button>
            ))}
          </div>
        )}
      </div>

      <Card aria-labelledby="judul-profil">
        <CardHeader id="judul-profil" judul="Profil organisasi" deskripsi={bisaIsiProfil ? "Diisi oleh PIC mitra sendiri; Biro Kerja Sama memverifikasinya." : undefined} />
        <CardBody>
          {bisaIsiProfil ? (
            <FormProfil mitra={m} />
          ) : (
            <dl className="grid gap-3 text-[15px] sm:grid-cols-2">
              <div>
                <dt className="text-sm text-text-muted">Alamat</dt>
                <dd>{m.alamat || <span className="text-text-muted">Belum diisi PIC</span>}</dd>
              </div>
              <div>
                <dt className="text-sm text-text-muted">Kontak</dt>
                <dd>
                  {m.kontak_nama || <span className="text-text-muted">Belum diisi PIC</span>}
                  {m.kontak_email && <span className="block text-sm text-text-muted">{m.kontak_email}</span>}
                  {m.kontak_telepon && <span className="block text-sm text-text-muted">{m.kontak_telepon}</span>}
                </dd>
              </div>
            </dl>
          )}
        </CardBody>
      </Card>

      <Card aria-labelledby="judul-pks">
        <CardHeader
          id="judul-pks"
          judul="PKS / MoU"
          deskripsi="Lowongan hanya dapat dibuat dan dipublikasikan bila mitra punya PKS yang berlaku."
          aksi={
            bks && (
              <Button varian="outline" onClick={() => setDialogPks({})}>
                <FilePlus2 className="size-4" aria-hidden="true" />
                PKS baru
              </Button>
            )
          }
        />
        {m.pks.length === 0 ? (
          <EmptyState
            ikon={FilePlus2}
            judul="Belum ada PKS"
            deskripsi={bks ? "Buat PKS (Draf), tandatangani, lalu berlakukan agar mitra dapat diaktifkan dan membuka lowongan." : "PKS dibuat Biro Kerja Sama. Hubungi Biro Kerja Sama bila PKS organisasi Anda belum tercatat."}
            aksi={bks ? <Button onClick={() => setDialogPks({})}>PKS baru</Button> : undefined}
          />
        ) : (
          <ul className="divide-y divide-border">
            {m.pks.map((p) => (
              <BarisPks key={p.id} pks={p} onAksi={(a) => setKonfirmasi({ jenis: "pks", aksi: a, pks: p })} onPerpanjang={() => setDialogPks({ perpanjang: p })} />
            ))}
          </ul>
        )}
      </Card>

      {dialogPks && <DialogPks mitraId={m.id} perpanjangDari={dialogPks.perpanjang} onTutup={() => setDialogPks(null)} />}
      {konfirmasi && (
        <ConfirmDialog
          terbuka
          onTutup={() => {
            jalankan.reset();
            setKonfirmasi(null);
          }}
          judul={`${labelAksiMitra(konfirmasi.aksi)}?`}
          deskripsi={konfirmasi.pks ? `PKS ${konfirmasi.pks.nomor} milik ${m.nama}. Tindakan ini tercatat.` : `${m.nama}. Tindakan ini tercatat.`}
          labelKonfirmasi={labelAksiMitra(konfirmasi.aksi)}
          memproses={jalankan.isPending}
          onKonfirmasi={() => jalankan.mutate(konfirmasi)}
          galat={jalankan.isError ? pesanGalat(jalankan.error) : null}
        />
      )}
    </div>
  );
}
