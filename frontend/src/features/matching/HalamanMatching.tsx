import * as Tabs from "@radix-ui/react-tabs";
import { ChevronLeft, ChevronRight, DoorClosed, FileSignature, Handshake, MapPin, type LucideIcon } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useAntreanMatching, type TahapMatching } from "../../api/matching";
import { useSaya } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { cn } from "../../lib/cn";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LABEL_PERAN, type Peran } from "../../lib/peran";
import { LencanaCpl, LencanaLa } from "./lencana";
import { TabKandidat } from "./TabKandidat";

type Berkas = components["schemas"]["BerkasMatching"];

const UKURAN = 20;

type Konteks = { punya: (peran: Peran) => boolean };

function BarisShortlist({ b }: { b: Berkas }) {
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-4 sm:px-6">
      <div className="min-w-0">
        <p className="font-semibold text-text">{b.mahasiswa}</p>
        <p className="text-sm text-text-muted">
          {b.nim} · {b.prodi}
          {b.skema ? ` · ${b.skema}` : ""}
        </p>
        <p className="text-sm text-text-muted">
          {b.jumlah_preferensi > 0 ? `${b.jumlah_preferensi} preferensi dipilih` : "Belum memilih preferensi"} · menunggu sejak {formatTanggal(b.status_sejak)}
        </p>
      </div>
      <Link to={`/modul/berkas/${b.id}`} className={kelasButton("outline")} aria-label={`Pilih lowongan untuk ${b.mahasiswa}`}>
        Pilih lowongan
      </Link>
    </li>
  );
}

function BarisPenetapan({ b, k }: { b: Berkas; k: Konteks }) {
  const kepalaSiap = k.punya("kepala_biro_immersion") && b.catatan_cpl === true;
  const kaprodiPerlu = k.punya("kaprodi") && b.catatan_cpl !== true;
  const teks = kepalaSiap ? "Tetapkan penempatan" : kaprodiPerlu ? "Catat CPL" : "Buka berkas";
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-4 sm:px-6">
      <div className="min-w-0">
        <p className="font-semibold text-text">{b.mahasiswa}</p>
        <p className="text-sm text-text-muted">
          {b.nim} · {b.prodi}
        </p>
        <p className="text-sm text-text-muted">
          Diterima di {b.lowongan ?? "-"}
          {b.mitra ? ` (${b.mitra})` : ""} · menunggu sejak {formatTanggal(b.status_sejak)}
        </p>
        <div className="mt-2">
          <LencanaCpl sesuai={b.catatan_cpl} />
        </div>
      </div>
      <Link to={`/modul/berkas/${b.id}`} className={kelasButton("outline")} aria-label={`${teks} ${b.mahasiswa}`}>
        {teks}
      </Link>
    </li>
  );
}

function BarisLa({ b, giliranSaya }: { b: Berkas; giliranSaya: boolean }) {
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 px-4 py-4 sm:px-6">
      <div className="min-w-0">
        <p className="font-semibold text-text">{b.mahasiswa}</p>
        <p className="text-sm text-text-muted">
          {b.nim} · {b.prodi}
        </p>
        <p className="text-sm text-text-muted">
          {b.lowongan ?? "-"}
          {b.mitra ? ` di ${b.mitra}` : ""} · menunggu sejak {formatTanggal(b.status_sejak)}
        </p>
        <div className="mt-2 flex flex-wrap items-center gap-2">
          {b.la_status && <LencanaLa status={b.la_status} />}
          {b.la_giliran && (
            <span className="text-sm text-text-muted">
              {giliranSaya ? "Giliran Anda menandatangani" : `Menunggu tanda tangan ${LABEL_PERAN[b.la_giliran as Peran] ?? b.la_giliran}`}
            </span>
          )}
        </div>
      </div>
      <Link to={`/modul/berkas/${b.id}`} className={kelasButton("outline")} aria-label={`${giliranSaya ? "Tanda tangani LA" : "Buka berkas"} ${b.mahasiswa}`}>
        {giliranSaya ? "Tanda tangani" : "Buka berkas"}
      </Link>
    </li>
  );
}

