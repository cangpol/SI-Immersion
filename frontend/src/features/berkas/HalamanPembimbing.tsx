import { ArrowLeft, UserCheck, UserRoundPlus } from "lucide-react";
import { useCallback, useState } from "react";
import { Link } from "react-router-dom";
import { useAksiPembimbing, usePembimbing, type DaftarPembimbing } from "../../api/pembimbing";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

type Berkas = components["schemas"]["BerkasPembimbing"];
type Dosen = components["schemas"]["DosenPilihan"];

const UKURAN = 20;

/** Satu entri per dosen, dengan semua prodi tempat ia boleh dipilih. */
function gabungDosen(daftar: Dosen[]) {
  const peta = new Map<string, { id: string; nama: string; aktif: number; prodi: Set<string> }>();
  for (const d of daftar) {
    const ada = peta.get(d.id);
    if (ada) ada.prodi.add(d.prodi_id);
    else peta.set(d.id, { id: d.id, nama: d.nama, aktif: d.bimbingan_aktif, prodi: new Set([d.prodi_id]) });
  }
  return [...peta.values()];
}

/** `/modul/berkas/pembimbing`: Kaprodi menunjuk atau mengganti Dosen Pembimbing di prodinya. */
export function HalamanPembimbing() {
  const [daftar, setDaftar] = useState<DaftarPembimbing>("tanpa");
  const [halaman, setHalaman] = useState(1);
  const [cari, setCari] = useState("");
  const [terpilih, setTerpilih] = useState<ReadonlyMap<string, Berkas>>(new Map());
  const [dosenId, setDosenId] = useState("");
  const [dialogGanti, setDialogGanti] = useState(false);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  const { tampilkan } = useToast();
  const q = usePembimbing({ daftar, halaman, ukuran: UKURAN, cari });
  const kirim = useAksiPembimbing();
  const resetKirim = kirim.reset;
  const daftarAda = daftar === "ada";
  // Berkas yang masih mencatat pembimbing (meski tidak lagi aktif) diganti; yang kosong ditunjuk. Satu aksi sekali kirim.
  const dipilih = [...terpilih.values()];
  const jumlahNonaktif = dipilih.filter((b) => b.pembimbing_nonaktif).length;
  const campur = jumlahNonaktif > 0 && jumlahNonaktif < dipilih.length;
  const ganti = daftarAda || (jumlahNonaktif > 0 && !campur);

  // Pilihan selalu hanya yang terlihat: pindah daftar, halaman, atau pencarian mengosongkannya.
  const kosongkan = useCallback(() => {
    setTerpilih(new Map());
    resetKirim();
  }, [resetKirim]);
  const ubahCari = useCallback(
    (n: string) => {
      setCari(n);
      setHalaman(1);
      kosongkan();
    },
    [kosongkan],
  );
  const pindahDaftar = (d: DaftarPembimbing) => {
    setDaftar(d);
    setHalaman(1);
    kosongkan();
  };

  const baris = q.data?.berkas ?? [];
  const semuaDosen = gabungDosen(q.data?.dosen ?? []);
  const prodiTerpilih = [...new Set([...terpilih.values()].map((b) => b.prodi_id))];
  const pilihanDosen = semuaDosen.filter((d) => prodiTerpilih.every((p) => d.prodi.has(p)));
  const dosen = pilihanDosen.find((d) => d.id === dosenId);
  const jumlah = terpilih.size;
  const semuaDicentang = baris.length > 0 && baris.every((b) => terpilih.has(b.id));

  const centang = (b: Berkas, ya: boolean) => {
    const baru = new Map(terpilih);
    if (ya) baru.set(b.id, b);
    else baru.delete(b.id);
    setTerpilih(baru);
    resetKirim();
  };

  const simpan = (denganAlasan?: string) => {
    if (!dosen || jumlah === 0) return;
    kirim.mutate(
      {
        aksi: ganti ? "ganti_pembimbing" : "tunjuk_pembimbing",
        berkas_ids: [...terpilih.keys()],
        dosen_id: dosen.id,
        alasan: denganAlasan,
      },
      {
        onSuccess: (h) => {
          tampilkan({
            judul: ganti ? "Pembimbing diganti" : "Pembimbing ditunjuk",
            pesan: `${h.dosen} membimbing ${h.jumlah} berkas yang Anda pilih.`,
          });
          setTerpilih(new Map());
          setDosenId("");
          setAlasan("");
          setDialogGanti(false);
          setHalaman(1);
        },
      },
    );
  };

  const kirimGanti = () => {
    if (alasan.trim() === "") {
      setGalatAlasan("Tulis alasan penggantian, mis. dosen lama cuti.");
      return;
    }
    setGalatAlasan(undefined);
    simpan(alasan.trim());
  };

  const kolom: Kolom<Berkas>[] = [
    {
      id: "pilih",
      judul: "Pilih",
      render: (b) => (
        <label className="flex size-11 cursor-pointer items-center justify-center">
          <input
            type="checkbox"
            className="size-5 accent-primary"
            aria-label={`Pilih ${b.mahasiswa}`}
            checked={terpilih.has(b.id)}
            onChange={(e) => centang(b, e.target.checked)}
          />
        </label>
      ),
    },
    {
      id: "mahasiswa",
      judul: "Mahasiswa",
      render: (b) => (
        <div>
          <p className="font-semibold text-text">{b.mahasiswa}</p>
          <p className="text-sm text-text-muted">
            {b.nim} <span className="hidden sm:inline">· {b.prodi}</span>
          </p>
          {b.pembimbing && (
            <p className={b.pembimbing_nonaktif ? "text-sm font-medium text-warning" : "text-sm text-text-muted"}>
              Pembimbing: {b.pembimbing}
              {b.pembimbing_nonaktif && " (tidak lagi aktif)"}
            </p>
          )}
          <StatusBadge status={b.status} label={b.status_label} className="mt-1.5 md:hidden" />
        </div>
      ),
    },
    { id: "status", judul: "Status", sembunyikanDiHp: true, render: (b) => <StatusBadge status={b.status} label={b.status_label} /> },
  ];

  return (
    <div className="flex flex-col gap-6">
      <div>
        <Link to="/modul/berkas" className={kelasButton("ghost", "-ml-3 w-fit")}>
          <ArrowLeft className="size-4" aria-hidden="true" />
          Kembali ke Berkas
        </Link>
        <h1 className="text-2xl font-extrabold text-navy">Penunjukan Pembimbing</h1>
        <p className="mt-1 text-text-muted">Dosen Pembimbing memvalidasi logbook dan laporan mahasiswa. Tanpa pembimbing, keduanya tertahan.</p>
      </div>

      <Card aria-labelledby="judul-pilih-berkas">
        <CardHeader id="judul-pilih-berkas" judul="Pilih berkas mahasiswa" deskripsi="Berkas di prodi Anda dari Eligible sampai pelaksanaan. Yang sedang berjalan tampil lebih dulu." />
        <CardBody className="flex flex-col gap-3 pb-0 sm:flex-row sm:items-end sm:justify-between">
          <div className="w-full sm:w-72">
            <FormField label="Tampilkan">
              {(p) => (
                <Select {...p} value={daftar} onChange={(e) => pindahDaftar(e.target.value as DaftarPembimbing)}>
                  <option value="tanpa">Belum punya pembimbing aktif</option>
                  <option value="ada">Sudah punya pembimbing</option>
                </Select>
              )}
            </FormField>
          </div>
          {baris.length > 0 && (
            <label className="flex min-h-11 cursor-pointer items-center gap-2 text-sm font-semibold text-text">
              <input
                type="checkbox"
                className="size-5 accent-primary"
                checked={semuaDicentang}
                onChange={(e) => {
                  setTerpilih(new Map(e.target.checked ? baris.map((b) => [b.id, b]) : []));
                  resetKirim();
                }}
              />
              Pilih semua di halaman ini
            </label>
          )}
        </CardBody>
        {q.isError ? (
          <div role="alert" className="px-4 py-6 text-sm sm:px-6">
            <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
            <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
              Coba lagi
            </Button>
          </div>
        ) : (
          <Tabel
            keterangan="Daftar berkas untuk penunjukan pembimbing"
            kolom={kolom}
            data={baris}
            kunci={(b) => b.id}
            memuat={q.isPending || q.isPlaceholderData}
            cari={{ nilai: cari, onUbah: ubahCari, placeholder: "Cari nama atau NIM" }}
            halaman={{
              nomor: halaman,
              ukuran: UKURAN,
              total: q.data?.total ?? 0,
              onUbah: (n) => {
                setHalaman(n);
                kosongkan();
              },
            }}
            kosong={
              <EmptyState
                ikon={UserCheck}
                judul={daftarAda ? "Belum ada berkas dengan pembimbing" : "Tidak ada berkas yang menunggu pembimbing"}
                deskripsi={
                  daftarAda
                    ? "Tunjuk pembimbing lebih dulu; setelah itu penggantian dilakukan dari daftar ini."
                    : "Semua berkas di prodi Anda dari Eligible sampai pelaksanaan sudah punya pembimbing, atau belum ada yang sampai tahap itu."
                }
                aksi={
                  <Button varian="outline" onClick={() => pindahDaftar(daftarAda ? "tanpa" : "ada")}>
                    {daftarAda ? "Lihat yang belum punya pembimbing" : "Lihat yang sudah punya pembimbing"}
                  </Button>
                }
              />
            }
          />
        )}
      </Card>

      {q.data && (
        <Card aria-labelledby="judul-pilih-dosen">
          <CardHeader
            id="judul-pilih-dosen"
            judul={ganti ? "Ganti pembimbing berkas terpilih" : "Tunjuk pembimbing berkas terpilih"}
            deskripsi="Angka di samping nama dosen adalah jumlah bimbingan aktifnya."
          />
          <CardBody className="flex flex-col gap-4">
            {semuaDosen.length === 0 ? (
              <p className="text-sm text-text-muted">Belum ada dosen berperan Dosen Pembimbing di prodi Anda. Minta Biro IT memberikan perannya.</p>
            ) : (
              <>
                <ul aria-label="Beban bimbingan dosen" className="grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
                  {semuaDosen.map((d) => (
                    <li key={d.id} className="flex justify-between gap-3 border-b border-border py-1.5">
                      <span className="text-text">{d.nama}</span>
                      <span className="text-text-muted">{d.aktif} bimbingan aktif</span>
                    </li>
                  ))}
                </ul>
                <div className="w-full sm:max-w-md">
                  <FormField
                    label="Dosen Pembimbing"
                    petunjuk={pilihanDosen.length === 0 ? "Tidak ada dosen yang berperan di semua prodi pilihan Anda. Pilih berkas dari satu prodi." : undefined}
                  >
                    {(p) => (
                      <Select {...p} value={dosen?.id ?? ""} onChange={(e) => setDosenId(e.target.value)}>
                        <option value="">Pilih dosen…</option>
                        {pilihanDosen.map((d) => (
                          <option key={d.id} value={d.id}>
                            {d.nama} ({d.aktif} bimbingan aktif)
                          </option>
                        ))}
                      </Select>
                    )}
                  </FormField>
                </div>
              </>
            )}
            {kirim.isError && !dialogGanti && (
              <p role="alert" className="text-sm font-medium text-danger">
                {pesanGalat(kirim.error)}
              </p>
            )}
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <Button
                className="w-full sm:w-auto"
                memproses={kirim.isPending && !dialogGanti}
                disabled={jumlah === 0 || !dosen || campur}
                onClick={() => {
                  if (ganti) {
                    resetKirim();
                    setGalatAlasan(undefined);
                    setDialogGanti(true);
                  } else simpan();
                }}
              >
                <UserRoundPlus className="size-4" aria-hidden="true" />
                {ganti ? "Ganti pembimbing" : "Tunjuk pembimbing"}
              </Button>
              <p className="text-sm text-text-muted" aria-live="polite">
                {jumlah === 0
                  ? "Centang berkas di daftar lebih dulu."
                  : campur
                    ? "Pilihan mencampur berkas tanpa pembimbing dan berkas yang pembimbingnya tidak aktif. Proses terpisah."
                    : `${jumlah} berkas dipilih.`}
              </p>
            </div>
          </CardBody>
        </Card>
      )}

      {dialogGanti && dosen && (
        <DialogForm
          judul="Ganti pembimbing?"
          deskripsi={`${dosen.nama} akan membimbing ${jumlah} berkas terpilih. Logbook dan laporan yang menunggu Dosen pindah ke antreannya.`}
          labelKirim="Ganti pembimbing"
          memproses={kirim.isPending}
          galat={kirim.isError ? pesanGalat(kirim.error) : null}
          onTutup={() => {
            setDialogGanti(false);
            resetKirim();
          }}
          onKirim={kirimGanti}
        >
          <FormField label="Alasan penggantian" galat={galatAlasan}>
            {(p) => <Textarea {...p} value={alasan} onChange={(e) => setAlasan(e.target.value)} maxLength={1000} />}
          </FormField>
        </DialogForm>
      )}
    </div>
  );
}
