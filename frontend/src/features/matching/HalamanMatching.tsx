import { ChevronLeft, ChevronRight, DoorClosed, FileSignature } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useAntreanMatching } from "../../api/matching";
import { useSaya } from "../../api/kueri";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LABEL_PERAN, type Peran } from "../../lib/peran";
import { LencanaLa } from "./lencana";

type Berkas = components["schemas"]["BerkasMatching"];

const UKURAN = 20;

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

function AntreanLa() {
  const saya = useSaya().data;
  const [halaman, setHalaman] = useState(1);
  const q = useAntreanMatching({ tahap: "la", halaman, ukuran: UKURAN });
  const peranSaya = new Set(saya?.peran.map((p) => p.peran));

  return (
    <Card aria-labelledby="judul-antrean-la">
      <CardHeader
        id="judul-antrean-la"
        judul="Learning Agreement menunggu tanda tangan"
        deskripsi="Urutan tanda tangan: mahasiswa, PIC Mitra, lalu Kaprodi. Yang paling lama menunggu tampil lebih dulu."
      />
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
          ikon={FileSignature}
          judul="Tidak ada Learning Agreement yang menunggu"
          deskripsi="Learning Agreement muncul di sini setelah Kepala Biro menetapkan penempatan, dan keluar dari daftar setelah Kaprodi menandatanganinya."
          aksi={
            <Link to="/" className={kelasButton("outline")}>
              Kembali ke Beranda
            </Link>
          }
        />
      ) : (
        <>
          <ul aria-label="Learning Agreement menunggu tanda tangan" className="divide-y divide-border">
            {q.data.berkas.map((b) => (
              <BarisLa key={b.id} b={b} giliranSaya={b.la_giliran != null && peranSaya.has(b.la_giliran as Peran)} />
            ))}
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

/**
 * `/modul/matching`: pekerjaan Matching yang menunggu Anda. Aksi M5 tidak muncul di Inbox, jadi daftarnya ada di
 * sini, disaring server menurut cakupan (Kaprodi prodinya, PIC Mitra mitranya).
 */
export function HalamanMatching() {
  const saya = useSaya();
  if (saya.isPending) return null;
  const diizinkan = saya.data?.menu.includes("matching") ?? false;

  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-extrabold text-navy">{diizinkan ? "Matching" : "Halaman tidak tersedia"}</h1>
      {diizinkan ? (
        <AntreanLa />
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
