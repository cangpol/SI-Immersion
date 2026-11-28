import { ArrowLeft, CircleCheck, CircleMinus, Clock, Loader2, ShieldOff, UserPlus, type LucideIcon } from "lucide-react";
import { useState, type FormEvent } from "react";
import { Link, useParams } from "react-router-dom";
import { useBeriPeran, useCabutPeran, useDetailPengguna, usePilihanPengguna, type PeranTercatat } from "../../api/pengguna";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Lencana, type Nada } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import type { Peran } from "../../lib/peran";

const STATUS: Record<PeranTercatat["status"], { label: string; nada: Nada; ikon: LucideIcon }> = {
  berlaku: { label: "Berlaku", nada: "sukses", ikon: CircleCheck },
  akan_berlaku: { label: "Akan berlaku", nada: "info", ikon: Clock },
  berakhir: { label: "Berakhir", nada: "netral", ikon: CircleMinus },
};

const masaBerlaku = (p: PeranTercatat) =>
  `${formatTanggal(p.berlaku_mulai)} sampai ${p.berlaku_sampai ? formatTanggal(p.berlaku_sampai) : "tanpa batas"}`;

const namaPeran = (p: PeranTercatat) => (p.cakupan ? `${p.label} (${p.cakupan})` : p.label);

function DialogCabut({ peran, onTutup }: { peran: PeranTercatat; onTutup: () => void }) {
  const [alasan, setAlasan] = useState("");
  const [galat, setGalat] = useState<string>();
  const cabut = useCabutPeran();
  const { tampilkan } = useToast();
  const terdampak = peran.bimbingan_terdampak ?? 0;
  const kirim = () => {
    if (alasan.trim() === "") {
      setGalat("Tulis alasan pencabutan, mis. masa jabatan selesai.");
      return;
    }
    setGalat(undefined);
    cabut.mutate(
      { id: peran.id, alasan: alasan.trim() },
      {
        onSuccess: () => {
          tampilkan({ judul: "Peran dicabut", pesan: namaPeran(peran) });
          onTutup();
        },
      },
    );
  };
  return (
    <DialogForm
      judul="Cabut peran?"
      deskripsi={`${namaPeran(peran)}. Akses dari peran ini langsung hilang.`}
      labelKirim="Cabut peran"
      memproses={cabut.isPending}
      galat={cabut.isError ? pesanGalat(cabut.error) : null}
      onTutup={onTutup}
      onKirim={kirim}
    >
      {terdampak > 0 && (
        <p className="rounded-lg bg-amber-50 px-3 py-2 text-sm text-text">
          <strong>Masih membimbing {terdampak} mahasiswa di prodi ini.</strong> Setelah dicabut, Kaprodi perlu mengganti pembimbing mereka; peringatannya
          muncul di Inbox Kaprodi. Bila ia masih Dosen Pembimbing di prodi lain, ia tetap bisa memeriksa tugas mereka sampai diganti.
        </p>
      )}
      <FormField label="Alasan pencabutan" galat={galat}>
        {(p) => <Textarea {...p} value={alasan} onChange={(e) => setAlasan(e.target.value)} maxLength={1000} />}
      </FormField>
    </DialogForm>
  );
}

const ISIAN_KOSONG = { peran: "" as Peran | "", prodi: "", fakultas: "", mulai: "", sampai: "" };

