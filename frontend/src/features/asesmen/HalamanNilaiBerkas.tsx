import { ArrowLeft, CircleCheck, CircleX } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import {
  useIsiNilai,
  usePenilaian,
  usePostingRekognisi,
  useRekognisi,
  useTetapkanNilai,
  type DetailRekognisi,
  type KomponenNilai,
  type SemesterPenilaian,
} from "../../api/asesmen";
import { useKeuanganBerkas } from "../../api/keuangan";
import { useSaya } from "../../api/kueri";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { punyaPeran } from "../monitoring/peran";
import { LencanaTagihan, rupiah } from "../keuangan/HalamanKeuangan";
import { DialogAjukanKoreksi } from "./DialogAjukanKoreksi";
import { angka, LABEL_STATUS_BERKAS, LencanaPenilaian } from "./lencana";
import { NavAsesmen } from "./NavAsesmen";

const LABEL_PENILAI = { dosen: "Dosen Pembimbing", mentor: "Mentor Mitra" } as const;

function BarisKomponen({ berkasId, semester, k }: { berkasId: string; semester: number; k: KomponenNilai }) {
  const isi = useIsiNilai(berkasId, semester);
  const { tampilkan } = useToast();
  const [skor, setSkor] = useState(k.skor === null || k.skor === undefined ? "" : String(k.skor).replace(".", ","));
  const [galat, setGalat] = useState<string>();
  const simpan = () => {
    const n = Number(skor.trim().replace(",", "."));
    if (skor.trim() === "" || !Number.isFinite(n) || n < 0 || n > 100) {
      setGalat("Skor harus berupa angka 0 sampai 100. Contoh: 85 atau 82,5.");
      return;
    }
    setGalat(undefined);
    isi.mutate(
      { komponen: k.nama, skor: n },
      { onSuccess: () => tampilkan({ judul: "Skor tersimpan", pesan: `${k.nama}, semester ${semester}.` }) },
    );
  };
  return (
    <li className="flex flex-col gap-2 rounded-lg border border-border px-3 py-3">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <p className="text-[15px] font-semibold text-text">
          {k.nama} <span className="font-normal text-text-muted">· bobot {angka(k.bobot)}% · diisi {LABEL_PENILAI[k.penilai]}</span>
        </p>
        <p className="text-[15px] text-text">
          {k.skor === null || k.skor === undefined ? "Belum diisi" : `Skor ${angka(k.skor)}`}
          {k.versi && k.versi > 1 ? ` (versi ${k.versi})` : ""}
        </p>
      </div>
      {k.diisi_oleh && <p className="text-sm text-text-muted">Diisi oleh {k.diisi_oleh}</p>}
      {k.boleh_diisi && (
        <form
          noValidate
          className="flex flex-col gap-2 sm:flex-row sm:items-end"
          onSubmit={(e) => {
            e.preventDefault();
            simpan();
          }}
        >
          <div className="sm:w-48">
            <FormField label={`Skor ${k.nama}`} galat={galat}>
              {(p) => <Input {...p} inputMode="decimal" value={skor} onChange={(e) => setSkor(e.target.value)} />}
            </FormField>
          </div>
          <Button type="submit" varian="outline" memproses={isi.isPending}>
            {k.skor === null || k.skor === undefined ? "Simpan skor" : "Koreksi skor"}
          </Button>
        </form>
      )}
      {k.boleh_diisi && isi.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(isi.error)}
        </p>
      )}
    </li>
  );
}

