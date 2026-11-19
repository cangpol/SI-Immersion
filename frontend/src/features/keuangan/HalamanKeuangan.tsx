import { CircleCheck, Hourglass, Landmark } from "lucide-react";
import { useState } from "react";
import { useDaftarTagihan, useKomponenBiaya, useKonfirmasiLunas, useProgramKeuangan, useTambahKomponen, useTerbitkanTagihan } from "../../api/keuangan";
import { useSaya } from "../../api/kueri";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";

/** `500000` menjadi `Rp 500.000`. */
export function rupiah(n: number): string {
  return `Rp ${n.toLocaleString("id-ID")}`;
}

export function LencanaTagihan({ status }: { status: string }) {
  return status === "lunas" ? (
    <Lencana ikon={CircleCheck} nada="sukses">
      Lunas
    </Lencana>
  ) : (
    <Lencana ikon={Hourglass} nada="peringatan">
      Belum lunas
    </Lencana>
  );
}

function FormKomponen({ programId }: { programId: string }) {
  const tambah = useTambahKomponen(programId);
  const { tampilkan } = useToast();
  const [nama, setNama] = useState("");
  const [jumlah, setJumlah] = useState("");
  const [galat, setGalat] = useState<Record<string, string>>({});
  const kirim = () => {
    const g: Record<string, string> = {};
    const n = Number(jumlah.trim().replace(/\./g, ""));
    if (!nama.trim()) g.nama = "Tulis nama komponen, mis. Biaya asuransi.";
    if (jumlah.trim() === "" || !Number.isInteger(n) || n <= 0) g.jumlah = "Jumlah berupa rupiah penuh lebih dari 0, tanpa koma. Contoh: 500000.";
    setGalat(g);
    if (Object.keys(g).length) return;
    tambah.mutate(
      { nama: nama.trim(), jumlah: n },
      {
        onSuccess: () => {
          tampilkan({ judul: "Komponen ditambahkan", pesan: "Terbitkan tagihan agar komponen ini ditagihkan ke mahasiswa." });
          setNama("");
          setJumlah("");
        },
      },
    );
  };
  return (
    <form
      noValidate
      className="grid gap-3 sm:grid-cols-[1fr_12rem_auto] sm:items-start"
      onSubmit={(e) => {
        e.preventDefault();
        kirim();
      }}
    >
      <FormField label="Nama komponen" galat={galat.nama}>
        {(p) => <Input {...p} maxLength={100} value={nama} onChange={(e) => setNama(e.target.value)} />}
      </FormField>
      <FormField label="Jumlah (rupiah)" galat={galat.jumlah}>
        {(p) => <Input {...p} inputMode="numeric" value={jumlah} onChange={(e) => setJumlah(e.target.value)} />}
      </FormField>
      <div className="sm:pt-[1.625rem]">
        <Button type="submit" varian="outline" memproses={tambah.isPending}>
          Tambah komponen
        </Button>
      </div>
      {tambah.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger sm:col-span-3">
          {pesanGalat(tambah.error)}
        </p>
      )}
    </form>
  );
}

/**
 * Modul Keuangan: komponen biaya per program, tagihan, dan status lunas. Biro Keuangan mengelola; Staf, Kepala Biro, dan
 * BAA hanya membaca. Status lunas tidak pernah diketik di modul lain; modul rekognisi hanya membacanya dari sini.
 */