type InfoTahap = { judul: string; deskripsi: string; ikon: LucideIcon; kosongJudul: string; kosongDeskripsi: string };

const INFO: Record<TahapMatching, InfoTahap> = {
  shortlist: {
    judul: "Berkas menunggu shortlist",
    deskripsi: "Mahasiswa yang sudah Eligible dan menunggu lowongan. Buka berkas untuk melihat rekomendasi lalu kirim shortlist ke mitra.",
    ikon: Handshake,
    kosongJudul: "Tidak ada berkas yang menunggu shortlist",
    kosongDeskripsi: "Berkas muncul di sini setelah mahasiswa berstatus Matching. Berkas yang sudah dishortlist menunggu keputusan mitra dan tidak tampil lagi di sini sampai ditolak.",
  },
  penetapan: {
    judul: "Berkas menunggu penetapan penempatan",
    deskripsi: "Mitra sudah menerima kandidat. Kaprodi menilai kesesuaian CPL, lalu Kepala Biro Immersion menetapkan penempatan.",
    ikon: MapPin,
    kosongJudul: "Tidak ada berkas yang menunggu penetapan",
    kosongDeskripsi: "Berkas muncul di sini setelah PIC mitra menerima kandidat, dan keluar setelah Kepala Biro menetapkan penempatan.",
  },
  la: {
    judul: "Learning Agreement menunggu tanda tangan",
    deskripsi: "Urutan tanda tangan: mahasiswa, PIC Mitra, lalu Kaprodi. Yang paling lama menunggu tampil lebih dulu.",
    ikon: FileSignature,
    kosongJudul: "Tidak ada Learning Agreement yang menunggu",
    kosongDeskripsi: "Learning Agreement muncul di sini setelah Kepala Biro menetapkan penempatan, dan keluar dari daftar setelah Kaprodi menandatanganinya.",
  },
};

function Antrean({ tahap }: { tahap: TahapMatching }) {
  const saya = useSaya().data;
  const [halaman, setHalaman] = useState(1);
  const q = useAntreanMatching({ tahap, halaman, ukuran: UKURAN });
  const peranSaya = new Set<string>(saya?.peran.map((p) => p.peran));
  const info = INFO[tahap];
  const konteks: Konteks = { punya: (p) => peranSaya.has(p) };

  return (
    <Card aria-labelledby={`judul-antrean-${tahap}`}>
      <CardHeader id={`judul-antrean-${tahap}`} judul={info.judul} deskripsi={info.deskripsi} />
      {q.isPending ? (
        <p role="status" className="px-4 py-6 text-sm text-text-muted sm:px-6">
          Memuat daftar…
        </p>
      ) : q.isError ? (
        <p role="alert" className="px-4 py-6 text-sm font-medium text-danger sm:px-6">
          {pesanGalat(q.error)}
        </p>
      ) : q.data.berkas.length === 0 ? (
        <EmptyState
          ikon={info.ikon}
          judul={info.kosongJudul}
          deskripsi={info.kosongDeskripsi}
          aksi={
            <Link to="/" className={kelasButton("outline")}>
              Kembali ke Beranda
            </Link>
          }
        />
      ) : (
        <>
          <ul aria-label={info.judul} className="divide-y divide-border">
            {q.data.berkas.map((b) =>
              tahap === "shortlist" ? (
                <BarisShortlist key={b.id} b={b} />
              ) : tahap === "penetapan" ? (
                <BarisPenetapan key={b.id} b={b} k={konteks} />
              ) : (
                <BarisLa key={b.id} b={b} giliranSaya={b.la_giliran != null && peranSaya.has(b.la_giliran)} />
              ),
            )}
          </ul>
          {q.data.total > UKURAN && (
            <nav aria-label="Halaman daftar" className="flex items-center justify-between gap-3 border-t border-border px-4 py-3 sm:px-6">
              <p className="text-sm text-text-muted">
                Halaman {q.data.halaman} dari {Math.ceil(q.data.total / UKURAN)} · {q.data.total} berkas
              </p>
              <div className="flex gap-2">
                <Button varian="outline" aria-label="Halaman sebelumnya" disabled={halaman <= 1} onClick={() => setHalaman(halaman - 1)}>
                  <ChevronLeft className="size-4" aria-hidden="true" />
                </Button>
                <Button varian="outline" aria-label="Halaman berikutnya" disabled={halaman * UKURAN >= q.data.total} onClick={() => setHalaman(halaman + 1)}>
                  <ChevronRight className="size-4" aria-hidden="true" />
                </Button>
              </div>
            </nav>
          )}
        </>
      )}
    </Card>
  );
}

