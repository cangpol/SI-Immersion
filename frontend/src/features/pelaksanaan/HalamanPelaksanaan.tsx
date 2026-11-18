import * as Tabs from "@radix-ui/react-tabs";
import { ClipboardList } from "lucide-react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { usePendaftaranSaya } from "../../api/pendaftaran";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { cn } from "../../lib/cn";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { TabPresensi } from "../presensi/TabPresensi";
import { HalamanPemeriksa } from "./HalamanPemeriksa";
import { TabLaporan } from "./TabLaporan";
import { TabLogbook } from "./TabLogbook";

const KELAS_TAB =
  "min-h-11 flex-1 whitespace-nowrap rounded-lg px-3 py-2 text-[15px] font-semibold text-text-muted transition-colors " +
  "data-[state=active]:bg-card data-[state=active]:text-primary data-[state=active]:shadow-kartu";

function HalamanMahasiswa() {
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
        <Tabs.Root defaultValue="logbook" className="flex flex-col gap-4">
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

/**
 * Modul Pelaksanaan. Mahasiswa mengisi logbook dan mengunggah laporan; Mentor Mitra dan Dosen Pembimbing memeriksa lewat antrean.
 * Peran lain (Biro, Kaprodi, dan seterusnya) masih melihat tempat sementara, supaya tidak ada jalur ganda.
 */
export function HalamanPelaksanaan() {
  const saya = useSaya();
  if (saya.isPending) return <p className="text-sm text-text-muted">Memuat…</p>;
  const mahasiswa = saya.data?.peran.some((p) => p.peran === "mahasiswa") ?? false;
  const pemeriksa = saya.data?.peran.some((p) => p.peran === "mentor_mitra" || p.peran === "dosen_pembimbing") ?? false;
  if (mahasiswa) return <HalamanMahasiswa />;
  return pemeriksa ? <HalamanPemeriksa /> : <HalamanModul kode="pelaksanaan" />;
}
