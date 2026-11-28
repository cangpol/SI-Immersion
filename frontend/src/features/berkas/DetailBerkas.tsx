import { CircleAlert, CircleX, ListChecks, Save, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { useBerkas, usePendaftaranSaya } from "../../api/pendaftaran";
import { useSaya } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Stepper } from "../../components/ui/Stepper";
import { BUKAN_TUGAS, aksiUtama, labelAksi } from "../../lib/aksi";
import { formatTanggal, labelJenisDokumen } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { DialogAksi } from "../beranda/DialogAksi";
import { DokumenBerkas } from "./DokumenBerkas";
import { Eligibilitas } from "./Eligibilitas";
import { KartuAkademik } from "./KartuAkademik";
import { KartuLa } from "../matching/KartuLa";
import { KartuPenempatan } from "../matching/KartuPenempatan";
import { PanelMatching } from "../matching/PanelMatching";
import { KartuPreferensi } from "../matching/KartuPreferensi";
import { useIsianOtomatis } from "./useIsianOtomatis";

type Berkas = components["schemas"]["RingkasanBerkas"];
type Pendaftaran = components["schemas"]["DetailPendaftaran"];
type AksiTersedia = components["schemas"]["AksiTersedia"];

/** Status berkas yang sudah punya penempatan (dan karenanya Learning Agreement). */
const STATUS_DENGAN_LA = new Set<string>(["ditempatkan", "la_lengkap", "berjalan", "intervensi", "selesai", "dinilai", "direkognisi", "ditutup"]);
/** Peran yang boleh membuka Learning Agreement (server tetap memeriksa peran dan cakupan). */
const PERAN_LIHAT_LA = new Set<string>(["mahasiswa", "pic_mitra", "kaprodi", "staf_biro_immersion", "kepala_biro_immersion"]);

const MAKS_MINAT = 500;
const MAKS_MOTIVASI = 3000;

function StatusSimpan({ menyimpan, gagal, tersimpan }: { menyimpan: boolean; gagal?: string; tersimpan: boolean }) {
  return (
    <p role="status" aria-live="polite" className={gagal ? "flex items-center gap-1.5 text-sm font-medium text-danger" : "flex items-center gap-1.5 text-sm text-text-muted"}>
      {gagal ? <CircleAlert className="size-4" aria-hidden="true" /> : <Save className="size-4" aria-hidden="true" />}
      {gagal ? `Belum tersimpan: ${gagal}` : menyimpan ? "Menyimpan…" : tersimpan ? "Draf tersimpan otomatis." : "Perubahan tersimpan otomatis sebagai draf."}
    </p>
  );
}

/** Formulir pendaftaran: draf tersimpan otomatis. Tidak memuat kolom IPK/SKS/semester (itu data SIAKAD). */
function FormPendaftaran({ b, p, isian }: { b: Berkas; p: Pendaftaran; isian: ReturnType<typeof useIsianOtomatis> }) {
  const program = usePendaftaranSaya(true);
  const { nilai, ubah, simpan } = isian;
  const opsi = (program.data?.program_tersedia ?? []).filter((x) => x.periode_id === b.periode_id);

  return (
    <Card aria-labelledby="judul-formulir">
      <CardHeader id="judul-formulir" judul="Formulir pendaftaran" deskripsi="Isian tersimpan otomatis sebagai draf; Anda bisa melanjutkannya kapan saja sebelum mengajukan." />
      <CardBody className="flex flex-col gap-4">
        <FormField label="Program (skema)" petunjuk="Satu program per periode. Syarat dan dokumen mengikuti program yang dipilih.">
          {(f) => (
            <Select {...f} value={nilai.program_id ?? ""} onChange={(e) => ubah({ program_id: e.target.value })} disabled={opsi.length === 0}>
              {opsi.length === 0 && <option value={nilai.program_id ?? ""}>{p.skema ?? "Memuat program…"}</option>}
              {opsi.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.skema} · {x.periode}
                </option>
              ))}
            </Select>
          )}
        </FormField>
        <FormField label="Minat" petunjuk="Bidang atau topik yang ingin Anda tekuni (opsional).">
          {(f) => <Textarea {...f} rows={2} maxLength={MAKS_MINAT} value={nilai.minat} onChange={(e) => ubah({ minat: e.target.value })} />}
        </FormField>
        <FormField label="Motivasi" petunjuk="Mengapa Anda ingin mengikuti Immersion (opsional).">
          {(f) => <Textarea {...f} rows={5} maxLength={MAKS_MOTIVASI} value={nilai.motivasi} onChange={(e) => ubah({ motivasi: e.target.value })} />}
        </FormField>
        <StatusSimpan menyimpan={simpan.isPending} gagal={simpan.isError ? pesanGalat(simpan.error) : undefined} tersimpan={simpan.isSuccess} />
      </CardBody>
    </Card>
  );
}

