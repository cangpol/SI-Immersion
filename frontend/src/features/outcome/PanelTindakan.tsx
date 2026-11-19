import { Ban, CheckCircle2, CircleDot, ClipboardList, Clock, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { useAksiTindakan, useTindakan, type TindakanDto } from "../../api/outcome";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Lencana, type Nada } from "../../components/ui/Lencana";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

const STATUS: Record<string, { label: string; nada: Nada; ikon: typeof CircleDot }> = {
  terbuka: { label: "Terbuka", nada: "info", ikon: CircleDot },
  dikerjakan: { label: "Dikerjakan", nada: "peringatan", ikon: Clock },
  selesai: { label: "Selesai", nada: "sukses", ikon: CheckCircle2 },
  ditolak: { label: "Ditolak", nada: "netral", ikon: Ban },
};
const SASARAN: Record<string, string> = { m1: "M1 Kurikulum dan Kebijakan", m2: "M2 Desain Program dan Aturan Skema" };
const STANDAR_LABEL = (s?: string | null) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : "");

const tanggal = (iso: string) => new Date(`${iso}T00:00:00`).toLocaleDateString("id-ID", { day: "numeric", month: "short", year: "numeric" });

function KartuTindakan({ t }: { t: TindakanDto }) {
  const aksi = useAksiTindakan(t.id);
  const { tampilkan } = useToast();
  const [dialog, setDialog] = useState<"selesaikan" | "tolak">();
  const [catatan, setCatatan] = useState("");
  const [galat, setGalat] = useState<string>();
  const s = STATUS[t.status] ?? STATUS.terbuka!;
  const utama = t.aksi_tersedia.find((a) => a === "mulai" || a === "selesaikan");
  const bisaTolak = t.aksi_tersedia.includes("tolak");

  const tutup = () => {
    setDialog(undefined);
    setCatatan("");
    setGalat(undefined);
    aksi.reset();
  };
  const kirim = () => {
    if (!dialog) return;
    if (!catatan.trim()) return setGalat(dialog === "selesaikan" ? "Tulis hasil yang dicapai, mis. dokumen atau keputusan yang dihasilkan." : "Tulis alasan penolakan agar pembuat tindakan memahaminya.");
    setGalat(undefined);
    aksi.mutate({ aksi: dialog, catatan: catatan.trim() }, { onSuccess: () => { tampilkan({ judul: dialog === "selesaikan" ? "Tindakan diselesaikan" : "Tindakan ditolak", pesan: "Perubahan tercatat di riwayat." }); tutup(); } });
  };

  return (
    <li className="rounded-lg border border-border p-3">
      <div className="flex flex-wrap items-center gap-2">
        <Lencana ikon={s.ikon} nada={s.nada}>
          {s.label}
        </Lencana>
        {t.terlambat && (
          <Lencana ikon={TriangleAlert} nada="bahaya">
            Lewat tenggat
          </Lencana>
        )}
        <span className="text-sm text-text-muted">{SASARAN[t.sasaran]}{t.prodi ? ` · ${t.prodi}` : ""}</span>
      </div>
      <p className="mt-2 whitespace-pre-wrap text-[15px] text-text">{t.temuan}</p>
      <p className="mt-1 text-sm text-text-muted">
        {t.sumber === "ppepp" ? `PPEPP, standar ${STANDAR_LABEL(t.standar)}` : `Survei: ${t.instrumen ?? ""}`} · Periode {t.periode} · Tenggat {tanggal(t.tenggat)} · Berlaku untuk {t.periode_sasaran ? `periode ${t.periode_sasaran}` : "periode berikutnya (belum dijadwalkan)"}
      </p>
      {t.hasil && (
        <p className="mt-2 rounded-lg bg-surface px-3 py-2 text-sm text-text">
          <span className="font-semibold">{t.status === "ditolak" ? "Alasan ditolak: " : "Hasil: "}</span>
          {t.hasil}
        </p>
      )}
      {aksi.isError && !dialog && (
        <p role="alert" className="mt-2 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(aksi.error)}
        </p>
      )}
      {(utama || bisaTolak) && (
        <div className="mt-3 flex flex-col gap-2 sm:flex-row">
          {utama === "mulai" && (
            <Button memproses={aksi.isPending} onClick={() => aksi.mutate({ aksi: "mulai" })}>
              Mulai kerjakan
            </Button>
          )}
          {utama === "selesaikan" && <Button onClick={() => setDialog("selesaikan")}>Selesaikan</Button>}
          {bisaTolak && (
            <Button varian="outline" onClick={() => setDialog("tolak")}>
              Tolak
            </Button>
          )}
        </div>
      )}
      <ConfirmDialog
        terbuka={!!dialog}
        onTutup={tutup}
        judul={dialog === "selesaikan" ? "Selesaikan tindakan" : "Tolak tindakan"}
        deskripsi={dialog === "selesaikan" ? "Catat hasil yang dicapai. Setelah selesai, tindakan tidak dapat diubah." : "Jelaskan mengapa tindakan ini tidak dikerjakan. Penolakan tidak dapat dibatalkan."}
        labelKonfirmasi={dialog === "selesaikan" ? "Selesaikan" : "Tolak tindakan"}
        bahaya={dialog === "tolak"}
        memproses={aksi.isPending}
        galat={galat ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
        onKonfirmasi={kirim}
      >
        <FormField label={dialog === "selesaikan" ? "Hasil" : "Alasan"}>{(p) => <Textarea {...p} rows={3} maxLength={2000} value={catatan} onChange={(e) => setCatatan(e.target.value)} />}</FormField>
      </ConfirmDialog>
    </li>
  );
}

/**
 * Daftar tindakan perbaikan. Tombol hanya muncul dari `aksi_tersedia` (server menghitung dari peran, cakupan, dan status);
 * Kaprodi hanya melihat tindakan M1 prodinya.
 */
export function PanelTindakan() {
  const [hanyaSaya, setHanyaSaya] = useState(false);
  const tindakan = useTindakan(undefined, true);
  const daftar = (tindakan.data ?? []).filter((t) => !hanyaSaya || t.aksi_tersedia.length > 0);
  const menunggu = (tindakan.data ?? []).filter((t) => t.aksi_tersedia.length > 0).length;
  return (
    <Card aria-labelledby="judul-tindakan">
      <CardHeader id="judul-tindakan" judul="Tindakan perbaikan" deskripsi="Temuan dari PPEPP dan survei yang harus diperbaiki di M1 atau M2 periode berikutnya." />
      <CardBody className="flex flex-col gap-4">
        {tindakan.isPending ? (
          <p className="text-sm text-text-muted">Memuat tindakan…</p>
        ) : tindakan.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(tindakan.error)}
          </p>
        ) : tindakan.data.length === 0 ? (
          <EmptyState ikon={ClipboardList} judul="Belum ada tindakan perbaikan" deskripsi="Tindakan dibuat dari evaluasi PPEPP yang sudah ditetapkan (oleh LPM) atau dari hasil survei (oleh Biro Layanan Immersion)." />
        ) : (
          <>
            <label className="flex min-h-11 items-center gap-2 text-sm font-semibold text-text">
              <input type="checkbox" className="size-5" checked={hanyaSaya} onChange={(e) => setHanyaSaya(e.target.checked)} />
              Hanya yang menunggu Anda ({menunggu})
            </label>
            {daftar.length === 0 ? (
              <p className="text-sm text-text-muted">Tidak ada tindakan yang menunggu Anda.</p>
            ) : (
              <ul aria-label="Daftar tindakan perbaikan" className="flex flex-col gap-3">
                {daftar.map((t) => (
                  <KartuTindakan key={t.id} t={t} />
                ))}
              </ul>
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
