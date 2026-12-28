import * as Tabs from "@radix-ui/react-tabs";
import { ClipboardList, QrCode } from "lucide-react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { usePendaftaranSaya } from "../../api/pendaftaran";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { cn } from "../../lib/cn";
import { pesanGalat } from "../../lib/galat";
import { DaftarBerkas } from "../berkas/DaftarBerkas";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { TabPresensi } from "../presensi/TabPresensi";
import { HalamanPemeriksa } from "./HalamanPemeriksa";
import { TabLaporan } from "./TabLaporan";
import { TabLogbook } from "./TabLogbook";

const KELAS_TAB =
  "min-h-11 flex-1 whitespace-nowrap rounded-lg px-3 py-2 text-[15px] font-semibold text-text-muted transition-colors " +
  "data-[state=active]:bg-card data-[state=active]:text-primary data-[state=active]:shadow-kartu";

type TabPelaksanaan = "logbook" | "laporan" | "presensi";

function HalamanMahasiswa({ tabAwal }: { tabAwal: TabPelaksanaan }) {
  const pend = usePendaftaranSaya(true);
  const berkasId = pend.data?.berkas_id ?? undefined;
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Pelaksanaan</h1>
      <p className="mb-4 text-sm text-text-muted">Logbook mingguan, laporan berkala, dan presensi selama Immersion.</p>
      {pend.isPending ? (
        <p className="text-sm text-text-muted">Memuat…</p>
      ) : pend.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(pend.error)}
        </p>
      ) : !berkasId ? (
        <Card>
          <CardBody>
            <EmptyState
              ikon={ClipboardList}
              judul="Anda belum punya berkas"
              deskripsi="Logbook dan laporan diisi setelah berkas Anda sampai tahap pelaksanaan. Mulai pendaftaran di Berkas Saya."
              aksi={
                <Link to="/modul/berkas" className={kelasButton("primary")}>
                  Buka Berkas Saya
                </Link>
              }
            />
          </CardBody>
        </Card>
      ) : (
        <Tabs.Root defaultValue={tabAwal} className="flex flex-col gap-4">
          <Tabs.List aria-label="Pelaksanaan" className={cn("flex flex-wrap gap-1 rounded-xl bg-surface p-1")}>
            <Tabs.Trigger value="logbook" className={KELAS_TAB}>
              Logbook
            </Tabs.Trigger>
            <Tabs.Trigger value="laporan" className={KELAS_TAB}>
              Laporan
            </Tabs.Trigger>
            <Tabs.Trigger value="presensi" className={KELAS_TAB}>
              Presensi
            </Tabs.Trigger>
          </Tabs.List>
          <Tabs.Content value="logbook" className="outline-none">
            <TabLogbook berkasId={berkasId} />
          </Tabs.Content>
          <Tabs.Content value="laporan" className="outline-none">
            <TabLaporan berkasId={berkasId} />
          </Tabs.Content>
          <Tabs.Content value="presensi" className="outline-none">
            <TabPresensi berkasId={berkasId} />
          </Tabs.Content>
        </Tabs.Root>
      )}
    </div>
  );
}

/** Pemantauan bagi Biro Immersion, Kaprodi, dan PIC Mitra. PIC hanya melihat jumlahnya, isinya tetap tertutup (aturan server). */
function Pemantauan({ judul }: { judul: boolean }) {
  return (
    <div className="flex flex-col gap-4">
      {judul && <h1 className="text-2xl font-extrabold text-navy">Pelaksanaan</h1>}
      <DaftarBerkas varian="pelaksanaan" />
    </div>
  );
}

/**
 * Modul Pelaksanaan. Mahasiswa mengisi logbook dan mengunggah laporan; Mentor Mitra dan Dosen Pembimbing memeriksa lewat
 * antrean; Biro Immersion, Kaprodi, dan PIC Mitra hanya memantau, tanpa tombol persetujuan.
 */
export function HalamanPelaksanaan({ tabAwal = "logbook" }: { tabAwal?: TabPelaksanaan }) {
  const saya = useSaya();
  if (saya.isPending) return <p className="text-sm text-text-muted">Memuat…</p>;
  if (punyaPeran(saya.data, "mahasiswa")) return <HalamanMahasiswa tabAwal={tabAwal} />;
  const pemeriksa = punyaPeran(saya.data, "mentor_mitra", "dosen_pembimbing");
  const pemantau = punyaPeran(saya.data, "staf_biro_immersion", "kepala_biro_immersion", "kaprodi", "pic_mitra");
  if (!pemeriksa && !pemantau) return <HalamanModul kode="pelaksanaan" />;
  return (
    <div className="flex flex-col gap-6">
      {punyaPeran(saya.data, "mentor_mitra", "pic_mitra") && (
        <Link to="/modul/presensi/kode" className={kelasButton("outline", "w-full sm:w-auto sm:self-start")}>
          <QrCode className="size-4" aria-hidden="true" />
          Tampilkan kode absen
        </Link>
      )}
      {pemeriksa && <HalamanPemeriksa />}
      {pemantau && <Pemantauan judul={!pemeriksa} />}
    </div>
  );
}
