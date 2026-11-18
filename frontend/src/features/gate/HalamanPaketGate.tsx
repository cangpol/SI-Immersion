import { ChevronLeft, Download, MessageSquare, Send, ThumbsUp, Undo2, Gavel } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { alamatSk, useAksiPaket, useCatatanDekan, useDetailPaket, type BerkasCoret, type DetailPaket } from "../../api/gate";
import { useSaya } from "../../api/kueri";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import type { Peran } from "../../lib/peran";
import { DialogTetapkan } from "./DialogTetapkan";
import { LABEL_GATE, LABEL_PENETAP, LencanaPaket, labelStatusPaket } from "./lencana";

type Dialog = "ajukan" | "rekomendasikan" | "kembalikan" | "tetapkan" | "catatan" | null;

/**
 * Tombol yang ditampilkan menurut peran, status, dan penetap paket. Hanya petunjuk: server memeriksa ulang peran,
 * urutan, dan keterlibatan orang yang sama pada setiap aksi, dan alasannya tampil bila ditolak.
 */
function tindakanUntuk(p: DetailPaket, punya: (peran: Peran) => boolean) {
  const biro = punya("staf_biro_immersion") || punya("kepala_biro_immersion");
  const penetapWr = p.peran_penetap === "wr_akademik";
  const penetapRektor = p.peran_penetap === "rektor";
  return {
    ajukan: p.status === "disusun" && biro,
    rekomendasikan: p.status === "diajukan" && penetapRektor && punya("wr_akademik"),
    tetapkan:
      (p.status === "direkomendasikan" && penetapRektor && punya("rektor")) || (p.status === "diajukan" && penetapWr && punya("wr_akademik")),
    kembalikan:
      (p.status === "diajukan" && punya("wr_akademik")) ||
      (p.status === "direkomendasikan" && ((penetapRektor && punya("rektor")) || (penetapWr && punya("wr_akademik")))),
    catatan: (p.status === "diajukan" || p.status === "direkomendasikan") && punya("dekan"),
    unduh: p.status === "ditetapkan" && (biro || punya("wr_akademik") || punya("rektor")),
  };
}

function langkahBerikut(p: DetailPaket): string {
  switch (p.status) {
    case "disusun":
      return "Menunggu Staf atau Kepala Biro Immersion mengajukan paket ini.";
    case "diajukan":
      return p.peran_penetap === "wr_akademik"
        ? "Menunggu WR Akademik menetapkan atau mengembalikan paket ini."
        : "Menunggu WR Akademik meninjau dan merekomendasikan paket ini. Dekan dapat memberi catatan.";
    case "direkomendasikan":
      return `Menunggu ${LABEL_PENETAP[p.peran_penetap ?? "rektor"] ?? "penetap"} menetapkan atau mengembalikan paket ini. Dekan dapat memberi catatan.`;
    case "dikembalikan":
      return "Paket dikembalikan ke Biro Immersion. Biro menyusun paket baru; berkas dalam paket ini bebas masuk paket lain.";
    default:
      return "";
  }
}

function DialogAlasan({ judul, deskripsi, labelKirim, memproses, galat, onTutup, onKirim }: {
  judul: string;
  deskripsi: string;
  labelKirim: string;
  memproses: boolean;
  galat: string | null;
  onTutup: () => void;
  onKirim: (isi: string) => void;
}) {
  const [isi, setIsi] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();
  return (
    <DialogForm
      judul={judul}
      deskripsi={deskripsi}
      labelKirim={labelKirim}
      onTutup={onTutup}
      memproses={memproses}
      galat={galatLokal ?? galat}
      onKirim={() => {
        if (isi.trim() === "") {
          setGalatLokal("Tulis isinya lebih dulu. Teks ini dibaca pihak berikutnya dan tercatat di riwayat paket.");
          return;
        }
        setGalatLokal(undefined);
        onKirim(isi.trim());
      }}
    >
      <label className="flex flex-col gap-1.5 text-sm font-semibold text-text">
        {judul === "Beri catatan Dekan" ? "Catatan" : "Alasan"}
        <Textarea rows={4} maxLength={1000} value={isi} onChange={(e) => setIsi(e.target.value)} />
      </label>
    </DialogForm>
  );
}

