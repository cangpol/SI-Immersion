import { ArrowLeft, Check, CircleAlert, MapPinned, SearchX, SlidersHorizontal } from "lucide-react";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Link, useSearchParams } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useBursa, usePreferensi, useSimpanPreferensi, type LowonganBursa, type UrutanBursa } from "../../api/matching";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { cn } from "../../lib/cn";
import { pesanGalat } from "../../lib/galat";
import { ringkasJadwal } from "../mitra/JadwalKerja";
import { HalamanModul } from "../modul/HalamanModul";
import { FaktaSingkat, teksUangSaku } from "./bursa";

const PetaTitik = lazy(() => import("../mitra/PetaTitik"));

const UKURAN = 10;
const URUTAN: [UrutanBursa, string][] = [
  ["cocok", "Paling cocok"],
  ["terbaru", "Terbaru"],
  ["uang_saku", "Uang saku tertinggi"],
];

// ------------------------------------------------------------------ memilih (lewat preferensi berkas)

/** Satu-satunya tombol yang mengubah data di halaman ini; memakai endpoint preferensi yang sama dengan Berkas Saya. */
function TombolPreferensi({ berkasId, l }: { berkasId: string; l: LowonganBursa }) {
  const q = usePreferensi(berkasId);
  const simpan = useSimpanPreferensi(berkasId);
  if (q.isPending) {
    return (
      <p role="status" className="text-sm text-text-muted">
        Memuat preferensi Anda…
      </p>
    );
  }
  if (q.isError) {
    return (
      <p role="alert" className="text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  }
  const ids = q.data.dipilih.map((x) => x.id);
  const urutan = ids.indexOf(l.id) + 1;
  const penuh = ids.length >= q.data.maks;
  return (
    <div className="flex flex-col gap-2">
      {urutan > 0 ? (
        <div className="flex flex-wrap items-center gap-3">
          <Lencana ikon={Check} nada="sukses">{`Preferensi ke-${urutan} Anda`}</Lencana>
          <Button varian="outline" memproses={simpan.isPending} onClick={() => simpan.mutate(ids.filter((x) => x !== l.id))}>
            Hapus dari preferensi
          </Button>
        </div>
      ) : (
        <Button className="w-full sm:w-auto sm:self-start" disabled={penuh} memproses={simpan.isPending} onClick={() => simpan.mutate([...ids, l.id])}>
          {penuh ? `Jadikan preferensi (sudah ${ids.length} dari ${q.data.maks})` : `Jadikan preferensi (${ids.length + 1} dari ${q.data.maks})`}
        </Button>
      )}
      <p className="text-sm text-text-muted">
        {urutan > 0
          ? "Preferensi adalah masukan untuk Biro Immersion, bukan jaminan penempatan."
          : penuh
            ? "Hapus satu preferensi bila ingin menggantinya dengan lowongan ini."
            : "Anda bisa mengubah pilihan sampai penempatan ditetapkan."}
      </p>
      {simpan.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(simpan.error)}
        </p>
      )}
    </div>
  );
}

function PreferensiSaya({ berkasId, onBuka }: { berkasId: string; onBuka: (id: string, judul: string) => void }) {
  const q = usePreferensi(berkasId);
  // Galatnya sudah tampil di rincian lowongan, tepat di tempat tombolnya berada.
  if (!q.data?.boleh_ubah) return null;
  return (
    <Card aria-labelledby="judul-preferensi-saya">
      <CardBody className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h2 id="judul-preferensi-saya" className="text-base font-bold text-text">
          Preferensi Anda: {q.data.dipilih.length} dari {q.data.maks}
        </h2>
        {q.data.dipilih.length === 0 ? (
          <p className="text-sm text-text-muted">Buka satu lowongan, lalu jadikan preferensi.</p>
        ) : (
          <>
            <ol className="flex flex-wrap gap-2">
              {q.data.dipilih.map((l, i) => (
                <li key={l.id}>
                  <button type="button" onClick={() => onBuka(l.id, l.judul)} className="min-h-11 rounded-lg border border-border bg-surface px-3 text-left text-sm font-semibold text-text hover:border-primary">
                    {i + 1}. {l.judul}
                  </button>
                </li>
              ))}
            </ol>
            <Link to="/modul/berkas" className="inline-flex min-h-11 items-center text-sm font-semibold text-primary underline">
              Atur urutan di Berkas Saya
            </Link>
          </>
        )}
      </CardBody>
    </Card>
  );
}