export function HalamanKeuangan() {
  const saya = useSaya();
  const program = useProgramKeuangan();
  const [dipilih, setDipilih] = useState("");
  const programId = dipilih || program.data?.[0]?.id;
  const komponen = useKomponenBiaya(programId);
  const [filter, setFilter] = useState("");
  const tagihan = useDaftarTagihan(programId, filter || undefined);
  const terbitkan = useTerbitkanTagihan(programId ?? "");
  const lunas = useKonfirmasiLunas();
  const { tampilkan } = useToast();
  const [konfirmasi, setKonfirmasi] = useState<{ id: string; nama: string } | null>(null);
  const kelola = punyaPeran(saya.data, "biro_keuangan");

  if (saya.data && !saya.data.menu.includes("keuangan")) return <HalamanModul kode="keuangan" />;

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Keuangan</h1>
      <p className="mb-4 text-sm text-text-muted">Komponen biaya per program, tagihan per mahasiswa, dan status lunas yang menjadi syarat rekognisi.</p>
      {program.isPending ? (
        <p className="text-sm text-text-muted">Memuat program…</p>
      ) : program.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(program.error)}
        </p>
      ) : program.data.length === 0 ? (
        <Card>
          <EmptyState ikon={Landmark} judul="Belum ada program" deskripsi="Komponen biaya ditetapkan per program. Program dibuat Biro Immersion di modul Program." />
        </Card>
      ) : (
        <div className="flex flex-col gap-4">
          <Card>
            <CardBody>
              <div className="w-full sm:w-96">
                <FormField label="Program">
                  {(p) => (
                    <Select {...p} value={programId ?? ""} onChange={(e) => setDipilih(e.target.value)}>
                      {program.data.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.periode} · {p.skema} ({p.tagihan_lunas} lunas, {p.tagihan_belum_lunas} belum)
                        </option>
                      ))}
                    </Select>
                  )}
                </FormField>
              </div>
            </CardBody>
          </Card>

          <Card aria-labelledby="judul-komponen">
            <CardHeader id="judul-komponen" judul="Komponen biaya" deskripsi="Berlaku untuk semua mahasiswa program ini. Komponen yang sudah ditagihkan tidak dapat diubah." />
            <CardBody className="flex flex-col gap-4">
              {komponen.isPending ? (
                <p className="text-sm text-text-muted">Memuat komponen…</p>
              ) : komponen.isError ? (
                <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                  {pesanGalat(komponen.error)}
                </p>
              ) : komponen.data.length === 0 ? (
                <p className="text-sm text-text-muted">
                  Belum ada komponen biaya. Program tanpa komponen dianggap tidak ada yang harus dibayar.
                  {kelola ? " Tambahkan komponen di bawah bila ada biaya." : ""}
                </p>
              ) : (
                <ul className="flex flex-col gap-1" aria-label="Komponen biaya">
                  {komponen.data.map((k) => (
                    <li key={k.id} className="flex justify-between gap-3 text-[15px] text-text">
                      <span>{k.nama}</span>
                      <strong>{rupiah(k.jumlah)}</strong>
                    </li>
                  ))}
                </ul>
              )}
              {kelola && programId && <FormKomponen programId={programId} />}
              {kelola && programId && (
                <div>
                  <Button
                    memproses={terbitkan.isPending}
                    disabled={!komponen.data?.length}
                    onClick={() =>
                      terbitkan.mutate(undefined, {
                        onSuccess: (r) =>
                          tampilkan({ judul: "Tagihan diterbitkan", pesan: r.diterbitkan > 0 ? `${r.diterbitkan} tagihan baru.` : "Tidak ada tagihan baru; semua sudah terbit." }),
                      })
                    }
                  >
                    Terbitkan tagihan
                  </Button>
                  {terbitkan.isError && (
                    <p role="alert" className="mt-2 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                      {pesanGalat(terbitkan.error)}
                    </p>
                  )}
                </div>
              )}
            </CardBody>
          </Card>

          <Card aria-labelledby="judul-tagihan">
            <CardHeader id="judul-tagihan" judul="Tagihan" deskripsi="Pelunasan dikonfirmasi Biro Keuangan atau diimpor dari sistem keuangan." />
            <CardBody className="flex flex-col gap-4">
              <div className="w-full sm:w-64">
                <FormField label="Tampilkan tagihan">
                  {(p) => (
                    <Select {...p} value={filter} onChange={(e) => setFilter(e.target.value)}>
                      <option value="">Semua</option>
                      <option value="belum_lunas">Belum lunas</option>
                      <option value="lunas">Lunas</option>
                    </Select>
                  )}
                </FormField>
              </div>
              {tagihan.isPending ? (
                <p className="text-sm text-text-muted">Memuat tagihan…</p>
              ) : tagihan.isError ? (
                <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                  {pesanGalat(tagihan.error)}
                </p>
              ) : tagihan.data.length === 0 ? (
                <EmptyState
                  ikon={Landmark}
                  judul="Belum ada tagihan"
                  deskripsi={
                    kelola
                      ? "Tambahkan komponen biaya, lalu terbitkan tagihan. Tagihan terbit untuk mahasiswa yang sudah ditempatkan."
                      : "Tagihan muncul di sini setelah Biro Keuangan menerbitkannya."
                  }
                />
              ) : (
                <ul className="flex flex-col gap-2" aria-label="Daftar tagihan">
                  {tagihan.data.map((t) => (
                    <li key={t.id} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border px-3 py-2">
                      <div>
                        <p className="text-[15px] font-semibold text-text">
                          {t.mahasiswa} <span className="font-normal text-text-muted">({t.nim})</span>
                        </p>
                        <p className="text-sm text-text-muted">
                          {t.komponen} · {rupiah(t.jumlah)} · terbit {formatTanggal(t.diterbitkan_pada)}
                          {t.dilunasi_pada ? ` · lunas ${formatTanggal(t.dilunasi_pada)} (${t.sumber_lunas === "impor" ? "impor sistem keuangan" : "dikonfirmasi"})` : ""}
                        </p>
                      </div>
                      <div className="flex flex-wrap items-center gap-2">
                        <LencanaTagihan status={t.status} />
                        {t.aksi_tersedia.includes("konfirmasi_lunas") && (
                          <Button varian="outline" aria-label={`Konfirmasi lunas ${t.mahasiswa} ${t.komponen}`} onClick={() => setKonfirmasi({ id: t.id, nama: `${t.mahasiswa}, ${t.komponen}` })}>
                            Konfirmasi lunas
                          </Button>
                        )}
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </CardBody>
          </Card>
        </div>
      )}
      <ConfirmDialog
        terbuka={konfirmasi !== null}
        onTutup={() => setKonfirmasi(null)}
        judul="Konfirmasi pelunasan?"
        deskripsi={`${konfirmasi?.nama ?? ""}. Pelunasan tidak dapat dibatalkan dan menjadi dasar rekognisi.`}
        labelKonfirmasi="Konfirmasi lunas"
        memproses={lunas.isPending}
        galat={lunas.isError ? pesanGalat(lunas.error) : null}
        onKonfirmasi={() =>
          konfirmasi &&
          lunas.mutate(konfirmasi.id, {
            onSuccess: () => {
              setKonfirmasi(null);
              tampilkan({ judul: "Tagihan lunas", pesan: "Status lunas tercatat." });
            },
          })
        }
      />
    </div>
  );
}
