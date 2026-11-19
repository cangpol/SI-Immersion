import { ArrowLeft } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useAksiKasus, useCalonPenanggungJawab, useKasus, type AksiKasus, type DetailKasus, type JenisKasus } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { DialogJadwalkan } from "./DialogJadwalkan";
import { LABEL_JENIS_KASUS, LencanaStatusKasus, LencanaTingkat, PENANGGUNG_JAWAB_JENIS } from "./lencana";
import { punyaPeran } from "./peran";

const LABEL_AKSI: Record<AksiKasus, string> = {
  triase: "Lakukan triase",
  tangani: "Mulai tangani",
  selesaikan: "Catat selesai",
  tutup: "Tutup kasus",
  pindah_tempat: "Pindahkan tempat magang",
  eskalasi: "Eskalasi ke tingkat 2",
};

/** Aksi utama (satu tombol primary per kartu) menurut urutan alur; yang lain tampil sebagai tombol sekunder. */
const URUTAN_UTAMA: AksiKasus[] = ["triase", "tangani", "selesaikan", "tutup"];

const LABEL_RIWAYAT: Record<string, string> = {
  buka: "Kasus dibuka",
  triase: "Triase",
  tangani: "Mulai ditangani",
  selesaikan: "Dicatat selesai",
  tutup: "Ditutup",
  pindah_tempat: "Tempat magang dipindahkan",
  eskalasi: "Dieskalasi",
};