function KartuTindakan({ paket }: { paket: DetailPaket }) {
  const saya = useSaya();
  const aksi = useAksiPaket(paket.id);
  const catatan = useCatatanDekan(paket.id);
  const { tampilkan } = useToast();
  const [dialog, setDialog] = useState<Dialog>(null);
  const punya = (peran: Peran) => saya.data?.peran.some((p) => p.peran === peran) ?? false;
  const t = tindakanUntuk(paket, punya);
  const tutup = () => {
    setDialog(null);
    aksi.reset();
    catatan.reset();
  };
  const jalankan = (b: { aksi: "ajukan" | "rekomendasikan" | "kembalikan" | "tetapkan"; alasan?: string; coret?: BerkasCoret[] }, pesan: { judul: string; pesan?: string }) =>
    // mutateAsync: sesudah data dimuat ulang dialog dapat terlepas lebih dulu; lanjutan promise tetap berjalan.
    aksi
      .mutateAsync(b)
      .then(() => {
        tampilkan(pesan);
        setDialog(null);
      })
      .catch(() => undefined);
  const galat = aksi.isError ? pesanGalat(aksi.error) : null;
  const ada = t.ajukan || t.rekomendasikan || t.tetapkan || t.kembalikan || t.catatan || t.unduh;

  return (
    <Card aria-label="Tindakan">
      <CardHeader judul="Tindakan" deskripsi="Langkah yang dapat Anda lakukan pada paket ini." />
      <CardBody className="flex flex-col gap-4">
        {!ada && <p className="text-sm text-text-muted">{langkahBerikut(paket) || "Tidak ada tindakan untuk peran Anda pada paket ini."}</p>}
        <div className="flex flex-wrap gap-3">
          {t.ajukan && (
            <Button onClick={() => setDialog("ajukan")}>
              <Send className="size-4" aria-hidden="true" />
              Ajukan paket
            </Button>
          )}
          {t.rekomendasikan && (
            <Button onClick={() => setDialog("rekomendasikan")}>
              <ThumbsUp className="size-4" aria-hidden="true" />
              Rekomendasikan
            </Button>
          )}
          {t.tetapkan && (
            <Button onClick={() => setDialog("tetapkan")}>
              <Gavel className="size-4" aria-hidden="true" />
              Tetapkan paket
            </Button>
          )}
          {t.catatan && (
            <Button onClick={() => setDialog("catatan")}>
              <MessageSquare className="size-4" aria-hidden="true" />
              Beri catatan
            </Button>
          )}
          {t.unduh && (
            <a href={alamatSk(paket.id)} download className={kelasButton("primary")}>
              <Download className="size-4" aria-hidden="true" />
              Unduh SK (PDF)
            </a>
          )}
          {t.kembalikan && (
            <Button varian="outline" onClick={() => setDialog("kembalikan")}>
              <Undo2 className="size-4" aria-hidden="true" />
              Kembalikan
            </Button>
          )}
        </div>
        {ada && !t.unduh && langkahBerikut(paket) && <p className="text-sm text-text-muted">{langkahBerikut(paket)}</p>}
      </CardBody>

      <ConfirmDialog
        terbuka={dialog === "ajukan"}
        onTutup={tutup}
        judul="Ajukan paket gate?"
        deskripsi="Paket dikunci dan diteruskan untuk ditinjau. Penetap gate dibekukan sesuai konfigurasi saat ini."
        labelKonfirmasi="Ajukan paket"
        memproses={aksi.isPending}
        galat={galat}
        onKonfirmasi={() => void jalankan({ aksi: "ajukan" }, { judul: "Paket diajukan", pesan: "Paket menunggu peninjauan." })}
      />
      <ConfirmDialog
        terbuka={dialog === "rekomendasikan"}
        onTutup={tutup}
        judul="Rekomendasikan paket gate?"
        deskripsi="Anda merekomendasikan paket ini kepada penetap gate. Dekan masih dapat memberi catatan sebelum diputuskan."
        labelKonfirmasi="Rekomendasikan"
        memproses={aksi.isPending}
        galat={galat}
        onKonfirmasi={() => void jalankan({ aksi: "rekomendasikan" }, { judul: "Paket direkomendasikan", pesan: "Paket menunggu penetapan." })}
      />
      {dialog === "kembalikan" && (
        <DialogAlasan
          judul="Kembalikan paket ke Biro"
          deskripsi="Paket dikembalikan dengan alasan tertulis. Biro menyusun paket baru; berkas dalam paket ini tidak berubah status."
          labelKirim="Kembalikan paket"
          memproses={aksi.isPending}
          galat={galat}
          onTutup={tutup}
          onKirim={(alasan) => void jalankan({ aksi: "kembalikan", alasan }, { judul: "Paket dikembalikan", pesan: "Alasan tercatat di riwayat paket." })}
        />
      )}
      {dialog === "catatan" && (
        <DialogAlasan
          judul="Beri catatan Dekan"
          deskripsi="Catatan ini dilampirkan pada paket dan dibaca pihak yang meninjau dan menetapkan. Catatan bukan persetujuan."
          labelKirim="Kirim catatan"
          memproses={catatan.isPending}
          galat={catatan.isError ? pesanGalat(catatan.error) : null}
          onTutup={tutup}
          onKirim={(isi) =>
            void catatan
              .mutateAsync(isi)
              .then(() => {
                tampilkan({ judul: "Catatan terkirim", pesan: "Catatan Dekan dilampirkan pada paket." });
                setDialog(null);
              })
              .catch(() => undefined)
          }
        />
      )}
      {dialog === "tetapkan" && (
        <DialogTetapkan
          berkas={paket.berkas}
          memproses={aksi.isPending}
          galat={galat}
          onTutup={tutup}
          onTetapkan={(coret) =>
            void jalankan(
              { aksi: "tetapkan", coret: coret.length > 0 ? coret : undefined },
              { judul: "Paket ditetapkan", pesan: "Status berkas dipindahkan dan nomor SK diterbitkan." },
            )
          }
        />
      )}
    </Card>
  );
}