function RingkasIsian({ p }: { p: Pendaftaran }) {
  const baris: [string, string | null | undefined][] = [
    ["Program", p.skema],
    ["Minat", p.isian.minat],
    ["Motivasi", p.isian.motivasi],
  ];
  return (
    <Card aria-labelledby="judul-formulir">
      <CardHeader id="judul-formulir" judul="Formulir pendaftaran" />
      <CardBody>
        <dl className="flex flex-col gap-3">
          {baris.map(([k, v]) => (
            <div key={k}>
              <dt className="text-sm text-text-muted">{k}</dt>
              <dd className="whitespace-pre-line font-medium text-text">{v || <span className="text-text-muted">Belum diisi</span>}</dd>
            </div>
          ))}
        </dl>
      </CardBody>
    </Card>
  );
}

/** Isi halaman berkas: dipakai mahasiswa (Daftar Immersion) dan peninjau (Staf Biro, Kaprodi, dst.). */
export function DetailBerkas({ id }: { id: string }) {
  const berkas = useBerkas(id);
  const saya = useSaya().data;

  if (berkas.isPending) {
    return (
      <p role="status" className="py-6 text-sm text-text-muted">
        Memuat berkas…
      </p>
    );
  }
  if (berkas.isError) {
    return (
      <p role="alert" className="py-6 font-medium text-danger">
        {pesanGalat(berkas.error)}
      </p>
    );
  }
  return (
    <IsiBerkas key={berkas.data.id} b={berkas.data} pemilik={saya?.peran.every((r) => r.peran === "mahasiswa") ?? false} />
  );
}

