import { Award, CircleCheck, ScrollText, Users, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useIndikatorPeriode, type IndikatorPeriode, type Rasio } from "../../api/laporan";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { punyaPeran } from "../monitoring/peran";
import { TabelBatang } from "../outcome/TabelBatang";
import { kelasButton } from "../../components/ui/Button";
import { KartuAngka, type WarnaKartuAngka } from "../../components/ui/KartuAngka";
import { RangkaDashboard, Topik } from "./KartuDashboard";

export type VarianDashboard = "Pimpinan" | "Mutu";

const KOSONG = "Belum ada data";

function Ubin({ label, nilai, catatan, ikon, warna }: { label: string; nilai: ReactNode; catatan?: string; ikon?: LucideIcon; warna?: WarnaKartuAngka }) {
  if (ikon) return <KartuAngka label={label} nilai={nilai} catatan={catatan} ikon={ikon} warna={warna} />;
  return (
    <div className="relative overflow-hidden rounded-xl border border-border bg-card p-3 pt-4">
      <span aria-hidden="true" className="gradasi-tombol absolute inset-x-0 top-0 h-1" />
      <dt className="text-sm text-text-muted">{label}</dt>
      <dd className="mt-1">
        <span className="font-judul text-2xl font-extrabold text-navy">{nilai}</span>
        {catatan && <span className="mt-0.5 block text-sm text-text-muted">{catatan}</span>}
      </dd>
    </div>
  );
}

const persen = (r: Rasio) => (r.persen == null ? KOSONG : `${formatDesimal(r.persen, 1)}%`);
const dari = (r: Rasio) => (r.penyebut === 0 ? undefined : `${r.pembilang} dari ${r.penyebut}`);

function UbinSurvei({ label, k }: { label: string; k: { responden: number; minimal: number; cukup: boolean; rata?: number | null } }) {
  return (
    <Ubin
      label={label}
      nilai={k.cukup && k.rata != null ? `${formatDesimal(k.rata)} dari 5` : KOSONG}
      catatan={k.cukup ? `${k.responden} responden` : `Belum cukup responden (${k.responden} dari minimal ${k.minimal}); hasil disembunyikan.`}
    />
  );
}

