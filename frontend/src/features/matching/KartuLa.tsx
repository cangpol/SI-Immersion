import { CircleCheck, CircleDashed, FileSignature } from "lucide-react";
import { useState } from "react";
import { useAmandemenLa, useLa, useTandatangani } from "../../api/matching";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LABEL_PERAN, type Peran } from "../../lib/peran";
import { LencanaLa } from "./lencana";

type Versi = components["schemas"]["VersiLa"];

/** Urutan penandatangan: server yang menentukan giliran dari status LA; ini hanya cara menampilkannya. */
const URUTAN: Peran[] = ["mahasiswa", "pic_mitra", "kaprodi"];

function labelPeran(p: string): string {
  return LABEL_PERAN[p as Peran] ?? p;
}

function DialogTandaTangan({ berkasId, la, onTutup }: { berkasId: string; la: Versi; onTutup: () => void }) {
  const tandatangani = useTandatangani(berkasId);
  const { tampilkan } = useToast();
  const mahasiswa = la.giliran === "mahasiswa";
  const [setuju, setSetuju] = useState(false);
  const [setujuLokasi, setSetujuLokasi] = useState(false);
  const [galatLokal, setGalatLokal] = useState<string>();

  return (
    <DialogForm
      judul="Tanda tangani Learning Agreement"
      deskripsi={
        mahasiswa
          ? "Baca isi Learning Agreement sampai selesai. Tanda tangan Anda dicatat dengan nama, waktu server, dan sidik isi dokumen."
          : `Anda menandatangani sebagai ${labelPeran(la.giliran ?? "")}. Tanda tangan dicatat dengan nama, waktu server, dan sidik isi dokumen.`
      }
      labelKirim="Tanda tangani"
      onTutup={onTutup}
      memproses={tandatangani.isPending}
      galat={galatLokal ?? (tandatangani.isError ? pesanGalat(tandatangani.error) : null)}
      onKirim={() => {
        if (mahasiswa && !setuju) {
          setGalatLokal("Centang persetujuan pemrosesan data pribadi terlebih dahulu. Tanpa persetujuan itu Learning Agreement tidak dapat ditandatangani.");
          return;
        }
        if (mahasiswa && !setujuLokasi) {
          setGalatLokal("Centang persetujuan lokasi terlebih dahulu. Tanpa persetujuan itu Anda tidak bisa absen, dan Learning Agreement tidak dapat ditandatangani.");
          return;
        }
        setGalatLokal(undefined);
        // mutateAsync: sesudah tanda tangan data dimuat ulang dan dialog ini bisa terlepas lebih dulu; callback pada
        // mutate() ikut hilang saat itu, sedangkan lanjutan promise tetap berjalan. Galat tampil lewat status mutasi.
        tandatangani
          .mutateAsync({ laId: la.id, setujuDataPribadi: mahasiswa ? true : undefined, setujuLokasi: mahasiswa ? true : undefined })
          .then(() => {
            tampilkan({ judul: "Learning Agreement ditandatangani", pesan: "Tanda tangan Anda sudah tercatat." });
            onTutup();
          })
          .catch(() => undefined);
      }}
    >
      {mahasiswa && (
        <>
          <label className="flex min-h-11 cursor-pointer items-start gap-3 rounded-lg bg-surface p-3 text-sm text-text">
            <input type="checkbox" className="mt-0.5 size-5 shrink-0 accent-primary" checked={setuju} onChange={(e) => setSetuju(e.target.checked)} />
            <span>
              Saya menyetujui pemrosesan data pribadi saya selama Immersion, termasuk data kegiatan dan foto presensi, sesuai UU Pelindungan Data Pribadi (UU 27/2022).
            </span>
          </label>
          <label className="flex min-h-11 cursor-pointer items-start gap-3 rounded-lg bg-surface p-3 text-sm text-text">
            <input type="checkbox" className="mt-0.5 size-5 shrink-0 accent-primary" checked={setujuLokasi} onChange={(e) => setSetujuLokasi(e.target.checked)} />
            <span>
              Saya menyetujui lokasi saya diambil hanya saat saya menekan tombol absen. Lokasi tidak dilacak terus-menerus.
            </span>
          </label>
        </>
      )}
    </DialogForm>
  );
}

function DialogAmandemen({ berkasId, onTutup }: { berkasId: string; onTutup: () => void }) {
  const amandemen = useAmandemenLa(berkasId);
  const { tampilkan } = useToast();
  const [alasan, setAlasan] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();
  return (
    <DialogForm
      judul="Buat amandemen Learning Agreement"
      deskripsi="Versi baru dibangkitkan ulang dari templat dan data terkini, lalu ditandatangani lagi berurutan oleh mahasiswa, PIC Mitra, dan Kaprodi. Versi yang berlaku sekarang tetap berlaku sampai versi baru berlaku."
      labelKirim="Buat amandemen"
      onTutup={onTutup}
      memproses={amandemen.isPending}
      galat={galatLokal ?? (amandemen.isError ? pesanGalat(amandemen.error) : null)}
      onKirim={() => {
        if (!alasan.trim()) {
          setGalatLokal("Alasan amandemen wajib diisi. Tulis apa yang berubah agar ketiga pihak tahu mengapa harus menandatangani ulang.");
          return;
        }
        setGalatLokal(undefined);
        amandemen.mutate(alasan.trim(), {
          onSuccess: (h) => {
            tampilkan({ judul: `Amandemen versi ${h.versi} dibuat`, pesan: "Mahasiswa diberi tahu untuk menandatangani." });
            onTutup();
          },
        });
      }}
    >
      <label className="flex flex-col gap-1.5 text-sm font-semibold text-text">
        Alasan amandemen
        <Textarea rows={3} maxLength={1000} value={alasan} onChange={(e) => setAlasan(e.target.value)} />
      </label>
    </DialogForm>
  );
}