function KartuSemester({ berkasId, s, rubrikTersusun, mahasiswa }: { berkasId: string; s: SemesterPenilaian; rubrikTersusun: boolean; mahasiswa: boolean }) {
  const tetapkan = useTetapkanNilai();
  const { tampilkan } = useToast();
  const [konfirmasi, setKonfirmasi] = useState(false);
  const bisaTetapkan = s.aksi_tersedia.includes("tetapkan");
  const final = s.status === "ditetapkan" || s.status === "terposting";
  return (
    <Card aria-labelledby={`judul-semester-${s.semester}`}>
      <CardHeader id={`judul-semester-${s.semester}`} judul={`Semester ${s.semester}`} aksi={<LencanaPenilaian status={s.status} />} />
      <CardBody className="flex flex-col gap-3">
        {!rubrikTersusun ? (
          <p className="text-sm text-text-muted">Rubrik penilaian program ini belum disusun. Minta Biro Immersion melengkapinya di Aturan Skema.</p>
        ) : mahasiswa ? (
          <p className="text-sm text-text-muted">Rincian skor komponen tidak ditampilkan. Nilai semester tampil setelah ditetapkan Kaprodi.</p>
        ) : (
          <ul className="flex flex-col gap-2" aria-label={`Komponen semester ${s.semester}`}>
            {s.komponen.map((k) => (
              <BarisKomponen key={`${k.nama}-${k.versi ?? 0}-${s.status}`} berkasId={berkasId} semester={s.semester} k={k} />
            ))}
          </ul>
        )}
        {(s.nilai_semester !== null && s.nilai_semester !== undefined) && (
          <p className="text-[15px] text-text">
            {final ? "Nilai semester" : "Pratinjau nilai semester"}: <strong>{angka(s.nilai_semester)}</strong>
            {s.nilai_huruf ? <> · huruf <strong>{s.nilai_huruf}</strong></> : null}
            {!final && <span className="text-text-muted"> (belum ditetapkan)</span>}
          </p>
        )}
        {bisaTetapkan && (
          <div>
            <Button onClick={() => setKonfirmasi(true)}>Tetapkan nilai semester {s.semester}</Button>
          </div>
        )}
        <ConfirmDialog
          terbuka={konfirmasi}
          onTutup={() => setKonfirmasi(false)}
          judul={`Tetapkan nilai semester ${s.semester}?`}
          deskripsi="Nilai dihitung dari skor komponen menurut bobot rubrik. Setelah ditetapkan, skor tidak dapat diubah; perubahan berikutnya hanya lewat Koreksi Nilai."
          labelKonfirmasi="Tetapkan nilai"
          memproses={tetapkan.isPending}
          galat={tetapkan.isError ? pesanGalat(tetapkan.error) : null}
          onKonfirmasi={() =>
            s.id &&
            tetapkan.mutate(s.id, {
              onSuccess: () => {
                setKonfirmasi(false);
                tampilkan({ judul: "Nilai ditetapkan", pesan: `Semester ${s.semester}; mahasiswa dan BAA diberi tahu.` });
              },
            })
          }
        />
      </CardBody>
    </Card>
  );
}

function KartuRekognisi({ berkasId, r }: { berkasId: string; r: DetailRekognisi }) {
  const posting = usePostingRekognisi(berkasId);
  const { tampilkan } = useToast();
  const [konfirmasi, setKonfirmasi] = useState(false);
  return (
    <Card aria-labelledby="judul-rekognisi">
      <CardHeader id="judul-rekognisi" judul="Rekognisi 40 SKS" deskripsi="Nilai akhir adalah rata-rata dua semester. BAA memposting ke SIAKAD setelah semua syarat terpenuhi." />
      <CardBody className="flex flex-col gap-4">
        <ul className="flex flex-col gap-2" aria-label="Syarat rekognisi">
          {r.syarat.map((s) => (
            <li key={s.kunci} className="flex items-start gap-2 text-[15px]">
              {s.terpenuhi ? (
                <CircleCheck className="mt-0.5 size-5 shrink-0 text-success" aria-label="Terpenuhi" />
              ) : (
                <CircleX className="mt-0.5 size-5 shrink-0 text-danger" aria-label="Belum terpenuhi" />
              )}
              <span className="text-text">{s.keterangan}</span>
            </li>
          ))}
        </ul>
        {r.nilai_akhir !== null && r.nilai_akhir !== undefined && (
          <p className="text-[15px] text-text">
            Nilai akhir: <strong>{angka(r.nilai_akhir)}</strong> · huruf <strong>{r.nilai_huruf}</strong>
          </p>
        )}
        {r.mata_kuliah.length > 0 && (
          <div>
            <h3 className="mb-1 text-sm font-semibold text-text-muted">Mata kuliah konversi ({r.total_sks} SKS)</h3>
            <ul className="grid gap-1 text-[15px] text-text sm:grid-cols-2" aria-label="Mata kuliah konversi">
              {r.mata_kuliah.map((m) => (
                <li key={m.kode}>
                  {m.kode} {m.nama} ({m.sks} SKS)
                </li>
              ))}
            </ul>
          </div>
        )}
        {r.rekognisi.length > 0 && (
          <p className="rounded-lg bg-green-50 px-3 py-2 text-[15px] font-medium text-success">
            Terposting ke SIAKAD: {r.sks_direkognisi} SKS, nilai {r.rekognisi[0]?.nilai_huruf}
            {r.rekognisi[0] && r.rekognisi[0].versi > 1 ? ` (versi ${r.rekognisi[0].versi}, hasil Koreksi Nilai)` : ""}.
          </p>
        )}
        {r.boleh_posting && (
          <div>
            <Button onClick={() => setKonfirmasi(true)}>Posting ke SIAKAD</Button>
          </div>
        )}
        <ConfirmDialog
          terbuka={konfirmasi}
          onTutup={() => setKonfirmasi(false)}
          judul="Posting rekognisi ke SIAKAD?"
          deskripsi={`Nilai ${r.nilai_huruf ?? ""} untuk ${r.total_sks} SKS dikirim ke SIAKAD dan terkunci. Perubahan berikutnya hanya lewat Koreksi Nilai.`}
          labelKonfirmasi="Posting"
          memproses={posting.isPending}
          galat={posting.isError ? pesanGalat(posting.error) : null}
          onKonfirmasi={() =>
            posting.mutate(undefined, {
              onSuccess: () => {
                setKonfirmasi(false);
                tampilkan({ judul: "Rekognisi diposting", pesan: "Nilai terkirim ke SIAKAD dan terkunci." });
              },
            })
          }
        />
      </CardBody>
    </Card>
  );
}