function DialogTriase({ kasus, onTutup }: { kasus: DetailKasus; onTutup: () => void }) {
  const aksi = useAksiKasus(kasus.id);
  const { tampilkan } = useToast();
  const [jenis, setJenis] = useState<JenisKasus>(kasus.jenis);
  const [pj, setPj] = useState("");
  const [intervensi, setIntervensi] = useState(false);
  const [galat, setGalat] = useState<string>();
  const calon = useCalonPenanggungJawab(kasus.id, jenis, true);
  const bisaIntervensi = kasus.status_berkas === "berjalan";

  return (
    <DialogForm
      judul="Triase kasus"
      deskripsi="Tetapkan jenis dan satu penanggung jawab menurut RACI. Penanggung jawab tidak dapat diganti; eskalasi hanya menaikkan tingkat."
      labelKirim="Tetapkan"
      onTutup={onTutup}
      onKirim={() => {
        if (!pj) return setGalat("Pilih penanggung jawab dari daftar calon.");
        setGalat(undefined);
        aksi.mutate(
          { aksi: "triase", jenis, penanggung_jawab_id: pj, buka_intervensi: bisaIntervensi && intervensi },
          {
            onSuccess: () => {
              tampilkan({ judul: "Triase selesai", pesan: "Penanggung jawab diberi tahu dan diminta merespons dalam 2 hari kerja." });
              onTutup();
            },
          },
        );
      }}
      memproses={aksi.isPending}
      galat={galat ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
    >
      <FormField label="Jenis kasus" petunjuk={`Penanggung jawab: ${PENANGGUNG_JAWAB_JENIS[jenis]}.`}>
        {(p) => (
          <Select
            {...p}
            value={jenis}
            onChange={(e) => {
              setJenis(e.target.value as JenisKasus);
              setPj("");
            }}
          >
            {(Object.keys(LABEL_JENIS_KASUS) as JenisKasus[]).map((j) => (
              <option key={j} value={j}>
                {LABEL_JENIS_KASUS[j]}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField
        label="Penanggung jawab"
        petunjuk={calon.data && calon.data.length === 0 ? `Belum ada pemegang peran ${PENANGGUNG_JAWAB_JENIS[jenis]} yang berwenang. Hubungi Biro IT.` : undefined}
      >
        {(p) => (
          <Select {...p} value={pj} onChange={(e) => setPj(e.target.value)} disabled={calon.isPending}>
            <option value="">{calon.isPending ? "Memuat calon…" : "Pilih penanggung jawab"}</option>
            {calon.data?.map((c) => (
              <option key={c.id} value={c.id}>
                {c.nama}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <label className="flex min-h-11 items-start gap-3 text-sm">
        <input type="checkbox" className="mt-1 size-5 shrink-0" checked={intervensi && bisaIntervensi} disabled={!bisaIntervensi} onChange={(e) => setIntervensi(e.target.checked)} />
        <span>
          <span className="font-semibold text-text">Pindahkan berkas ke Intervensi selama kasus ditangani</span>
          <span className="block text-text-muted">
            {bisaIntervensi
              ? "Berkas kembali ke Berjalan saat kasus ditutup. Diperlukan bila tempat magang mungkin dipindahkan."
              : "Hanya bisa dari berkas yang sedang Berjalan; berkas ini sedang berstatus lain."}
          </span>
        </span>
      </label>
    </DialogForm>
  );
}

function DialogTeks({
  kasus,
  aksi,
  judul,
  deskripsi,
  label,
  petunjuk,
  kunci,
  labelKirim,
  onTutup,
}: {
  kasus: DetailKasus;
  aksi: "selesaikan" | "pindah_tempat" | "eskalasi";
  judul: string;
  deskripsi: string;
  label: string;
  petunjuk?: string;
  kunci: "tindakan" | "alasan";
  labelKirim: string;
  onTutup: () => void;
}) {
  const kirim = useAksiKasus(kasus.id);
  const { tampilkan } = useToast();
  const [teks, setTeks] = useState("");
  const [galat, setGalat] = useState<string>();
  return (
    <DialogForm
      judul={judul}
      deskripsi={deskripsi}
      labelKirim={labelKirim}
      onTutup={onTutup}
      onKirim={() => {
        if (!teks.trim()) return setGalat(`${label} wajib diisi.`);
        setGalat(undefined);
        kirim.mutate(
          { aksi, [kunci]: teks.trim() },
          {
            onSuccess: () => {
              tampilkan({ judul: "Tersimpan", pesan: "Perubahan kasus tercatat di riwayat." });
              onTutup();
            },
          },
        );
      }}
      memproses={kirim.isPending}
      galat={galat ?? (kirim.isError ? pesanGalat(kirim.error) : null)}
    >
      <FormField label={label} petunjuk={petunjuk}>
        {(p) => <Textarea {...p} rows={4} maxLength={2000} value={teks} onChange={(e) => setTeks(e.target.value)} />}
      </FormField>
    </DialogForm>
  );
}

/** Detail kasus: riwayat dan aksi. Tombol hanya dari `aksi_tersedia` server; status tidak pernah dikirim dari sini. */
export function HalamanDetailKasus() {
  const { id = "" } = useParams();
  const saya = useSaya();
  const kasus = useKasus(id);
  const aksi = useAksiKasus(id);
  const { tampilkan } = useToast();
  const [buka, setBuka] = useState<AksiKasus | "kunjungan" | null>(null);

  return (
    <div>
      <Link to="/modul/monitoring" className={kelasButton("ghost", "-ml-3 mb-2")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Semua kasus
      </Link>
      {kasus.isPending ? (
        <p className="text-sm text-text-muted">Memuat kasus…</p>
      ) : kasus.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(kasus.error)}
        </p>
      ) : (
        (() => {
          const k = kasus.data;
          const utama = URUTAN_UTAMA.find((a) => k.aksi_tersedia.includes(a));
          const sekunder = k.aksi_tersedia.filter((a) => a !== utama);
          const staf = punyaPeran(saya.data, "staf_biro_immersion");
          return (
            <div className="flex flex-col gap-4">
              <Card>
                <CardHeader
                  judul={k.judul}
                  deskripsi={`${k.mahasiswa} (${k.nim}) · ${LABEL_JENIS_KASUS[k.jenis]}`}
                  aksi={
                    <div className="flex flex-wrap gap-1.5">
                      <LencanaStatusKasus status={k.status} />
                      <LencanaTingkat tingkat={k.tingkat} />
                    </div>
                  }
                />
                <CardBody className="flex flex-col gap-3 text-sm">
                  <p className="whitespace-pre-line text-text">{k.uraian}</p>
                  <dl className="grid gap-2 sm:grid-cols-2">
                    <div>
                      <dt className="font-semibold text-text-muted">Dibuka</dt>
                      <dd>
                        {formatTanggalJam(k.dibuka_pada)} oleh {k.dibuka_oleh ?? "sistem (otomatis)"}
                      </dd>
                    </div>
                    <div>
                      <dt className="font-semibold text-text-muted">Penanggung jawab</dt>
                      <dd>{k.penanggung_jawab ? k.penanggung_jawab.nama : "Belum ditetapkan (menunggu triase)"}</dd>
                    </div>
                    {k.tindakan && (
                      <div className="sm:col-span-2">
                        <dt className="font-semibold text-text-muted">Tindakan</dt>
                        <dd className="whitespace-pre-line">{k.tindakan}</dd>
                      </div>
                    )}
                    {k.membuka_intervensi && (
                      <div className="sm:col-span-2">
                        <dt className="font-semibold text-text-muted">Intervensi</dt>
                        <dd>Kasus ini memindahkan berkas ke Intervensi; berkas kembali ke Berjalan saat kasus ditutup.</dd>
                      </div>
                    )}
                  </dl>
                </CardBody>
              </Card>

              <Card>
                <CardHeader judul="Aksi" deskripsi="Hanya aksi yang boleh Anda lakukan pada status kasus saat ini." />
                <CardBody className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                  {k.aksi_tersedia.length === 0 && !staf && <p className="text-sm text-text-muted">Tidak ada aksi untuk Anda pada kasus ini sekarang.</p>}
                  {utama && <Button onClick={() => setBuka(utama)}>{LABEL_AKSI[utama]}</Button>}
                  {sekunder.map((a) => (
                    <Button key={a} varian="outline" onClick={() => setBuka(a)}>
                      {LABEL_AKSI[a]}
                    </Button>
                  ))}
                  {staf && k.status !== "ditutup" && (
                    <Button varian="outline" onClick={() => setBuka("kunjungan")}>
                      Jadwalkan kunjungan
                    </Button>
                  )}
                </CardBody>
              </Card>

              <Card>
                <CardHeader judul="Riwayat" />
                <CardBody>
                  <ol className="flex flex-col gap-3 text-sm" aria-label="Riwayat kasus">
                    {k.riwayat.map((r, i) => (
                      <li key={i} className="border-l-2 border-border pl-3">
                        <p className="font-semibold text-text">{LABEL_RIWAYAT[r.aksi] ?? r.aksi}</p>
                        <p className="text-text-muted">
                          {formatTanggalJam(r.waktu)} · {r.pelaku ?? "sistem"}
                        </p>
                        {r.alasan && <p className="whitespace-pre-line text-text">{r.alasan}</p>}
                      </li>
                    ))}
                  </ol>
                </CardBody>
              </Card>

              {buka === "triase" && <DialogTriase kasus={k} onTutup={() => setBuka(null)} />}
              {buka === "selesaikan" && (
                <DialogTeks
                  kasus={k}
                  aksi="selesaikan"
                  judul="Catat tindakan"
                  deskripsi="Tulis apa yang sudah dilakukan. Penanggung jawab kemudian menutup kasus."
                  label="Tindakan yang dilakukan"
                  kunci="tindakan"
                  labelKirim="Catat selesai"
                  onTutup={() => setBuka(null)}
                />
              )}
              {buka === "pindah_tempat" && (
                <DialogTeks
                  kasus={k}
                  aksi="pindah_tempat"
                  judul="Pindahkan tempat magang"
                  deskripsi="Penempatan lama ditutup dan berkas kembali ke Matching untuk penempatan baru. Kasus ini ikut ditutup."
                  label="Alasan pindah tempat"
                  petunjuk="Alasan tercatat di riwayat penempatan dan kasus."
                  kunci="alasan"
                  labelKirim="Pindahkan"
                  onTutup={() => setBuka(null)}
                />
              )}
              {buka === "eskalasi" && (
                <DialogTeks
                  kasus={k}
                  aksi="eskalasi"
                  judul="Eskalasi ke tingkat 2"
                  deskripsi="Kepala Biro diberi tahu. Kasusnya tetap satu dan penanggung jawabnya tidak berpindah."
                  label="Alasan eskalasi"
                  kunci="alasan"
                  labelKirim="Eskalasi"
                  onTutup={() => setBuka(null)}
                />
              )}
              <ConfirmDialog
                terbuka={buka === "tangani" || buka === "tutup"}
                onTutup={() => setBuka(null)}
                judul={buka === "tutup" ? "Tutup kasus?" : "Mulai menangani kasus?"}
                deskripsi={
                  buka === "tutup"
                    ? "Kasus ditutup. Bila kasus ini memindahkan berkas ke Intervensi, berkas kembali ke Berjalan."
                    : "Anda dicatat telah merespons kasus ini. Tenggat respons adalah 2 hari kerja sejak triase."
                }
                labelKonfirmasi={buka === "tutup" ? "Tutup kasus" : "Mulai tangani"}
                memproses={aksi.isPending}
                galat={aksi.isError ? pesanGalat(aksi.error) : null}
                onKonfirmasi={() =>
                  aksi.mutate(
                    { aksi: buka === "tutup" ? "tutup" : "tangani" },
                    {
                      onSuccess: () => {
                        tampilkan({ judul: "Tersimpan", pesan: "Perubahan kasus tercatat di riwayat." });
                        setBuka(null);
                      },
                    },
                  )
                }
              />
              {buka === "kunjungan" && <DialogJadwalkan berkasId={k.berkas_id} nama={k.mahasiswa} onTutup={() => setBuka(null)} />}
            </div>
          );
        })()
      )}
    </div>
  );
}