function IsiBerkas({ b, pemilik }: { b: Berkas; pemilik: boolean }) {
  const [terpilih, setTerpilih] = useState<AksiTersedia | null>(null);
  const [galatSimpan, setGalatSimpan] = useState<string>();
  const saya = useSaya().data;
  const bolehLihatLa = saya?.peran.some((r) => PERAN_LIHAT_LA.has(r.peran)) ?? false;
  const punya = (peran: string) => saya?.peran.some((r) => r.peran === peran) ?? false;
  const biro = punya("staf_biro_immersion") || punya("kepala_biro_immersion");
  const p = b.pendaftaran;
  const bolehUbah = p?.boleh_ubah ?? false;
  const isian = useIsianOtomatis(
    b.id,
    { program_id: b.program_id ?? null, minat: p?.isian.minat ?? "", motivasi: p?.isian.motivasi ?? "" },
    bolehUbah,
  );

  const aksi = b.aksi_tersedia.filter((a) => !BUKAN_TUGAS.has(a.aksi));
  // Satu tombol primary per kartu: langkah maju pertama (bukan kembalikan/tolak).
  const utama = aksi.find((a) => aksiUtama(a.aksi))?.aksi;
  // Yang masih kurang sebelum mengajukan; server tetap memeriksa ulang saat aksi dikirim.
  const kurang: string[] = [];
  if (bolehUbah && p) {
    for (const s of p.eligibilitas) if (!s.lolos) kurang.push(s.keterangan ?? `${s.label} belum terpenuhi`);
    for (const d of p.dokumen_wajib) if (d.status === "belum" || d.status === "ditolak") kurang.push(`Unggah dokumen ${labelJenisDokumen(d.jenis)}`);
  }

  const klikAksi = async (a: AksiTersedia) => {
    setGalatSimpan(undefined);
    try {
      if (bolehUbah) await isian.simpanSekarang(); // yang diajukan harus isian terbaru
    } catch (e) {
      setGalatSimpan(`Isian belum tersimpan: ${pesanGalat(e)}`);
      return;
    }
    setTerpilih(a);
  };

  return (
    <div className="flex flex-col gap-6">
      <header className="rounded-kartu bg-gradient-to-r from-navy to-primary p-4 text-white sm:p-6">
        <p className="text-sm text-white/85">
          {b.nim} · {b.prodi} · {b.periode}
        </p>
        <h1 className="mt-1 text-2xl font-extrabold">{pemilik ? "Daftar Immersion" : `Berkas ${b.mahasiswa}`}</h1>
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <StatusBadge status={b.status} label={b.status_label} />
          {p?.skema && <span className="text-sm font-semibold text-white">Skema {p.skema}</span>}
        </div>
        <Stepper tahap={b.tahap} latar="gelap" className="mt-5" />
      </header>

      {p?.alasan_pengembalian && (
        <div role="alert" className="flex items-start gap-3 rounded-kartu border border-amber-300 bg-amber-50 p-4">
          <TriangleAlert className="mt-0.5 size-5 shrink-0 text-warning" aria-hidden="true" />
          <div>
            <p className="font-bold text-warning">Berkas dikembalikan untuk revisi</p>
            <p className="mt-0.5 text-sm text-text">{p.alasan_pengembalian}</p>
            <p className="mt-1 text-sm text-text-muted">
              {pemilik ? "Perbaiki sesuai catatan di atas, lalu ajukan kembali." : "Menunggu mahasiswa memperbaiki dan mengajukan kembali."}
            </p>
            {p.tenggat_revisi && (
              <p className="mt-1 text-sm font-semibold text-text">
                Batas ajukan ulang: {formatTanggal(p.tenggat_revisi)} pukul 23.59 WIB, atau sebelumnya bila pendaftaran ditutup. Lewat itu berkas kedaluwarsa.
              </p>
            )}
          </div>
        </div>
      )}

      {p?.alasan_penolakan && (
        <div role="alert" className="flex items-start gap-3 rounded-kartu border border-red-300 bg-red-50 p-4">
          <CircleX className="mt-0.5 size-5 shrink-0 text-danger" aria-hidden="true" />
          <div>
            <p className="font-bold text-danger">Berkas ditolak</p>
            <p className="mt-0.5 whitespace-pre-line text-sm text-text">{p.alasan_penolakan}</p>
            <p className="mt-1 text-sm text-text-muted">
              Berkas berstatus Tidak Lolos untuk periode ini.{" "}
              {pemilik ? "Anda bisa mendaftar lagi pada periode berikutnya dengan berkas baru." : "Mahasiswa bisa mendaftar lagi pada periode berikutnya."}
            </p>
          </div>
        </div>
      )}

      {!p ? (
        <Card>
          <CardBody>
            <p className="text-sm text-text-muted">Peran Anda tidak mencakup data pendaftaran mahasiswa pada berkas ini.</p>
          </CardBody>
        </Card>
      ) : (
        <>
          <div className="grid gap-6 lg:grid-cols-2 lg:items-start">
            <KartuAkademik d={{ nim: b.nim, nama: b.mahasiswa, prodi: b.prodi, ...p.akademik }} />
            <Eligibilitas hasil={p.eligibilitas} langsung={p.eligibilitas_langsung} dicekPada={p.eligibilitas_dicek_pada} />
          </div>
          {bolehUbah ? <FormPendaftaran b={b} p={p} isian={isian} /> : <RingkasIsian p={p} />}
          <DokumenBerkas berkasId={b.id} dokumen={p.dokumen_wajib} boleh={bolehUbah} />
        </>
      )}

      {pemilik && (b.status === "eligible" || b.status === "matching") && <KartuPreferensi berkasId={b.id} />}
      {biro && b.status === "matching" && <PanelMatching berkasId={b.id} />}
      {b.status === "diterima_mitra" && (biro || punya("kaprodi")) && <KartuPenempatan berkasId={b.id} kaprodi={punya("kaprodi")} kepala={punya("kepala_biro_immersion")} />}
      {bolehLihatLa && STATUS_DENGAN_LA.has(b.status) && <KartuLa berkasId={b.id} bolehAmandemen={punya("staf_biro_immersion") && b.status === "la_lengkap"} />}

      {aksi.length > 0 && (
        <Card aria-labelledby="judul-tindakan">
          <CardHeader id="judul-tindakan" judul="Tindakan" deskripsi={bolehUbah ? "Ajukan setelah semua syarat dan dokumen terpenuhi." : "Tindakan yang dapat Anda lakukan pada berkas ini."} />
          <CardBody className="flex flex-col gap-4">
            {kurang.length > 0 && (
              <div className="rounded-lg bg-surface p-3">
                <p className="flex items-center gap-2 text-sm font-semibold text-text">
                  <ListChecks className="size-4 text-primary" aria-hidden="true" />
                  Yang masih perlu dilengkapi sebelum mengajukan
                </p>
                <ul id="daftar-kurang" className="mt-2 list-disc pl-6 text-sm text-text">
                  {kurang.map((k) => (
                    <li key={k}>{k}</li>
                  ))}
                </ul>
              </div>
            )}
            {galatSimpan && (
              <p role="alert" className="text-sm font-medium text-danger">
                {galatSimpan}
              </p>
            )}
            <div className="flex flex-wrap gap-2">
              {aksi.map((a) => (
                <Button
                  key={a.aksi}
                  varian={a.aksi === utama ? "primary" : "outline"}
                  disabled={a.aksi === "ajukan" && kurang.length > 0}
                  aria-describedby={a.aksi === "ajukan" && kurang.length > 0 ? "daftar-kurang" : undefined}
                  onClick={() => void klikAksi(a)}
                >
                  {labelAksi(a.aksi)}
                </Button>
              ))}
            </div>
          </CardBody>
        </Card>
      )}

      {terpilih && (
        <DialogAksi
          tugas={{ berkas_id: b.id, mahasiswa: b.mahasiswa, nim: b.nim, status_label: b.status_label }}
          aksi={terpilih}
          onTutup={() => setTerpilih(null)}
        />
      )}
    </div>
  );
}