function TabelBerkas({ paket }: { paket: DetailPaket }) {
  const final = paket.status === "ditetapkan";
  return (
    <Card aria-labelledby="judul-isi">
      <CardHeader id="judul-isi" judul={`Berkas dalam paket (${paket.berkas.length})`} deskripsi="Daftar disusun otomatis dari kriteria gate; tidak diketik." />
      {paket.berkas.length === 0 ? (
        <CardBody>
          <p className="text-sm text-text-muted">Tidak ada berkas yang dapat Anda lihat pada paket ini.</p>
        </CardBody>
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full min-w-[40rem] text-left text-[15px]">
            <thead className="border-b border-border text-sm text-text-muted">
              <tr>
                <th scope="col" className="px-4 py-2 font-semibold sm:px-6">Mahasiswa</th>
                <th scope="col" className="px-4 py-2 font-semibold">Program studi</th>
                <th scope="col" className="px-4 py-2 font-semibold">Status saat disusun</th>
                <th scope="col" className="px-4 py-2 font-semibold">Status kini</th>
                <th scope="col" className="px-4 py-2 font-semibold sm:px-6">Keputusan</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {paket.berkas.map((b) => (
                <tr key={b.berkas_id}>
                  <td className="px-4 py-3 sm:px-6">
                    <Link to={`/modul/berkas/${b.berkas_id}`} className="inline-flex min-h-11 items-center font-semibold text-primary hover:underline">
                      {b.mahasiswa}
                    </Link>
                    <span className="block text-sm text-text-muted">{b.nim}</span>
                  </td>
                  <td className="px-4 py-3">
                    {b.prodi}
                    <span className="block text-sm text-text-muted">{b.fakultas}</span>
                  </td>
                  <td className="px-4 py-3">{labelStatusBerkas(b.status_saat_disusun)}</td>
                  <td className="px-4 py-3">{labelStatusBerkas(b.status_kini)}</td>
                  <td className="px-4 py-3 sm:px-6">
                    {b.dicoret ? (
                      <>
                        <span className="font-semibold text-danger">Dicoret</span>
                        <span className="block text-sm text-text-muted">{b.alasan_coret}</span>
                      </>
                    ) : final ? (
                      <span className="font-semibold text-success">Lolos</span>
                    ) : (
                      <span className="text-text-muted">Menunggu keputusan</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}

const STATUS_BERKAS: Record<string, string> = {
  draf: "Draf",
  diajukan: "Diajukan",
  terverifikasi: "Terverifikasi",
  eligible: "Eligible",
  tidak_lolos: "Tidak lolos",
  matching: "Matching",
  diterima_mitra: "Diterima Mitra",
  ditempatkan: "Ditempatkan",
  la_lengkap: "LA Lengkap",
  berjalan: "Berjalan",
};

function labelStatusBerkas(status: string): string {
  return STATUS_BERKAS[status] ?? status.replaceAll("_", " ");
}

/** `/modul/gate/paket/:id`: isi paket, catatan Dekan, dan tindakan menurut peran. */
export function HalamanPaketGate() {
  const { id = "" } = useParams();
  const q = useDetailPaket(id);

  return (
    <div className="flex flex-col gap-6">
      <Link to="/modul/gate" className="inline-flex min-h-11 items-center gap-1 text-sm font-semibold text-primary">
        <ChevronLeft className="size-4" aria-hidden="true" />
        Kembali ke Gate
      </Link>
      {q.isPending ? (
        <p role="status" className="text-sm text-text-muted">
          Memuat paket…
        </p>
      ) : q.isError ? (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(q.error)}
        </p>
      ) : (
        <>
          <Card aria-labelledby="judul-paket">
            <CardHeader
              id="judul-paket"
              judul={`${LABEL_GATE[q.data.jenis]} · ${q.data.periode}${q.data.susulan ? " (susulan)" : ""}`}
              deskripsi={`Disusun ${q.data.disusun_oleh}, ${formatTanggalJam(q.data.disusun_pada)}`}
              aksi={<LencanaPaket status={q.data.status} />}
            />
            <CardBody>
              <dl className="grid gap-3 text-sm sm:grid-cols-3">
                <div>
                  <dt className="font-semibold text-text">Status</dt>
                  <dd className="text-text-muted">{labelStatusPaket(q.data.status)}</dd>
                </div>
                <div>
                  <dt className="font-semibold text-text">Penetap</dt>
                  <dd className="text-text-muted">{q.data.peran_penetap ? (LABEL_PENETAP[q.data.peran_penetap] ?? q.data.peran_penetap) : "Ditentukan saat diajukan"}</dd>
                </div>
                <div>
                  <dt className="font-semibold text-text">Nomor SK</dt>
                  <dd className="text-text-muted">{q.data.nomor_sk ?? "Terbit saat ditetapkan"}</dd>
                </div>
                {q.data.catatan_biro && (
                  <div className="sm:col-span-3">
                    <dt className="font-semibold text-text">Catatan Biro</dt>
                    <dd className="whitespace-pre-line text-text-muted">{q.data.catatan_biro}</dd>
                  </div>
                )}
              </dl>
              {q.data.belum_tersedia.length > 0 && (
                <ul className="mt-4 list-disc space-y-1 rounded-lg bg-surface p-3 pl-7 text-sm text-text-muted" aria-label="Belum tersedia">
                  {q.data.belum_tersedia.map((b) => (
                    <li key={b}>{b}</li>
                  ))}
                </ul>
              )}
            </CardBody>
          </Card>
          <KartuTindakan paket={q.data} />
          <TabelBerkas paket={q.data} />
          {q.data.catatan_dekan.length > 0 && (
            <Card aria-labelledby="judul-catatan">
              <CardHeader id="judul-catatan" judul="Catatan Dekan" deskripsi="Catatan, bukan persetujuan." />
              <CardBody>
                <ul className="flex flex-col gap-3">
                  {q.data.catatan_dekan.map((c, i) => (
                    <li key={`${c.fakultas}-${i}`} className="rounded-lg border border-border p-3">
                      <p className="text-sm font-semibold text-text">
                        {c.fakultas} · {c.dibuat_oleh}
                      </p>
                      <p className="mt-1 whitespace-pre-line text-[15px] text-text">{c.isi}</p>
                      <p className="mt-1 text-xs text-text-muted">{formatTanggalJam(c.dibuat_pada)}</p>
                    </li>
                  ))}
                </ul>
              </CardBody>
            </Card>
          )}
        </>
      )}
    </div>
  );
}
