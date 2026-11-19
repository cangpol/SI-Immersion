import { CircleCheck } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { usePeringatan, type PeringatanDto } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { DialogBukaKasus } from "./DialogBukaKasus";
import { DialogJadwalkan } from "./DialogJadwalkan";
import { LencanaPeringatan } from "./lencana";
import { NavMonitoring } from "./NavMonitoring";
import { punyaPeran } from "./peran";

function angka(p: PeringatanDto): string {
  if (p.jenis === "kehadiran_rendah") return `${formatDesimal(p.nilai, 1)}% (ambang ${p.ambang}%)`;
  if (p.jenis === "nilai_formatif_rendah") return `${formatDesimal(p.nilai, 0)} (ambang ${p.ambang})`;
  return `${formatDesimal(p.nilai, 0)} logbook (ambang ${p.ambang})`;
}

/**
 * Peringatan dini yang berlaku sekarang, dihitung server dari logbook, progress report, dan presensi. Peringatan hilang
 * sendiri begitu keadaan membaik. Tindak lanjutnya: buka kasus atau jadwalkan kunjungan.
 */
export function HalamanPeringatan() {
  const saya = useSaya();
  const peringatan = usePeringatan();
  const [kasus, setKasus] = useState<PeringatanDto | null>(null);
  const [kunjungan, setKunjungan] = useState<PeringatanDto | null>(null);
  const bisaKasus = punyaPeran(saya.data, "dosen_pembimbing", "staf_biro_immersion", "kepala_biro_immersion");
  const staf = punyaPeran(saya.data, "staf_biro_immersion");

  if (saya.data && !saya.data.menu.includes("monitoring")) return <HalamanModul kode="monitoring" />;

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Monitoring</h1>
      <p className="mb-4 text-sm text-text-muted">Kasus, kunjungan, dan peringatan dini selama pelaksanaan Immersion.</p>
      <NavMonitoring />
      {peringatan.isPending ? (
        <p className="text-sm text-text-muted">Memuat peringatan…</p>
      ) : peringatan.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(peringatan.error)}
        </p>
      ) : peringatan.data.length === 0 ? (
        <Card>
          <CardBody>
            <EmptyState
              ikon={CircleCheck}
              judul="Tidak ada peringatan dini"
              deskripsi="Peringatan muncul bila mahasiswa tertinggal logbook, nilai formatif dari Mentor rendah, atau kehadiran di bawah ambang periode. Ambangnya dapat dilihat di tab Ambang periode."
              aksi={
                <Link to="/modul/monitoring/pengaturan" className={kelasButton("outline")}>
                  Lihat ambang periode
                </Link>
              }
            />
          </CardBody>
        </Card>
      ) : (
        <div className="flex flex-col gap-3">
          <p className="text-sm text-text-muted">
            {peringatan.data.length} peringatan berlaku. Peringatan hilang sendiri begitu keadaannya membaik; tidak perlu ditutup manual.
          </p>
          <ul className="flex flex-col gap-3" aria-label="Peringatan dini">
            {peringatan.data.map((p) => (
              <li key={`${p.berkas_id}:${p.jenis}`}>
                <Card className="flex flex-col gap-2 p-4">
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div>
                      <h2 className="text-base font-bold text-text">
                        {p.mahasiswa} <span className="font-normal text-text-muted">({p.nim})</span>
                      </h2>
                      <p className="text-sm text-text-muted">{p.prodi}</p>
                    </div>
                    <LencanaPeringatan jenis={p.jenis} />
                  </div>
                  <p className="text-sm font-semibold text-text">{angka(p)}</p>
                  <p className="text-sm text-text">{p.keterangan}</p>
                  <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                    {bisaKasus && <Button onClick={() => setKasus(p)}>Buka kasus</Button>}
                    {staf && (
                      <Button varian="outline" onClick={() => setKunjungan(p)}>
                        Jadwalkan kunjungan
                      </Button>
                    )}
                    {p.jenis === "nilai_formatif_rendah" && (
                      <Link to={`/modul/monitoring/progress-report/${p.berkas_id}`} className={kelasButton("outline")}>
                        Lihat progress report
                      </Link>
                    )}
                    {p.jenis === "kehadiran_rendah" && (
                      <Link to={`/modul/pelaksanaan/kehadiran/${p.berkas_id}`} className={kelasButton("outline")}>
                        Lihat kehadiran
                      </Link>
                    )}
                  </div>
                </Card>
              </li>
            ))}
          </ul>
        </div>
      )}
      {kasus && <DialogBukaKasus berkasId={kasus.berkas_id} mahasiswa={kasus.mahasiswa} onTutup={() => setKasus(null)} />}
      {kunjungan && <DialogJadwalkan berkasId={kunjungan.berkas_id} nama={kunjungan.mahasiswa} onTutup={() => setKunjungan(null)} />}
    </div>
  );
}