/** Tagihan dan status lunas berkas ini (hanya dibaca dari modul Keuangan). */
function KartuKeuangan({ berkasId }: { berkasId: string }) {
  const keu = useKeuanganBerkas(berkasId);
  return (
    <Card aria-labelledby="judul-keuangan">
      <CardHeader id="judul-keuangan" judul="Administrasi keuangan" deskripsi="Syarat rekognisi: semua tagihan program sudah lunas." />
      <CardBody className="flex flex-col gap-3">
        {keu.isPending ? (
          <p className="text-sm text-text-muted">Memuat tagihan…</p>
        ) : keu.isError ? (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(keu.error)}
          </p>
        ) : keu.data.tagihan.length === 0 ? (
          <p className="text-sm text-text-muted">
            {keu.data.status.lunas ? "Program ini tidak memiliki biaya yang harus dibayar." : "Tagihan belum diterbitkan. Biro Keuangan menerbitkannya setelah penempatan ditetapkan."}
          </p>
        ) : (
          <ul className="flex flex-col gap-2" aria-label="Tagihan berkas">
            {keu.data.tagihan.map((t) => (
              <li key={t.id} className="flex flex-wrap items-center justify-between gap-2 text-[15px] text-text">
                <span>
                  {t.komponen} · {rupiah(t.jumlah)}
                </span>
                <LencanaTagihan status={t.status} />
              </li>
            ))}
          </ul>
        )}
      </CardBody>
    </Card>
  );
}

/** Penilaian dua semester, rekognisi, dan pintu ke Koreksi Nilai untuk satu berkas. */
export function HalamanNilaiBerkas() {
  const { id = "" } = useParams();
  const saya = useSaya();
  const penilaian = usePenilaian(id);
  const rekognisi = useRekognisi(id);
  const [koreksi, setKoreksi] = useState(false);
  const mahasiswa = punyaPeran(saya.data, "mahasiswa") && !punyaPeran(saya.data, "kaprodi", "dosen_pembimbing", "mentor_mitra", "baa", "staf_biro_immersion", "kepala_biro_immersion");
  const kaprodi = punyaPeran(saya.data, "kaprodi");
  const pengelola = punyaPeran(saya.data, "kaprodi", "baa", "staf_biro_immersion", "kepala_biro_immersion");
  const lihatKeuangan = punyaPeran(saya.data, "mahasiswa", "kaprodi", "baa", "staf_biro_immersion", "kepala_biro_immersion");

  return (
    <div>
      <Link to="/modul/asesmen" className={kelasButton("ghost", "-ml-3 mb-2")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Semua berkas
      </Link>
      {penilaian.isPending ? (
        <p className="text-sm text-text-muted">Memuat penilaian…</p>
      ) : penilaian.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(penilaian.error)}
        </p>
      ) : (
        <>
          <h1 className="mb-1 text-2xl font-extrabold text-navy">
            {penilaian.data.mahasiswa} <span className="text-lg font-semibold text-text-muted">({penilaian.data.nim})</span>
          </h1>
          <p className="mb-4 text-sm text-text-muted">
            Penilaian semester dan rekognisi
            {rekognisi.data ? ` · status berkas ${LABEL_STATUS_BERKAS[rekognisi.data.status_berkas] ?? rekognisi.data.status_berkas}` : ""}.
          </p>
          <NavAsesmen />
          <div className="flex flex-col gap-4">
            {penilaian.data.semester.map((s) => (
              <KartuSemester key={s.semester} berkasId={id} s={s} rubrikTersusun={penilaian.data.rubrik_tersusun} mahasiswa={mahasiswa} />
            ))}
            {rekognisi.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(rekognisi.error)}
              </p>
            ) : (
              rekognisi.data && <KartuRekognisi berkasId={id} r={rekognisi.data} />
            )}
            {lihatKeuangan && <KartuKeuangan berkasId={id} />}
            {pengelola && rekognisi.data && (
              <Card aria-labelledby="judul-koreksi">
                <CardHeader
                  id="judul-koreksi"
                  judul="Koreksi Nilai"
                  deskripsi="Satu-satunya jalan mengubah nilai yang sudah terposting: diajukan Kaprodi, diputus BAA."
                />
                <CardBody className="flex flex-col gap-3 sm:flex-row">
                  {kaprodi && ["direkognisi", "ditutup"].includes(rekognisi.data.status_berkas) && (
                    <Button onClick={() => setKoreksi(true)}>Ajukan Koreksi Nilai</Button>
                  )}
                  <Link to="/modul/asesmen/koreksi" className={kelasButton("outline")}>
                    Lihat daftar koreksi
                  </Link>
                </CardBody>
              </Card>
            )}
          </div>
          {koreksi && <DialogAjukanKoreksi berkasId={id} semester={penilaian.data.semester} onTutup={() => setKoreksi(false)} />}
        </>
      )}
    </div>
  );
}
