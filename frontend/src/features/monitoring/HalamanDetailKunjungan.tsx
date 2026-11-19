import { ArrowLeft, Paperclip } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { useAksiKunjungan, useKunjungan, useUnduhLampiran, useUnggahLampiran, type KunjunganDto } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaKunjungan } from "./lencana";

function DialogSelesai({ id, onTutup }: { id: string; onTutup: () => void }) {
  const aksi = useAksiKunjungan(id);
  const { tampilkan } = useToast();
  const [ringkasan, setRingkasan] = useState("");
  const [temuan, setTemuan] = useState("");
  const [galat, setGalat] = useState<string>();
  return (
    <DialogForm
      judul="Isi berita acara"
      deskripsi="Berita acara tidak dapat diubah setelah disimpan. Hanya pengelola, petugas, Dosen Pembimbing, dan Kaprodi yang dapat membacanya."
      labelKirim="Simpan dan selesaikan"
      onTutup={onTutup}
      onKirim={() => {
        if (!ringkasan.trim()) return setGalat("Tulis ringkasan hasil kunjungan.");
        setGalat(undefined);
        aksi.mutate(
          { aksi: "selesaikan", ringkasan: ringkasan.trim(), temuan: temuan.trim() || undefined },
          {
            onSuccess: () => {
              tampilkan({ judul: "Kunjungan selesai", pesan: "Berita acara tersimpan." });
              onTutup();
            },
          },
        );
      }}
      memproses={aksi.isPending}
      galat={galat ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
    >
      <FormField label="Ringkasan hasil kunjungan">{(p) => <Textarea {...p} rows={5} maxLength={3000} value={ringkasan} onChange={(e) => setRingkasan(e.target.value)} />}</FormField>
      <FormField label="Temuan yang perlu ditindaklanjuti (opsional)">{(p) => <Textarea {...p} rows={3} maxLength={3000} value={temuan} onChange={(e) => setTemuan(e.target.value)} />}</FormField>
    </DialogForm>
  );
}

function DialogBatal({ id, onTutup }: { id: string; onTutup: () => void }) {
  const aksi = useAksiKunjungan(id);
  const { tampilkan } = useToast();
  const [alasan, setAlasan] = useState("");
  const [galat, setGalat] = useState<string>();
  return (
    <DialogForm
      judul="Batalkan kunjungan"
      deskripsi="Pihak yang diberi tahu jadwalnya akan menerima pembatalan. Untuk mengubah jadwal, batalkan lalu buat kunjungan baru."
      labelKirim="Batalkan kunjungan"
      onTutup={onTutup}
      onKirim={() => {
        if (!alasan.trim()) return setGalat("Tulis alasan pembatalan.");
        setGalat(undefined);
        aksi.mutate(
          { aksi: "batalkan", alasan: alasan.trim() },
          {
            onSuccess: () => {
              tampilkan({ judul: "Kunjungan dibatalkan", pesan: "Pihak terkait diberi tahu." });
              onTutup();
            },
          },
        );
      }}
      memproses={aksi.isPending}
      galat={galat ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
    >
      <FormField label="Alasan pembatalan">{(p) => <Textarea {...p} rows={3} maxLength={500} value={alasan} onChange={(e) => setAlasan(e.target.value)} />}</FormField>
    </DialogForm>
  );
}

function LampiranBeritaAcara({ k }: { k: KunjunganDto }) {
  const unggah = useUnggahLampiran(k.id);
  const unduh = useUnduhLampiran();
  const { tampilkan } = useToast();
  const [kunciInput, setKunciInput] = useState(0);
  const pilih = (berkas: File | undefined) => {
    if (!berkas) return;
    unggah.mutate(berkas, { onSuccess: () => tampilkan({ judul: "Lampiran tersimpan", pesan: "Lampiran lama, bila ada, diganti." }) });
    setKunciInput((n) => n + 1);
  };
  return (
    <div className="flex flex-col gap-2">
      {k.nama_lampiran ? (
        <div className="flex flex-wrap items-center gap-2">
          <Paperclip className="size-4 text-text-muted" aria-hidden="true" />
          <span className="text-sm text-text">{k.nama_lampiran}</span>
          {k.boleh_lihat_berita_acara && (
            <Button
              varian="outline"
              memproses={unduh.isPending}
              onClick={() => unduh.mutate(k.id, { onSuccess: (t) => window.open(t.url, "_blank", "noopener") })}
            >
              Unduh lampiran
            </Button>
          )}
        </div>
      ) : (
        <p className="text-sm text-text-muted">Belum ada lampiran berita acara.</p>
      )}
      {unduh.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(unduh.error)}
        </p>
      )}
      {k.boleh_unggah_lampiran && (
        <FormField label={k.nama_lampiran ? "Ganti lampiran" : "Unggah lampiran (opsional)"} petunjuk="PDF, PNG, atau JPEG, maksimal 5 MB. Dapat diganti selama kunjungan belum diselesaikan.">
          {(p) => <Input {...p} key={kunciInput} type="file" accept="application/pdf,image/png,image/jpeg" disabled={unggah.isPending} onChange={(e) => pilih(e.target.files?.[0])} />}
        </FormField>
      )}
      {unggah.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(unggah.error)}
        </p>
      )}
    </div>
  );
}