// ------------------------------------------------------------------ rincian

function Fakta({ label, children, lebar }: { label: string; children: string; lebar?: boolean }) {
  return (
    <div className={lebar ? "sm:col-span-2" : undefined}>
      <dt className="text-sm text-text-muted">{label}</dt>
      <dd className="whitespace-pre-line text-text">{children}</dd>
    </div>
  );
}

function Kecocokan({ l }: { l: LowonganBursa }) {
  return (
    <div className="rounded-lg bg-surface p-3">
      <h3 className="font-semibold text-text">Kecocokan {l.skor} dari 100</h3>
      <ul className="mt-1 text-sm text-text-muted">
        {l.istilah_minat.length > 0 && <li>Sesuai minat dan motivasi Anda: {l.istilah_minat.join(", ")}</li>}
        {l.istilah_cpl.length > 0 && <li>Sesuai capaian prodi Anda: {l.istilah_cpl.join(", ")}</li>}
        {l.istilah_minat.length + l.istilah_cpl.length === 0 && <li>Belum ada kata yang sama antara lowongan ini dan minat Anda atau capaian prodi.</li>}
      </ul>
      <p className="mt-1 text-sm text-text-muted">Hanya petunjuk untuk membandingkan. Keputusan ada pada mitra dan Biro Immersion.</p>
    </div>
  );
}

function Rincian({ l, berkasId }: { l: LowonganBursa; berkasId?: string | null }) {
  return (
    <CardBody className="flex flex-col gap-5">
      {l.alasan_belum_bisa ? (
        <div className="flex flex-col gap-3 rounded-lg border border-border bg-amber-50 p-3">
          <p className="flex items-start gap-2 text-sm text-warning">
            <CircleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            {l.alasan_belum_bisa}
          </p>
          <Link to="/modul/berkas" className={kelasButton(berkasId ? "outline" : "primary", "w-full sm:w-auto sm:self-start")}>
            {berkasId ? "Buka Berkas Saya" : "Mulai pendaftaran"}
          </Link>
        </div>
      ) : (
        // `key`: pesan galat dan status proses tidak terbawa ke lowongan berikutnya.
        berkasId && <TombolPreferensi key={l.id} berkasId={berkasId} l={l} />
      )}

      <dl className="grid gap-3 text-[15px] sm:grid-cols-2">
        <Fakta label="Uang saku">{teksUangSaku(l.uang_saku)}</Fakta>
        <Fakta label="Tempat tersisa">{`${l.sisa_kuota} dari ${l.kuota} mahasiswa`}</Fakta>
        <Fakta label="Jadwal kerja (WIB)">{ringkasJadwal(l.jadwal_kerja)}</Fakta>
        <Fakta label="Program">{`${l.skema} · ${l.periode}`}</Fakta>
        <Fakta label="Deskripsi pekerjaan atau proyek" lebar>
          {l.deskripsi || "Mitra belum mengisi deskripsi."}
        </Fakta>
        <Fakta label="Kompetensi yang dibutuhkan" lebar>
          {l.kompetensi || "Mitra belum mengisi kompetensi."}
        </Fakta>
      </dl>

      <Kecocokan l={l} />

      <div className="flex flex-col gap-2">
        <h3 className="flex items-center gap-2 font-semibold text-text">
          <MapPinned className="size-4 text-primary" aria-hidden="true" />
          Tempat absen
        </h3>
        {l.titik.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada titik absen yang diverifikasi Biro Immersion.</p>
        ) : (
          <>
            <ul className="text-sm text-text-muted">
              {l.titik.map((t) => (
                <li key={`${t.nama}-${t.latitude}-${t.longitude}`}>
                  {t.nama}, absen dalam radius {t.radius_m} m
                </li>
              ))}
            </ul>
            <Suspense fallback={<p className="text-sm text-text-muted">Memuat peta…</p>}>
              <PetaTitik tinggi="h-56" titik={l.titik.map((t, i) => ({ ...t, id: `${l.id}-${i}`, terverifikasi: true }))} />
            </Suspense>
          </>
        )}
      </div>
    </CardBody>
  );
}

