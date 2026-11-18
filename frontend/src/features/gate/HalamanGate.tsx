import * as Tabs from "@radix-ui/react-tabs";
import { DoorClosed, Landmark, Plus } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useDaftarPaket, type RingkasanPaket } from "../../api/gate";
import { useSaya } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { cn } from "../../lib/cn";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import type { Peran } from "../../lib/peran";
import { DialogSusunPaket } from "./DialogSusunPaket";
import { LABEL_GATE, LencanaPaket, pemilikLangkah } from "./lencana";
import { TabPenetap } from "./TabPenetap";

type HasilSusun = components["schemas"]["HasilSusun"];

const PERAN_GATE: Peran[] = ["staf_biro_immersion", "kepala_biro_immersion", "dekan", "wr_akademik", "rektor"];

const KELAS_TAB =
  "min-h-11 flex-1 whitespace-nowrap rounded-lg px-3 py-2 text-[15px] font-semibold text-text-muted transition-colors " +
  "data-[state=active]:bg-card data-[state=active]:text-primary data-[state=active]:shadow-kartu";

function BarisPaket({ p, menungguSaya }: { p: RingkasanPaket; menungguSaya: boolean }) {
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-4 sm:px-6">
      <div className="min-w-0">
        <p className="font-semibold text-text">
          {LABEL_GATE[p.jenis]} · {p.periode}
          {p.susulan ? " (susulan)" : ""}
        </p>
        <p className="text-sm text-text-muted">
          {p.jumlah_berkas} berkas · disusun {p.disusun_oleh}, {formatTanggalJam(p.disusun_pada)}
          {p.nomor_sk ? ` · ${p.nomor_sk}` : ""}
        </p>
      </div>
      <div className="flex flex-wrap items-center gap-3">
        {menungguSaya && <span className="rounded-full bg-amber-50 px-2.5 py-1 text-sm font-semibold text-warning">Menunggu Anda</span>}
        <LencanaPaket status={p.status} />
        <Link
          to={`/modul/gate/paket/${p.id}`}
          className={kelasButton("outline")}
          aria-label={`Buka paket ${LABEL_GATE[p.jenis]} ${p.periode}${p.susulan ? " susulan" : ""}, ${p.status}`}
        >
          Buka
        </Link>
      </div>
    </li>
  );
}

/** Hasil penyusunan: berkas yang belum memenuhi kriteria tidak masuk paket, lengkap dengan semua alasannya. */
function HasilPenyusunan({ hasil, onTutup }: { hasil: HasilSusun; onTutup: () => void }) {
  const p = hasil.paket;
  return (
    <Card aria-labelledby="judul-hasil">
      <CardHeader id="judul-hasil" judul="Paket disusun" deskripsi={`${LABEL_GATE[p.jenis]} · ${p.periode}: ${p.jumlah_berkas} berkas masuk paket.`} />
      <CardBody className="flex flex-col gap-4">
        {hasil.tidak_layak.length > 0 ? (
          <div>
            <h3 className="text-base font-bold text-text">Belum masuk paket ({hasil.tidak_layak.length})</h3>
            <p className="text-sm text-text-muted">Selesaikan langkah yang kurang, lalu paket susulan dapat memuatnya.</p>
            <ul className="mt-2 flex flex-col gap-2" aria-label="Berkas belum masuk paket">
              {hasil.tidak_layak.map((b) => (
                <li key={b.berkas_id} className="rounded-lg border border-border p-3 text-sm">
                  <p className="font-semibold text-text">
                    {b.mahasiswa} <span className="font-normal text-text-muted">({b.nim})</span>
                  </p>
                  <ul className="mt-1 list-disc pl-5 text-text-muted">
                    {b.alasan.map((a) => (
                      <li key={a}>{a}</li>
                    ))}
                  </ul>
                </li>
              ))}
            </ul>
          </div>
        ) : (
          <p className="text-sm text-text-muted">Semua berkas periode ini yang berada sebelum gate memenuhi kriteria dan masuk paket.</p>
        )}
        <div className="flex flex-wrap gap-3">
          <Link to={`/modul/gate/paket/${p.id}`} className={kelasButton("primary")}>
            Buka paket
          </Link>
          <Button varian="outline" onClick={onTutup}>
            Tutup
          </Button>
        </div>
      </CardBody>
    </Card>
  );
}