type Tab = { kode: string; label: string; isi: ReactNode };

/** Tab yang tersedia menurut peran; server tetap memeriksa peran dan cakupan pada setiap tahap. */
function tabUntuk(peran: Set<string>): Tab[] {
  const biro = peran.has("staf_biro_immersion") || peran.has("kepala_biro_immersion");
  const tab: Tab[] = [];
  if (biro) tab.push({ kode: "shortlist", label: "Menunggu shortlist", isi: <Antrean tahap="shortlist" /> });
  if (biro || peran.has("kaprodi")) tab.push({ kode: "penetapan", label: "Menunggu penetapan", isi: <Antrean tahap="penetapan" /> });
  if (peran.has("pic_mitra")) tab.push({ kode: "kandidat", label: "Kandidat", isi: <TabKandidat /> });
  if (biro || peran.has("kaprodi") || peran.has("pic_mitra")) tab.push({ kode: "la", label: "Learning Agreement", isi: <Antrean tahap="la" /> });
  return tab;
}

const KELAS_TAB =
  "min-h-11 flex-1 whitespace-nowrap rounded-lg px-3 py-2 text-[15px] font-semibold text-text-muted transition-colors " +
  "data-[state=active]:bg-card data-[state=active]:text-primary data-[state=active]:shadow-kartu";

/**
 * `/modul/matching`: pekerjaan Matching yang menunggu Anda, menurut peran. Aksi M5 tidak muncul di Inbox, jadi
 * daftarnya ada di sini, disaring server menurut cakupan (Kaprodi prodinya, PIC Mitra mitranya).
 */
export function HalamanMatching() {
  const saya = useSaya();
  if (saya.isPending) return null;
  const diizinkan = saya.data?.menu.includes("matching") ?? false;
  const tab = diizinkan ? tabUntuk(new Set<string>(saya.data?.peran.map((p) => p.peran))) : [];

  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-extrabold text-navy">{diizinkan ? "Matching" : "Halaman tidak tersedia"}</h1>
      {diizinkan && tab.length > 0 ? (
        <Tabs.Root defaultValue={tab[0]!.kode} className="flex flex-col gap-4">
          <Tabs.List aria-label="Pekerjaan Matching" className={cn("flex flex-wrap gap-1 rounded-xl bg-surface p-1")}>
            {tab.map((t) => (
              <Tabs.Trigger key={t.kode} value={t.kode} className={KELAS_TAB}>
                {t.label}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
          {tab.map((t) => (
            <Tabs.Content key={t.kode} value={t.kode} className="outline-none">
              {t.isi}
            </Tabs.Content>
          ))}
        </Tabs.Root>
      ) : (
        <Card>
          <EmptyState
            ikon={DoorClosed}
            judul="Anda tidak memiliki akses ke halaman ini"
            deskripsi="Peran Anda tidak mencakup modul ini. Bila seharusnya Anda memilikinya, hubungi Biro IT untuk memeriksa peran akun Anda."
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