function KartuBeriPeran({ id }: { id: string }) {
  const pilihan = usePilihanPengguna();
  const beri = useBeriPeran(id);
  const { tampilkan } = useToast();
  const [isian, setIsian] = useState(ISIAN_KOSONG);
  const dipilih = pilihan.data?.peran.find((p) => p.peran === isian.peran);
  const lengkap =
    !!dipilih && (dipilih.cakupan !== "prodi" || isian.prodi !== "") && (dipilih.cakupan !== "fakultas" || isian.fakultas !== "");
  const ubah = (baru: Partial<typeof ISIAN_KOSONG>) => {
    setIsian((lama) => ({ ...lama, ...baru }));
    beri.reset();
  };
  const kirim = (e: FormEvent) => {
    e.preventDefault();
    if (!dipilih || !lengkap) return;
    beri.mutate(
      {
        peran: dipilih.peran,
        prodi_id: dipilih.cakupan === "prodi" ? isian.prodi : undefined,
        fakultas: dipilih.cakupan === "fakultas" ? isian.fakultas : undefined,
        berlaku_mulai: isian.mulai || undefined,
        berlaku_sampai: isian.sampai || undefined,
      },
      {
        onSuccess: () => {
          tampilkan({ judul: "Peran diberikan", pesan: dipilih.label });
          setIsian(ISIAN_KOSONG);
        },
      },
    );
  };
  return (
    <Card aria-labelledby="judul-beri-peran">
      <CardHeader id="judul-beri-peran" judul="Beri peran baru" deskripsi="Mahasiswa, PIC Mitra, dan Mentor Mitra tidak diberikan di sini." />
      <CardBody>
        {pilihan.isError && (
          <p role="alert" className="text-sm font-medium text-danger">
            {pesanGalat(pilihan.error)}
          </p>
        )}
        <form onSubmit={kirim} className="flex flex-col gap-4" noValidate>
          <div className="grid gap-4 sm:grid-cols-2">
            <FormField label="Peran">
              {(p) => (
                <Select {...p} value={isian.peran} onChange={(e) => ubah({ peran: e.target.value as Peran | "", prodi: "", fakultas: "" })}>
                  <option value="">Pilih peran…</option>
                  {pilihan.data?.peran.map((x) => (
                    <option key={x.peran} value={x.peran}>
                      {x.label}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
            {dipilih?.cakupan === "prodi" && (
              <FormField label="Prodi">
                {(p) => (
                  <Select {...p} value={isian.prodi} onChange={(e) => ubah({ prodi: e.target.value })}>
                    <option value="">Pilih prodi…</option>
                    {pilihan.data?.prodi.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            )}
            {dipilih?.cakupan === "fakultas" && (
              <FormField label="Fakultas">
                {(p) => (
                  <Select {...p} value={isian.fakultas} onChange={(e) => ubah({ fakultas: e.target.value })}>
                    <option value="">Pilih fakultas…</option>
                    {pilihan.data?.fakultas.map((f) => (
                      <option key={f} value={f}>
                        {f}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            )}
            <FormField label="Berlaku mulai" petunjuk="Kosong = mulai sekarang.">
              {(p) => <Input {...p} type="date" value={isian.mulai} onChange={(e) => ubah({ mulai: e.target.value })} />}
            </FormField>
            <FormField label="Berlaku sampai" petunjuk="Hari terakhir berlaku. Kosong = tanpa batas.">
              {(p) => <Input {...p} type="date" value={isian.sampai} onChange={(e) => ubah({ sampai: e.target.value })} />}
            </FormField>
          </div>
          {beri.isError && (
            <p role="alert" className="text-sm font-medium text-danger">
              {pesanGalat(beri.error)}
            </p>
          )}
          <Button type="submit" className="w-full sm:w-fit" disabled={!lengkap} memproses={beri.isPending}>
            <UserPlus className="size-4" aria-hidden="true" />
            Beri peran
          </Button>
        </form>
      </CardBody>
    </Card>
  );
}

/** `/modul/pengguna/:id`: peran satu pengguna. */
export function HalamanDetailPengguna() {
  const { id = "" } = useParams();
  const q = useDetailPengguna(id);
  const [dicabut, setDicabut] = useState<PeranTercatat>();
  const u = q.data;
  return (
    <div className="flex flex-col gap-6">
      <Link to="/modul/pengguna" className={kelasButton("ghost", "-ml-3 w-fit")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Kembali ke daftar pengguna
      </Link>
      {q.isPending && (
        <p role="status" className="flex items-center gap-2 text-text-muted">
          <Loader2 className="size-5 animate-spin" aria-hidden="true" />
          Memuat pengguna…
        </p>
      )}
      {q.isError && (
        <p role="alert" className="font-semibold text-danger">
          {pesanGalat(q.error)}
        </p>
      )}
      {u && (
        <>
          <div>
            <h1 className="text-2xl font-extrabold text-navy">{u.nama}</h1>
            <p className="mt-1 break-all text-text-muted">{u.email}</p>
            <p className="text-sm text-text-muted">
              {u.tipe === "mitra" ? "Akun mitra" : u.tertaut_sso ? "Akun kampus, sudah pernah masuk lewat SSO" : "Akun kampus, belum pernah masuk"}
              {!u.aktif && " · nonaktif"}
              {u.nidn && ` · NIDN ${u.nidn}`}
            </p>
          </div>
          {u.diri_sendiri && (
            <p className="rounded-kartu border border-border bg-amber-50 px-4 py-3 text-sm text-text">
              Ini akun Anda. Peran Anda sendiri tidak dapat diubah; minta petugas Biro IT lain.
            </p>
          )}
          <Card aria-labelledby="judul-peran">
            <CardHeader id="judul-peran" judul="Peran yang tercatat" deskripsi="Masa berlaku dalam tanggal WIB." />
            {u.peran.length === 0 ? (
              <EmptyState
                ikon={ShieldOff}
                judul="Belum punya peran"
                deskripsi="Pengguna ini tidak bisa membuka modul apa pun sampai diberi peran."
              />
            ) : (
              <ul aria-label="Peran pengguna">
                {u.peran.map((p) => {
                  const s = STATUS[p.status];
                  return (
                    <li key={p.id} className="flex flex-col gap-2 border-b border-border px-4 py-3 last:border-0 sm:flex-row sm:items-center sm:justify-between sm:px-6">
                      <div>
                        <p className="font-semibold text-text">{namaPeran(p)}</p>
                        <p className="text-sm text-text-muted">{masaBerlaku(p)}</p>
                        {p.dikelola_di && <p className="text-sm text-text-muted">{p.dikelola_di}</p>}
                      </div>
                      <div className="flex flex-wrap items-center gap-2">
                        <Lencana ikon={s.ikon} nada={s.nada}>
                          {s.label}
                        </Lencana>
                        {p.boleh_dicabut && (
                          <Button varian="outline" aria-label={`Cabut peran ${p.label}`} onClick={() => setDicabut(p)}>
                            Cabut
                          </Button>
                        )}
                      </div>
                    </li>
                  );
                })}
              </ul>
            )}
          </Card>
          {u.boleh_diberi_peran && <KartuBeriPeran id={u.id} />}
          {u.tipe === "mitra" && <p className="text-sm text-text-muted">Peran akun mitra dikelola di modul Mitra, bukan di sini.</p>}
        </>
      )}
      {dicabut && <DialogCabut peran={dicabut} onTutup={() => setDicabut(undefined)} />}
    </div>
  );
}