function Indikator({ d, varian }: { d: IndikatorPeriode; varian: VarianDashboard }) {
  const maks = Math.max(1, ...d.peserta.map((p) => p.jumlah));
  const t = d.tindakan;
  const totalTindakan = t ? t.terbuka + t.dikerjakan + t.selesai + t.ditolak : 0;
  return (
    <>
      {d.cakupan === "terbatas" && <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text md:col-span-2">Angka di bawah hanya untuk prodi atau fakultas Anda.</p>}
      <Topik judul="Pantau indikator utama periode ini" catatan="Dihitung langsung dari data operasional; indikator tanpa data tampil sebagai belum ada data, bukan 0%." lebar>
      <dl aria-label="Indikator utama" className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {varian === "Pimpinan" && <Ubin label="Peserta" nilai={d.total_peserta} catatan="Berkas yang sudah atau sedang menjalani pelaksanaan" ikon={Users} warna="biru" />}
        {varian === "Pimpinan" && <Ubin label="Tingkat penyelesaian" nilai={persen(d.penyelesaian)} catatan={dari(d.penyelesaian)} ikon={CircleCheck} warna="langit" />}
        <Ubin label="Rekognisi penuh 40 SKS" nilai={persen(d.rekognisi_penuh)} catatan={dari(d.rekognisi_penuh)} ikon={Award} warna={varian === "Pimpinan" ? "kuning" : "biru"} />
        <Ubin label="Logbook tepat waktu" nilai={persen(d.logbook_tepat_waktu)} catatan={dari(d.logbook_tepat_waktu)} ikon={varian === "Mutu" ? ScrollText : undefined} warna="langit" />
        {varian === "Pimpinan" && (
          <Ubin label="Median pendaftaran sampai LA ditandatangani" nilai={d.median_hari_ke_la.hari == null ? KOSONG : `${formatDesimal(d.median_hari_ke_la.hari, 1)} hari`} catatan={d.median_hari_ke_la.berkas > 0 ? `Dari ${d.median_hari_ke_la.berkas} berkas` : undefined} />
        )}
        {varian === "Pimpinan" && (
          <Ubin
            label="Kasus"
            nilai={`${d.kasus.dibuka} dibuka`}
            catatan={d.kasus.selesai > 0 ? `${d.kasus.selesai} selesai, rata-rata ${formatDesimal(d.kasus.rata_hari_selesai ?? 0, 1)} hari` : "Belum ada yang selesai"}
          />
        )}
        <UbinSurvei label="Kepuasan mahasiswa" k={d.kepuasan_mahasiswa} />
        <UbinSurvei label="Kepuasan mitra" k={d.kepuasan_mitra} />
        <Ubin
          label="Lulusan bekerja atau lanjut studi"
          nilai={d.tracer.cukup && d.tracer.persen != null ? `${formatDesimal(d.tracer.persen, 1)}%` : KOSONG}
          catatan={d.tracer.cukup ? `${d.tracer.responden} responden tracer` : `Belum cukup responden (${d.tracer.responden} dari minimal ${d.tracer.minimal}); hasil disembunyikan.`}
        />
      </dl>
      </Topik>

      {varian === "Pimpinan" && (
        <>
          <Topik judul="Cek berkas yang lolos tiap gate">
            <TabelBatang
              keterangan="Persentase berkas yang lolos tiap gate pada paket yang sudah ditetapkan"
              kolomLabel="Gate"
              kolomNilai="Lolos"
              baris={d.gate.map((g) => ({ label: g.jenis === "eligibility" ? "Gate Eligibility" : "Gate Placement", nilai: g.lolos.persen ?? null, teks: `${formatDesimal(g.lolos.persen ?? 0, 1)}% (${g.lolos.pembilang} dari ${g.lolos.penyebut}, ${g.paket} paket)` }))}
            />
          </Topik>
          <Topik judul="Lihat peserta per skema dan fakultas">
            {d.peserta.length === 0 ? (
              <p className="text-sm text-text-muted">Belum ada peserta yang menjalani pelaksanaan pada periode ini.</p>
            ) : (
              <TabelBatang keterangan="Jumlah peserta per skema dan fakultas" kolomLabel="Skema dan fakultas" kolomNilai="Peserta" maks={maks} baris={d.peserta.map((p) => ({ label: `${p.skema} · ${p.fakultas}`, nilai: p.jumlah, teks: String(p.jumlah) }))} />
            )}
          </Topik>
        </>
      )}

      {varian === "Mutu" && t && (
        <Topik judul="Tindak lanjuti perbaikan periode ini" lebar>
          {totalTindakan === 0 ? (
            <p className="text-sm text-text-muted">Belum ada tindakan perbaikan. LPM membuatnya dari evaluasi PPEPP di halaman Outcome.</p>
          ) : (
            <TabelBatang
              keterangan="Jumlah tindakan perbaikan per status"
              kolomLabel="Status"
              kolomNilai="Tindakan"
              maks={Math.max(1, totalTindakan)}
              baris={[
                { label: "Terbuka", nilai: t.terbuka, teks: String(t.terbuka) },
                { label: "Dikerjakan", nilai: t.dikerjakan, teks: String(t.dikerjakan) },
                { label: "Selesai", nilai: t.selesai, teks: String(t.selesai) },
                { label: "Ditolak", nilai: t.ditolak, teks: String(t.ditolak) },
                { label: "Lewat tenggat", nilai: t.lewat_tenggat, teks: String(t.lewat_tenggat) },
              ]}
            />
          )}
        </Topik>
      )}
      {varian === "Mutu" && (
        <Topik
          judul="Telusuri ketercapaian CPL dan evaluasi PPEPP"
          catatan="Ketercapaian CPL, hasil survei per pertanyaan, dan evaluasi PPEPP ada di halaman Outcome."
          lebar
          aksi={
            <Link to="/modul/outcome" className={kelasButton("primary", "w-full sm:w-auto")}>
              Buka halaman Outcome
            </Link>
          }
        >
          {null}
        </Topik>
      )}
    </>
  );
}

function IsiIndikator({ periodeId, varian }: { periodeId: string; varian: VarianDashboard }) {
  const indikator = useIndikatorPeriode(periodeId);
  if (indikator.isPending)
    return (
      <p className="text-sm text-text-muted md:col-span-2" role="status">
        Memuat indikator…
      </p>
    );
  if (indikator.isError)
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger md:col-span-2">
        {pesanGalat(indikator.error)}
      </p>
    );
  return <Indikator d={indikator.data} varian={varian} />;
}

/** Dashboard Pimpinan dan Mutu: indikator utama satu periode. Angka dari server, disaring cakupan peran. */
export function DashboardIndikator({ varian }: { varian: VarianDashboard }) {
  const saya = useSaya();
  // Hanya petunjuk tampilan: server menolak laporan PPEPP bagi Dekan dan Kaprodi walau tautannya dibuka.
  const baca = punyaPeran(saya.data, "lpm", "staf_biro_immersion", "kepala_biro_immersion", "wr_akademik", "rektor");
  return (
    <RangkaDashboard
      nama={`Dashboard ${varian}`}
      judul={varian === "Pimpinan" ? "Pantau capaian program untuk keputusan pimpinan" : "Pantau mutu dan tindak lanjut perbaikan"}
      unduh={baca ? ["rekap_periode", "akreditasi", "ppepp"] : ["rekap_periode", "akreditasi"]}
    >
      {(periodeId) => <IsiIndikator periodeId={periodeId} varian={varian} />}
    </RangkaDashboard>
  );
}
