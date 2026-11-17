import { Download, UserRoundCheck } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useUnduhDokumen } from "../../api/dokumen";
import { useAksiKandidat, useKandidatMitra } from "../../api/matching";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal, labelJenisDokumen } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaKandidat } from "./lencana";

type Kandidat = components["schemas"]["KandidatMitra"];
type Dokumen = components["schemas"]["DokumenKandidat"];

function TombolUnduh({ d }: { d: Dokumen }) {
  const unduh = useUnduhDokumen(d.id);
  const label = labelJenisDokumen(d.jenis);
  return (
    <div className="flex flex-col gap-1">
      <Button varian="outline" memproses={unduh.isPending} aria-label={`Unduh ${label} ${d.nama}`} onClick={() => unduh.mutate()}>
        <Download className="size-4" aria-hidden="true" />
        Unduh {label}
      </Button>
      {unduh.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(unduh.error)}
        </p>
      )}
    </div>
  );
}

type Dialog = { k: Kandidat; aksi: "terima" | "tolak" } | null;

function KartuKandidat({ k, onAksi }: { k: Kandidat; onAksi: (aksi: "terima" | "tolak") => void }) {
  return (
    <li>
      <Card aria-label={`Kandidat ${k.mahasiswa} untuk ${k.lowongan}`}>
        <CardBody className="flex flex-col gap-4">
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div className="min-w-0">
              <h3 className="text-lg font-bold text-text">{k.mahasiswa}</h3>
              <p className="text-sm text-text-muted">
                {k.prodi} · untuk lowongan {k.lowongan} · dikirim {formatTanggal(k.diajukan_pada)}
              </p>
            </div>
            <LencanaKandidat status={k.status} />
          </div>
          <dl className="grid gap-3 text-sm sm:grid-cols-2">
            <div>
              <dt className="font-semibold text-text">Minat</dt>
              <dd className="whitespace-pre-line text-text-muted">{k.minat || "Tidak diisi"}</dd>
            </div>
            <div>
              <dt className="font-semibold text-text">Motivasi</dt>
              <dd className="whitespace-pre-line text-text-muted">{k.motivasi || "Tidak diisi"}</dd>
            </div>
          </dl>
          {k.alasan && (
            <p className="rounded-lg bg-surface p-3 text-sm text-text">
              <span className="font-semibold">Alasan:</span> {k.alasan}
            </p>
          )}
          {k.dokumen.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {k.dokumen.map((d) => (
                <TombolUnduh key={d.id} d={d} />
              ))}
            </div>
          )}
          {k.status === "diajukan" && (
            <div className="flex flex-wrap gap-2">
              <Button onClick={() => onAksi("terima")}>Terima {k.mahasiswa}</Button>
              <Button varian="outline" onClick={() => onAksi("tolak")}>
                Tolak
              </Button>
            </div>
          )}
        </CardBody>
      </Card>
    </li>
  );
}

/**
 * Kandidat shortlist untuk lowongan mitra Anda. Tanpa IPK, SKS, nilai, atau NIM: PIC Mitra hanya melihat minat,
 * motivasi, CV, dan portofolio. Menerima meneruskan berkas ke Kepala Biro; menolak wajib beralasan.
 */
export function TabKandidat() {
  const q = useKandidatMitra();
  const aksi = useAksiKandidat();
  const { tampilkan } = useToast();
  const [dialog, setDialog] = useState<Dialog>(null);
  const [alasan, setAlasan] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();

  const tutup = () => {
    setDialog(null);
    setAlasan("");
    setGalatLokal(undefined);
    aksi.reset();
  };
  const konfirmasi = () => {
    if (!dialog) return;
    if (dialog.aksi === "tolak" && !alasan.trim()) {
      setGalatLokal("Alasan wajib diisi saat menolak kandidat. Tulis alasan singkat agar Biro Immersion dapat mencari kandidat lain.");
      return;
    }
    setGalatLokal(undefined);
    aksi.mutate(
      { id: dialog.k.id, aksi: dialog.aksi, alasan: dialog.aksi === "tolak" ? alasan.trim() : undefined },
      {
        onSuccess: () => {
          tampilkan(
            dialog.aksi === "terima"
              ? { judul: `${dialog.k.mahasiswa} diterima`, pesan: "Berkas diteruskan ke Kepala Biro untuk penetapan penempatan." }
              : { judul: `${dialog.k.mahasiswa} ditolak`, pesan: "Biro Immersion akan mencari kandidat lain." },
          );
          tutup();
        },
      },
    );
  };

  if (q.isPending) {
    return (
      <p role="status" className="py-4 text-sm text-text-muted">
        Memuat kandidat…
      </p>
    );
  }
  if (q.isError) {
    return (
      <p role="alert" className="py-4 text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  }
  if (q.data.kandidat.length === 0) {
    return (
      <Card>
        <EmptyState
          ikon={UserRoundCheck}
          judul="Belum ada kandidat untuk lowongan Anda"
          deskripsi="Kandidat muncul setelah Biro Immersion mengirim shortlist untuk lowongan Anda. Pastikan lowongan Anda sudah dipublikasikan."
          aksi={
            <Link to="/modul/mitra/lowongan" className={kelasButton("outline")}>
              Lihat lowongan saya
            </Link>
          }
        />
      </Card>
    );
  }
  const menunggu = q.data.kandidat.filter((k) => k.status === "diajukan").length;
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-text-muted">
        {menunggu > 0 ? `${menunggu} kandidat menunggu keputusan Anda.` : "Semua kandidat sudah Anda putuskan."}
      </p>
      <ul className="flex flex-col gap-4" aria-label="Kandidat">
        {q.data.kandidat.map((k) => (
          <KartuKandidat key={k.id} k={k} onAksi={(a) => setDialog({ k, aksi: a })} />
        ))}
      </ul>
      <ConfirmDialog
        terbuka={dialog !== null}
        onTutup={tutup}
        judul={dialog?.aksi === "terima" ? `Terima ${dialog.k.mahasiswa}?` : `Tolak ${dialog?.k.mahasiswa ?? "kandidat"}?`}
        deskripsi={
          dialog?.aksi === "terima"
            ? "Berkas mahasiswa diteruskan ke Kepala Biro untuk penetapan penempatan. Kandidat lain mahasiswa ini di lowongan lain otomatis ditarik."
            : "Tulis alasan penolakan. Biro Immersion memakainya untuk mencari kandidat lain; mahasiswa tidak otomatis diberi tahu alasannya."
        }
        labelKonfirmasi={dialog?.aksi === "terima" ? "Terima kandidat" : "Tolak kandidat"}
        bahaya={dialog?.aksi === "tolak"}
        memproses={aksi.isPending}
        onKonfirmasi={konfirmasi}
        galat={galatLokal ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
      >
        {dialog?.aksi === "tolak" && (
          <label className="flex flex-col gap-1.5 text-sm font-semibold text-text">
            Alasan penolakan
            <Textarea rows={3} maxLength={1000} value={alasan} onChange={(e) => setAlasan(e.target.value)} />
          </label>
        )}
      </ConfirmDialog>
    </div>
  );
}