// ------------------------------------------------------------------ halaman

function Bursa() {
  // Pencarian, saringan, dan lowongan terbuka ada di alamat, sehingga tombol Kembali di HP bekerja wajar.
  const [param, setParam] = useSearchParams();
  const cari = param.get("cari") ?? "";
  const programId = param.get("program") ?? "";
  const lokasi = param.get("lokasi") ?? "";
  const urut = URUTAN.find(([n]) => n === param.get("urut"))?.[0] ?? "cocok";
  const adaUangSaku = param.get("uang_saku") === "ya";
  const bisaDipilih = param.get("bisa") === "ya";
  const halaman = Math.max(1, Number(param.get("halaman")) || 1);
  const pilih = param.get("pilih");
  const q = useBursa({
    halaman,
    ukuran: UKURAN,
    urut,
    ...(cari && { cari }),
    ...(programId && { program_id: programId }),
    ...(lokasi && { lokasi }),
    ...(adaUangSaku && { ada_uang_saku: true }),
    ...(bisaDipilih && { bisa_dipilih: true }),
  });

  const ubah = (baru: Record<string, string>, ganti = true) =>
    setParam(
      (lama) => {
        const p = new URLSearchParams(lama);
        // Saringan baru dimulai dari halaman pertama tanpa lowongan terbuka.
        if (!("pilih" in baru)) p.delete("pilih");
        if (!("halaman" in baru) && !("pilih" in baru)) p.delete("halaman");
        for (const [k, v] of Object.entries(baru)) {
          if (v) p.set(k, v);
          else p.delete(k);
        }
        return p;
      },
      { replace: ganti },
    );

  // Pencarian ditunda 300 ms agar tidak mengirim request di setiap ketukan.
  const [teks, setTeks] = useState(cari);
  const ubahRef = useRef(ubah);
  useEffect(() => {
    ubahRef.current = ubah;
  });
  useEffect(() => {
    if (teks.trim() === cari) return;
    const t = setTimeout(() => ubahRef.current({ cari: teks.trim() }), 300);
    return () => clearTimeout(t);
  }, [teks, cari]);

  const daftar = q.data?.lowongan ?? [];
  const terbuka = daftar.find((l) => l.id === pilih);
  // Di layar lebar rincian selalu terisi; di HP rincian baru tampil setelah satu lowongan dibuka.
  const tampil = terbuka ?? daftar[0];
  const jumlahHalaman = q.data ? Math.max(1, Math.ceil(q.data.total / UKURAN)) : 1;
  const [bukaSaringan, setBukaSaringan] = useState(false);
  const jumlahSaringan = [programId, lokasi, adaUangSaku, bisaDipilih].filter(Boolean).length;
  const disaring = Boolean(cari) || jumlahSaringan > 0;

  const judulRincian = useRef<HTMLHeadingElement>(null);
  const idTerbuka = terbuka?.id;
  useEffect(() => {
    if (idTerbuka) judulRincian.current?.focus();
  }, [idTerbuka]);

  const bersihkan = () => {
    setTeks("");
    setParam({}, { replace: true });
  };

  return (
    <div className="flex flex-col gap-4">
      <div className={cn(terbuka && "hidden lg:block")}>
        <h1 className="text-2xl font-extrabold text-navy">Cari Magang</h1>
        <p className="mt-1 text-sm text-text-muted">Bandingkan lowongan dari mitra yang kerja samanya masih berlaku, lalu jadikan sampai 3 sebagai preferensi.</p>
      </div>

      {q.data?.berkas_id && q.data.masih_memilih && (
        <div className={cn(terbuka && "hidden lg:block")}>
          <PreferensiSaya
            berkasId={q.data.berkas_id}
            onBuka={(id, judul) => {
              if (daftar.some((l) => l.id === id)) return ubah({ pilih: id }, false);
              // Preferensi bisa berada di luar hasil pencarian atau halaman sekarang: cari dengan judulnya.
              setTeks(judul);
              setParam({ cari: judul, pilih: id });
            }}
          />
        </div>
      )}

      <Card aria-label="Pencarian lowongan" className={cn(terbuka && "hidden lg:block")}>
        <CardBody className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4 lg:items-end">
          <FormField label="Cari posisi, mitra, atau keahlian">{(p) => <Input {...p} type="search" value={teks} onChange={(e) => setTeks(e.target.value)} maxLength={100} />}</FormField>
          <Button varian="outline" className="sm:hidden" aria-expanded={bukaSaringan} onClick={() => setBukaSaringan((b) => !b)}>
            <SlidersHorizontal className="size-4" aria-hidden="true" />
            {jumlahSaringan > 0 ? `Saringan dan urutan (${jumlahSaringan} aktif)` : "Saringan dan urutan"}
          </Button>
          {/* Di HP saringan dilipat agar daftar lowongan langsung terlihat; di layar lebar selalu tampil. */}
          <div className={cn(bukaSaringan ? "contents" : "hidden", "sm:contents")}>
          <FormField label="Program">
            {(p) => (
              <Select {...p} value={programId} onChange={(e) => ubah({ program: e.target.value })}>
                <option value="">Semua program</option>
                {q.data?.pilihan_program.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.skema} · {x.periode}
                  </option>
                ))}
              </Select>
            )}
          </FormField>
          <FormField label="Lokasi">
            {(p) => (
              <Select {...p} value={lokasi} onChange={(e) => ubah({ lokasi: e.target.value })}>
                <option value="">Semua lokasi</option>
                {q.data?.pilihan_lokasi.map((x) => (
                  <option key={x} value={x}>
                    {x}
                  </option>
                ))}
              </Select>
            )}
          </FormField>
          <FormField label="Urutkan">
            {(p) => (
              <Select {...p} value={urut} onChange={(e) => ubah({ urut: e.target.value })}>
                {URUTAN.map(([nilai, label]) => (
                  <option key={nilai} value={nilai}>
                    {label}
                  </option>
                ))}
              </Select>
            )}
          </FormField>
          <div className="flex flex-wrap gap-x-6 sm:col-span-2 lg:col-span-4">
            <label className="flex min-h-11 items-center gap-2 text-[15px] text-text">
              <input type="checkbox" className="size-5 accent-primary" checked={adaUangSaku} onChange={(e) => ubah({ uang_saku: e.target.checked ? "ya" : "" })} />
              Ada uang saku
            </label>
            <label className="flex min-h-11 items-center gap-2 text-[15px] text-text">
              <input type="checkbox" className="size-5 accent-primary" checked={bisaDipilih} onChange={(e) => ubah({ bisa: e.target.checked ? "ya" : "" })} />
              Bisa saya pilih sekarang
            </label>
          </div>
          </div>
        </CardBody>
      </Card>

      {q.isPending ? (
        <p role="status" className="py-6 text-sm text-text-muted">
          Memuat lowongan…
        </p>
      ) : q.isError ? (
        <div role="alert" className="py-6 text-sm">
          <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
          <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
            Coba lagi
          </Button>
        </div>
      ) : !tampil ? (
        <Card>
          <EmptyState
            ikon={SearchX}
            judul={disaring ? "Tidak ada lowongan yang sesuai pencarian" : "Belum ada lowongan yang tayang"}
            deskripsi={
              disaring
                ? "Coba kata yang lebih umum atau hapus saringannya."
                : "Lowongan muncul setelah diajukan mitra dan dipublikasikan Biro Immersion. Sambil menunggu, lengkapi pendaftaran di Berkas Saya."
            }
            aksi={
              disaring ? (
                <Button varian="outline" onClick={bersihkan}>
                  Hapus semua saringan
                </Button>
              ) : (
                <Link to="/modul/berkas" className={kelasButton("outline")}>
                  Buka Berkas Saya
                </Link>
              )
            }
          />
        </Card>
      ) : (
        <div className="grid gap-4 lg:grid-cols-5 lg:items-start">
          <Card aria-labelledby="judul-hasil" className={cn("lg:col-span-2", terbuka && "hidden lg:block")}>
            <CardHeader id="judul-hasil" judul={`${q.data.total} lowongan`} />
            <ul className="divide-y divide-border" aria-busy={q.isPlaceholderData}>
              {daftar.map((l) => (
                <li key={l.id}>
                  <button
                    type="button"
                    aria-current={l.id === tampil.id ? "true" : undefined}
                    onClick={() => ubah({ pilih: l.id }, Boolean(terbuka))}
                    className={cn("block w-full px-4 py-3 text-left hover:bg-surface sm:px-6", l.id === tampil.id && "lg:bg-surface")}
                  >
                    <span className="font-semibold text-primary">{l.judul}</span>
                    <FaktaSingkat l={l} />
                  </button>
                </li>
              ))}
            </ul>
            {jumlahHalaman > 1 && (
              <nav aria-label="Halaman lowongan" className="flex items-center justify-between gap-3 border-t border-border px-4 py-3 sm:px-6">
                <Button varian="outline" disabled={halaman <= 1} onClick={() => ubah({ halaman: String(halaman - 1) })}>
                  Sebelumnya
                </Button>
                <span className="text-sm text-text-muted">
                  {halaman} dari {jumlahHalaman}
                </span>
                <Button varian="outline" disabled={halaman >= jumlahHalaman} onClick={() => ubah({ halaman: String(halaman + 1) })}>
                  Berikutnya
                </Button>
              </nav>
            )}
          </Card>

          <div className={cn("flex-col gap-2 lg:col-span-3 lg:flex", terbuka ? "flex" : "hidden")}>
            <Button varian="ghost" className="-ml-3 w-fit lg:hidden" onClick={() => ubah({ pilih: "" })}>
              <ArrowLeft className="size-4" aria-hidden="true" />
              Kembali ke daftar
            </Button>
            <Card aria-labelledby="judul-rincian">
              <header className="border-b border-border px-4 py-4 sm:px-6">
                <h2 id="judul-rincian" ref={judulRincian} tabIndex={-1} className="text-xl font-bold text-navy outline-none">
                  {tampil.judul}
                </h2>
                <p className="mt-0.5 text-sm text-text-muted">
                  {tampil.mitra}
                  {tampil.lokasi ? ` · ${tampil.lokasi}` : ""}
                </p>
              </header>
              <Rincian l={tampil} berkasId={q.data.berkas_id} />
            </Card>
          </div>
        </div>
      )}
    </div>
  );
}

/** `/modul/lowongan`: bursa lowongan untuk mahasiswa. Mengelola lowongan tetap di modul Mitra. */
export function HalamanBursa() {
  const saya = useSaya().data;
  if (!saya) return null;
  return saya.menu.includes("lowongan") ? <Bursa /> : <HalamanModul kode="lowongan" />;
}