/** Detail kunjungan: berita acara dan lampiran bagi yang berwenang, aksi selesaikan (petugas) atau batalkan (Staf Biro). */
export function HalamanDetailKunjungan() {
  const { id = "" } = useParams();
  const kunjungan = useKunjungan(id);
  const [dialog, setDialog] = useState<"selesai" | "batal" | null>(null);

  return (
    <div>
      <Link to="/modul/monitoring/kunjungan" className={kelasButton("ghost", "-ml-3 mb-2")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Semua kunjungan
      </Link>
      {kunjungan.isPending ? (
        <p className="text-sm text-text-muted">Memuat kunjungan…</p>
      ) : kunjungan.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(kunjungan.error)}
        </p>
      ) : (
        (() => {
          const k = kunjungan.data;
          const bisaSelesai = k.aksi_tersedia.includes("selesaikan");
          const bisaBatal = k.aksi_tersedia.includes("batalkan");
          return (
            <div className="flex flex-col gap-4">
              <Card>
                <CardHeader
                  judul={`Kunjungan ${formatTanggal(k.tanggal)}`}
                  deskripsi={k.mahasiswa ? `Mahasiswa ${k.mahasiswa} (${k.nim})${k.mitra ? ` di ${k.mitra}` : ""}` : `Mitra ${k.mitra ?? ""}`}
                  aksi={<LencanaKunjungan status={k.status} />}
                />
                <CardBody className="flex flex-col gap-3 text-sm">
                  <p className="text-text">{k.tujuan}</p>
                  <p className="text-text-muted">Petugas: {k.petugas.nama}</p>
                  {k.alasan_batal && <p className="text-text">Dibatalkan: {k.alasan_batal}</p>}
                  {k.selesai_pada && <p className="text-text-muted">Diselesaikan {formatTanggalJam(k.selesai_pada)}</p>}
                </CardBody>
              </Card>

              <Card>
                <CardHeader judul="Berita acara" />
                <CardBody className="flex flex-col gap-4 text-sm">
                  {k.boleh_lihat_berita_acara ? (
                    <>
                      {k.ringkasan ? (
                        <div>
                          <h3 className="font-semibold text-text-muted">Ringkasan</h3>
                          <p className="whitespace-pre-line text-text">{k.ringkasan}</p>
                        </div>
                      ) : (
                        <p className="text-text-muted">Berita acara diisi petugas setelah kunjungan dilakukan.</p>
                      )}
                      {k.temuan && (
                        <div>
                          <h3 className="font-semibold text-text-muted">Temuan</h3>
                          <p className="whitespace-pre-line text-text">{k.temuan}</p>
                        </div>
                      )}
                      <LampiranBeritaAcara k={k} />
                    </>
                  ) : (
                    <p className="text-text-muted">Anda hanya dapat melihat jadwal kunjungan ini. Isi berita acara hanya untuk pengelola, petugas, Dosen Pembimbing, dan Kaprodi.</p>
                  )}
                </CardBody>
              </Card>

              {(bisaSelesai || bisaBatal) && (
                <Card>
                  <CardHeader judul="Aksi" />
                  <CardBody className="flex flex-col gap-2 sm:flex-row">
                    {bisaSelesai && <Button onClick={() => setDialog("selesai")}>Isi berita acara</Button>}
                    {bisaBatal && (
                      <Button varian="outline" onClick={() => setDialog("batal")}>
                        Batalkan kunjungan
                      </Button>
                    )}
                  </CardBody>
                </Card>
              )}
              {dialog === "selesai" && <DialogSelesai id={k.id} onTutup={() => setDialog(null)} />}
              {dialog === "batal" && <DialogBatal id={k.id} onTutup={() => setDialog(null)} />}
            </div>
          );
        })()
      )}
    </div>
  );
}
