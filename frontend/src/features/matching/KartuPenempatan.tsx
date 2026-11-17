import { CircleCheck, MapPin } from "lucide-react";
import { useState } from "react";
import { useCatatanCpl, useSimpanCatatanCpl, useTetapkanPenempatan } from "../../api/matching";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaCpl } from "./lencana";

type Catatan = components["schemas"]["CatatanCpl"];

function Lowongan({ l }: { l: NonNullable<Catatan["lowongan"]> }) {
  return (
    <div>
      <h3 className="text-base font-bold text-text">Lowongan yang diterima mitra</h3>
      <dl className="mt-2 grid gap-3 text-sm sm:grid-cols-2">
        <div>
          <dt className="font-semibold text-text">Posisi</dt>
          <dd className="text-text-muted">{l.judul}</dd>
        </div>
        <div>
          <dt className="font-semibold text-text">Mitra</dt>
          <dd className="text-text-muted">
            {l.mitra}
            {l.lokasi ? ` · ${l.lokasi}` : ""}
          </dd>
        </div>
        <div>
          <dt className="font-semibold text-text">Kompetensi</dt>
          <dd className="text-text-muted">{l.kompetensi || "Tidak dicantumkan"}</dd>
        </div>
        <div>
          <dt className="font-semibold text-text">Deskripsi pekerjaan</dt>
          <dd className="whitespace-pre-line text-text-muted">{l.deskripsi || "Tidak dicantumkan"}</dd>
        </div>
      </dl>
    </div>
  );
}