function Penandatangan({ la }: { la: Versi }) {
  return (
    <ol className="flex flex-col gap-2" aria-label="Penandatangan">
      {URUTAN.map((peran, i) => {
        const t = la.tanda_tangan.find((x) => x.peran === peran);
        const giliran = la.giliran === peran;
        return (
          <li key={peran} className="flex items-start gap-3 rounded-lg border border-border p-3">
            {t ? <CircleCheck className="mt-0.5 size-5 shrink-0 text-success" aria-hidden="true" /> : <CircleDashed className="mt-0.5 size-5 shrink-0 text-text-muted" aria-hidden="true" />}
            <div>
              <p className="font-semibold text-text">
                {i + 1}. {labelPeran(peran)}
              </p>
              <p className="text-sm text-text-muted">
                {t ? `${t.nama} · ${formatTanggalJam(t.waktu)}` : giliran ? "Menunggu tanda tangan" : "Belum giliran"}
              </p>
            </div>
          </li>
        );
      })}
    </ol>
  );
}

function IsiLa({ berkasId, la, bolehAmandemen }: { berkasId: string; la: Versi; bolehAmandemen: boolean }) {
  const [dialog, setDialog] = useState(false);
  const [amandemen, setAmandemen] = useState(false);
  // Penandatangan yang gilirannya tiba perlu membaca isinya: terbuka dari awal.
  const [terbuka, setTerbuka] = useState(la.boleh_tandatangani);
  return (
    <CardBody className="flex flex-col gap-5">
      {la.alasan_amandemen && (
        <p className="rounded-lg bg-surface p-3 text-sm text-text">
          <span className="font-semibold">Alasan amandemen:</span> {la.alasan_amandemen}
        </p>
      )}
      <Penandatangan la={la} />
      <div>
        <button
          type="button"
          aria-expanded={terbuka}
          onClick={() => setTerbuka((t) => !t)}
          className="inline-flex min-h-11 items-center rounded-lg px-3 text-[15px] font-semibold text-primary hover:bg-surface"
        >
          {terbuka ? "Sembunyikan isi Learning Agreement" : "Baca isi Learning Agreement"}
        </button>
        {terbuka && (
          // Area yang bisa digulir harus bisa dijangkau papan ketik.
          <div
            tabIndex={0}
            role="region"
            aria-label="Isi Learning Agreement"
            className="mt-2 max-h-96 overflow-y-auto whitespace-pre-wrap rounded-lg border border-border bg-surface p-4 text-[15px] text-text"
          >
            {la.isi}
          </div>
        )}
        <p className="mt-2 text-xs text-text-muted">
          Sidik isi (SHA-256): <code title={la.hash_isi}>{la.hash_isi.slice(0, 16)}…</code>
        </p>
      </div>
      {la.boleh_tandatangani ? (
        <div>
          <Button onClick={() => setDialog(true)}>
            <FileSignature className="size-4" aria-hidden="true" />
            Tanda tangani
          </Button>
        </div>
      ) : (
        la.giliran && <p className="text-sm text-text-muted">Menunggu tanda tangan {labelPeran(la.giliran)}.</p>
      )}
      {bolehAmandemen && la.status === "berlaku" && (
        <div>
          <Button varian="outline" onClick={() => setAmandemen(true)}>
            Buat amandemen
          </Button>
        </div>
      )}
      {dialog && <DialogTandaTangan berkasId={berkasId} la={la} onTutup={() => setDialog(false)} />}
      {amandemen && <DialogAmandemen berkasId={berkasId} onTutup={() => setAmandemen(false)} />}
    </CardBody>
  );
}

/**
 * Learning Agreement digital tiga pihak: mahasiswa, PIC Mitra, lalu Kaprodi. Tombol hanya petunjuk; server
 * menentukan giliran dari status LA dan menolak tanda tangan di luar urutan.
 */
export function KartuLa({ berkasId, bolehAmandemen = false }: { berkasId: string; bolehAmandemen?: boolean }) {
  const q = useLa(berkasId);
  if (q.isPending) {
    return (
      <p role="status" className="py-2 text-sm text-text-muted">
        Memuat Learning Agreement…
      </p>
    );
  }
  if (q.isError) {
    return (
      <p role="alert" className="py-2 text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  }
  const la = q.data.terbaru;
  if (!q.data.ada || !la) return null;
  const lain = q.data.versi.filter((v) => v.id !== la.id);
  return (
    <Card aria-labelledby="judul-la">
      <CardHeader
        id="judul-la"
        judul="Learning Agreement"
        deskripsi={`Versi ${la.versi}${la.berlaku_pada ? ` · berlaku sejak ${formatTanggalJam(la.berlaku_pada)}` : ""}`}
        aksi={<LencanaLa status={la.status} />}
      />
      <IsiLa key={`${la.id}-${la.status}`} berkasId={berkasId} la={la} bolehAmandemen={bolehAmandemen} />
      {lain.length > 0 && (
        <p className="border-t border-border px-4 py-3 text-sm text-text-muted sm:px-6">
          Versi lain: {lain.map((v) => `v${v.versi} (${v.status.replaceAll("_", " ")})`).join(", ")}
        </p>
      )}
    </Card>
  );
}
