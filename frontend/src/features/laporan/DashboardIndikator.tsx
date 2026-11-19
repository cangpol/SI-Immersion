import { ChartNoAxesColumn } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useIndikatorPeriode, type IndikatorPeriode, type Rasio } from "../../api/laporan";
import { usePeriode } from "../../api/program";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { TabelBatang } from "../outcome/TabelBatang";

export type VarianDashboard = "Pimpinan" | "Mutu";

const KOSONG = "Belum ada data";

function Ubin({ label, nilai, catatan }: { label: string; nilai: ReactNode; catatan?: string }) {
  return (
    <div className="rounded-lg border border-border bg-card p-3">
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
    <div className="flex flex-col gap-5">
      {d.cakupan === "terbatas" && <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text">Angka di bawah hanya untuk prodi atau fakultas Anda.</p>}
      <dl aria-label="Indikator utama" className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {varian === "Pimpinan" && <Ubin label="Peserta" nilai={d.total_peserta} catatan="Berkas yang sudah atau sedang menjalani pelaksanaan" />}
        {varian === "Pimpinan" && <Ubin label="Tingkat penyelesaian" nilai={persen(d.penyelesaian)} catatan={dari(d.penyelesaian)} />}
        <Ubin label="Rekognisi penuh 40 SKS" nilai={persen(d.rekognisi_penuh)} catatan={dari(d.rekognisi_penuh)} />
        <Ubin label="Logbook tepat waktu" nilai={persen(d.logbook_tepat_waktu)} catatan={dari(d.logbook_tepat_waktu)} />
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

      {varian === "Pimpinan" && (
        <>
          <section aria-label="Berkas lolos tiap gate">
            <h3 className="mb-2 font-judul text-base font-bold text-text">Berkas lolos tiap gate</h3>
            <TabelBatang
              keterangan="Persentase berkas yang lolos tiap gate pada paket yang sudah ditetapkan"
              kolomLabel="Gate"
              kolomNilai="Lolos"
              baris={d.gate.map((g) => ({ label: g.jenis === "eligibility" ? "Gate Eligibility" : "Gate Placement", nilai: g.lolos.persen ?? null, teks: `${formatDesimal(g.lolos.persen ?? 0, 1)}% (${g.lolos.pembilang} dari ${g.lolos.penyebut}, ${g.paket} paket)` }))}
            />
          </section>
          <section aria-label="Peserta per skema dan fakultas">
            <h3 className="mb-2 font-judul text-base font-bold text-text">Peserta per skema dan fakultas</h3>
            {d.peserta.length === 0 ? (
              <p className="text-sm text-text-muted">Belum ada peserta yang menjalani pelaksanaan pada periode ini.</p>
            ) : (
              <TabelBatang keterangan="Jumlah peserta per skema dan fakultas" kolomLabel="Skema dan fakultas" kolomNilai="Peserta" maks={maks} baris={d.peserta.map((p) => ({ label: `${p.skema} · ${p.fakultas}`, nilai: p.jumlah, teks: String(p.jumlah) }))} />
            )}
          </section>
        </>
      )}

      {varian === "Mutu" && t && (
        <section aria-label="Status tindakan perbaikan">
          <h3 className="mb-2 font-judul text-base font-bold text-text">Tindakan perbaikan periode ini</h3>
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
        </section>
      )}
      {varian === "Mutu" && (
        <p className="text-sm text-text-muted">
          Ketercapaian CPL, hasil survei per pertanyaan, dan evaluasi PPEPP ada di{" "}
          <Link to="/modul/outcome" className="font-semibold text-primary underline">
            halaman Outcome
          </Link>
          .
        </p>
      )}
    </div>
  );
}

/** Dashboard Pimpinan dan Mutu: indikator utama satu periode. Angka dari server, disaring cakupan peran. */
export function DashboardIndikator({ varian }: { varian: VarianDashboard }) {
  const periode = usePeriode();
  const [dipilih, setDipilih] = useState("");
  const terpilih = periode.data?.find((p) => p.id === dipilih) ?? periode.data?.[0];
  const indikator = useIndikatorPeriode(terpilih?.id);
  return (
    <Card aria-labelledby="judul-dashboard" className="lg:col-span-2">
      <CardHeader id="judul-dashboard" judul={`Dashboard ${varian}`} deskripsi="Dihitung langsung dari data operasional; indikator tanpa data tampil sebagai belum ada data, bukan 0%." />
      <CardBody className="flex flex-col gap-4">
        {periode.isPending ? (
          <p className="text-sm text-text-muted">Memuat periode…</p>
        ) : !terpilih ? (
          <EmptyState ikon={ChartNoAxesColumn} judul="Belum ada periode" deskripsi="Indikator dihitung per periode. Periode dibuat Biro Immersion di modul Program." />
        ) : (
          <>
            <div className="w-full sm:w-80">
              <FormField label="Periode (dashboard)">
                {(p) => (
                  <Select {...p} value={terpilih.id} onChange={(e) => setDipilih(e.target.value)}>
                    {periode.data?.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            {indikator.isPending ? (
              <p className="text-sm text-text-muted" role="status">
                Memuat indikator…
              </p>
            ) : indikator.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(indikator.error)}
              </p>
            ) : (
              <Indikator d={indikator.data} varian={varian} />
            )}
          </>
        )}
      </CardBody>
    </Card>
  );
}