function TabPaket({ biro, punya }: { biro: boolean; punya: (peran: Peran) => boolean }) {
  const q = useDaftarPaket();
  const [dialog, setDialog] = useState(false);
  const [hasil, setHasil] = useState<HasilSusun | null>(null);
  const menunggu = (p: RingkasanPaket) => {
    const pemilik = pemilikLangkah(p.status, p.peran_penetap);
    return pemilik?.some((peran) => punya(peran)) ?? false;
  };

  return (
    <div className="flex flex-col gap-4">
      {hasil && <HasilPenyusunan hasil={hasil} onTutup={() => setHasil(null)} />}
      <Card aria-labelledby="judul-paket-daftar">
        <CardHeader
          id="judul-paket-daftar"
          judul="Paket gate"
          deskripsi="Keputusan pimpinan per periode, bukan per mahasiswa."
          aksi={
            biro ? (
              <Button onClick={() => setDialog(true)}>
                <Plus className="size-4" aria-hidden="true" />
                Susun paket
              </Button>
            ) : undefined
          }
        />
        {q.isPending ? (
          <CardBody>
            <p role="status" className="text-sm text-text-muted">
              Memuat paket…
            </p>
          </CardBody>
        ) : q.isError ? (
          <CardBody>
            <p role="alert" className="text-sm font-medium text-danger">
              {pesanGalat(q.error)}
            </p>
          </CardBody>
        ) : q.data.paket.length === 0 ? (
          <EmptyState
            ikon={Landmark}
            judul="Belum ada paket gate"
            deskripsi={
              biro
                ? "Susun paket gate dari berkas yang memenuhi kriteria. Daftar nama disusun otomatis oleh sistem."
                : "Paket muncul di sini setelah Biro Immersion menyusun dan mengajukannya."
            }
          />
        ) : (
          <ul aria-label="Daftar paket gate" className="divide-y divide-border">
            {q.data.paket.map((p) => (
              <BarisPaket key={p.id} p={p} menungguSaya={menunggu(p)} />
            ))}
          </ul>
        )}
      </Card>
      {dialog && (
        <DialogSusunPaket
          onTutup={() => setDialog(false)}
          onSelesai={(h) => {
            setHasil(h);
            setDialog(false);
          }}
        />
      )}
    </div>
  );
}

/**
 * `/modul/gate`: paket gate (Eligibility dan Placement) dan penetapnya. Biro menyusun dan mengajukan, Dekan memberi
 * catatan, WR Akademik meninjau, dan penetap (Rektor atau WR Akademik) memutuskan. Server memeriksa peran dan urutan.
 */
export function HalamanGate() {
  const saya = useSaya();
  if (saya.isPending) return null;
  const peran = new Set<string>(saya.data?.peran.map((p) => p.peran));
  const punya = (p: Peran) => peran.has(p);
  const diizinkan = (saya.data?.menu.includes("gate") ?? false) && PERAN_GATE.some(punya);
  const biro = punya("staf_biro_immersion") || punya("kepala_biro_immersion");

  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-extrabold text-navy">{diizinkan ? "Gate" : "Halaman tidak tersedia"}</h1>
      {diizinkan ? (
        <Tabs.Root defaultValue="paket" className="flex flex-col gap-4">
          <Tabs.List aria-label="Gate" className={cn("flex flex-wrap gap-1 rounded-xl bg-surface p-1")}>
            <Tabs.Trigger value="paket" className={KELAS_TAB}>
              Paket
            </Tabs.Trigger>
            <Tabs.Trigger value="penetap" className={KELAS_TAB}>
              Penetap gate
            </Tabs.Trigger>
          </Tabs.List>
          <Tabs.Content value="paket" className="outline-none">
            <TabPaket biro={biro} punya={punya} />
          </Tabs.Content>
          <Tabs.Content value="penetap" className="outline-none">
            <TabPenetap rektor={punya("rektor")} />
          </Tabs.Content>
        </Tabs.Root>
      ) : (
        <Card>
          <EmptyState
            ikon={DoorClosed}
            judul="Anda tidak memiliki akses ke halaman ini"
            deskripsi="Peran Anda tidak mencakup modul Gate. Bila seharusnya Anda memilikinya, hubungi Biro IT untuk memeriksa peran akun Anda."
            aksi={
              <Link to="/" className={kelasButton("primary")}>
                Kembali ke Beranda
              </Link>
            }
          />
        </Card>
      )}
    </div>
  );
}