/** Formulir Kaprodi: sesuai atau tidak sesuai CPL; tidak sesuai wajib dijelaskan dan memblokir penetapan. */
function FormCatatan({ berkasId, data }: { berkasId: string; data: Catatan }) {
  const simpan = useSimpanCatatanCpl(berkasId);
  const [sesuai, setSesuai] = useState<boolean | null>(data.sesuai ?? null);
  const [catatan, setCatatan] = useState(data.catatan ?? "");
  const [galatLokal, setGalatLokal] = useState<string>();

  const kirim = () => {
    if (sesuai === null) return setGalatLokal("Pilih Sesuai atau Tidak sesuai lebih dulu.");
    if (!sesuai && !catatan.trim()) return setGalatLokal("Jelaskan apa yang tidak sesuai dengan CPL. Biro Immersion memakai catatan ini untuk mencari penempatan lain.");
    setGalatLokal(undefined);
    simpan.mutate({ sesuai, catatan });
  };

  return (
    <div className="flex flex-col gap-4">
      <fieldset className="flex flex-col gap-2">
        <legend className="text-base font-bold text-text">Apakah penempatan ini sesuai CPL prodi?</legend>
        {[
          [true, "Sesuai"],
          [false, "Tidak sesuai"],
        ].map(([nilai, label]) => (
          <label key={String(nilai)} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border border-border px-3 text-[15px] text-text">
            <input type="radio" name="sesuai-cpl" className="size-5 accent-primary" checked={sesuai === nilai} onChange={() => setSesuai(nilai as boolean)} />
            {label as string}
          </label>
        ))}
      </fieldset>
      <label className="flex flex-col gap-1.5 text-sm font-semibold text-text">
        Catatan {sesuai === false ? "(wajib)" : "(opsional)"}
        <Textarea rows={3} maxLength={1000} value={catatan} onChange={(e) => setCatatan(e.target.value)} />
      </label>
      {(galatLokal || simpan.isError) && (
        <p role="alert" className="text-sm font-medium text-danger">
          {galatLokal ?? pesanGalat(simpan.error)}
        </p>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button memproses={simpan.isPending} onClick={kirim}>
          Simpan catatan
        </Button>
        <p role="status" aria-live="polite" className="flex items-center gap-1.5 text-sm text-text-muted">
          {simpan.isSuccess && (
            <>
              <CircleCheck className="size-4 text-success" aria-hidden="true" />
              Catatan tersimpan.
            </>
          )}
        </p>
      </div>
    </div>
  );
}

function BacaCatatan({ data }: { data: Catatan }) {
  return (
    <div className="flex flex-col gap-2">
      <h3 className="text-base font-bold text-text">Catatan CPL Kaprodi</h3>
      <div>
        <LencanaCpl sesuai={data.sesuai} />
      </div>
      {data.catatan && <p className="whitespace-pre-line text-sm text-text">{data.catatan}</p>}
      {data.diperbarui_pada && <p className="text-sm text-text-muted">Dicatat {formatTanggalJam(data.diperbarui_pada)}</p>}
      {data.sesuai == null && <p className="text-sm text-text-muted">Menunggu Kaprodi menilai kesesuaian penempatan ini dengan CPL prodi.</p>}
    </div>
  );
}

function Tetapkan({ berkasId, data }: { berkasId: string; data: Catatan }) {
  const tetapkan = useTetapkanPenempatan(berkasId);
  const { tampilkan } = useToast();
  const [buka, setBuka] = useState(false);
  const siap = data.sesuai === true;
  return (
    <div className="flex flex-col gap-2">
      <div>
        <Button disabled={!siap} aria-describedby={siap ? undefined : "alasan-belum-bisa-tetapkan"} onClick={() => setBuka(true)}>
          <MapPin className="size-4" aria-hidden="true" />
          Tetapkan penempatan
        </Button>
      </div>
      {!siap && (
        <p id="alasan-belum-bisa-tetapkan" className="text-sm text-text-muted">
          {data.sesuai === false
            ? "Kaprodi menilai penempatan ini tidak sesuai CPL. Hubungi Kaprodi atau cari kandidat lain."
            : "Menunggu catatan CPL dari Kaprodi sebelum penempatan dapat ditetapkan."}
        </p>
      )}
      <ConfirmDialog
        terbuka={buka}
        onTutup={() => {
          setBuka(false);
          tetapkan.reset();
        }}
        judul="Tetapkan penempatan?"
        deskripsi="Penempatan dan Learning Agreement dibuat sekaligus, dan berkas berpindah ke Ditempatkan. Mahasiswa, PIC mitra, dan Kaprodi lalu menandatangani Learning Agreement berurutan."
        labelKonfirmasi="Tetapkan penempatan"
        memproses={tetapkan.isPending}
        galat={tetapkan.isError ? pesanGalat(tetapkan.error) : null}
        onKonfirmasi={() =>
          tetapkan.mutate(undefined, {
            onSuccess: (h) => {
              tampilkan({
                judul: "Penempatan ditetapkan",
                pesan: h.lowongan_penuh ? "Kuota lowongan kini terisi, sehingga lowongan berstatus Penuh." : "Learning Agreement siap ditandatangani.",
              });
              setBuka(false);
            },
          })
        }
      />
    </div>
  );
}

/**
 * Penempatan setelah mitra menerima kandidat: Kaprodi mencatat kesesuaian CPL, lalu Kepala Biro menetapkan.
 * Staf Biro hanya membaca. Tombol hanya petunjuk; server memeriksa syarat (catatan, kuota, templat LA, pemetaan).
 */
export function KartuPenempatan({ berkasId, kaprodi, kepala }: { berkasId: string; kaprodi: boolean; kepala: boolean }) {
  const q = useCatatanCpl(berkasId);
  return (
    <Card aria-labelledby="judul-penempatan">
      <CardHeader
        id="judul-penempatan"
        judul="Penempatan"
        deskripsi="Mitra sudah menerima kandidat ini. Kaprodi menilai kesesuaian CPL, lalu Kepala Biro Immersion menetapkan penempatan."
      />
      <CardBody className="flex flex-col gap-6">
        {q.isPending ? (
          <p role="status" className="text-sm text-text-muted">
            Memuat penempatan…
          </p>
        ) : q.isError ? (
          <p role="alert" className="text-sm font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
        ) : (
          <>
            {q.data.lowongan ? <Lowongan l={q.data.lowongan} /> : <p className="text-sm text-text-muted">Belum ada kandidat yang diterima mitra untuk berkas ini.</p>}
            {q.data.lowongan &&
              (kaprodi ? <FormCatatan berkasId={berkasId} data={q.data} /> : <BacaCatatan data={q.data} />)}
            {q.data.lowongan && kaprodi && <BacaCatatanRingkas data={q.data} />}
            {q.data.lowongan && kepala && <Tetapkan berkasId={berkasId} data={q.data} />}
          </>
        )}
      </CardBody>
    </Card>
  );
}

/** Kaprodi yang sudah menulis catatan melihat kapan terakhir dicatat. */
function BacaCatatanRingkas({ data }: { data: Catatan }) {
  if (!data.diperbarui_pada) return null;
  return <p className="text-sm text-text-muted">Terakhir dicatat {formatTanggalJam(data.diperbarui_pada)}. Catatan dapat diperbarui sampai penempatan ditetapkan.</p>;
}
