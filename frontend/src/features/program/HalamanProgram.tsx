import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CalendarPlus, Lock, LockOpen, Pencil, Route } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { klien } from "../../api/klien";
import { useBolehKelolaProgram, usePeriode, useProgram, useSkema } from "../../api/program";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardHeader } from "../../components/ui/Card";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";

type Periode = components["schemas"]["PeriodeDto"];
type Program = components["schemas"]["ProgramDto"];

function DialogPeriode({ awal, onTutup }: { awal?: Periode; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [nama, setNama] = useState(awal?.nama ?? "");
  const [buka, setBuka] = useState(awal?.tanggal_buka ?? "");
  const [tutup, setTutup] = useState(awal?.tanggal_tutup ?? "");
  const [galatLokal, setGalatLokal] = useState<string>();

  const simpan = useMutation({
    mutationFn: async () => {
      const body = { nama: nama.trim(), tanggal_buka: buka, tanggal_tutup: tutup };
      return awal
        ? pastikan(await klien.PUT("/api/periode/{id}", { params: { path: { id: awal.id } }, body }))
        : pastikan(await klien.POST("/api/periode", { body }));
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["periode"] });
      tampilkan({ judul: awal ? "Periode diperbarui" : "Periode dibuat" });
      onTutup();
    },
  });

  const kirim = () => {
    if (!nama.trim() || !buka || !tutup) {
      setGalatLokal("Lengkapi nama, tanggal buka, dan tanggal tutup.");
      return;
    }
    setGalatLokal(undefined);
    simpan.mutate();
  };

  return (
    <DialogForm
      judul={awal ? "Ubah periode" : "Periode baru"}
      deskripsi="Satu periode adalah satu angkatan Immersion selama satu tahun."
      labelKirim="Simpan"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={simpan.isPending}
      galat={galatLokal ?? (simpan.isError ? pesanGalat(simpan.error) : null)}
    >
      <FormField label="Nama periode" petunjuk="Contoh: Angkatan 2026/2027">
        {(p) => <Input {...p} value={nama} onChange={(e) => setNama(e.target.value)} maxLength={100} />}
      </FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Tanggal buka">{(p) => <Input {...p} type="date" value={buka} onChange={(e) => setBuka(e.target.value)} />}</FormField>
        <FormField label="Tanggal tutup">{(p) => <Input {...p} type="date" value={tutup} onChange={(e) => setTutup(e.target.value)} />}</FormField>
      </div>
    </DialogForm>
  );
}

function DialogProgramBaru({ periode, onTutup }: { periode: Periode; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const skema = useSkema();
  const semua = useProgram();
  const [skemaId, setSkemaId] = useState("");
  const [kuota, setKuota] = useState("");
  const [salinId, setSalinId] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();

  // Aturan yang dapat disalin: skema yang sama, dari periode lain.
  const sumber = (semua.data ?? []).filter((p) => p.skema_id === skemaId && p.periode_id !== periode.id);

  const simpan = useMutation({
    mutationFn: async () =>
      pastikan(
        await klien.POST("/api/program", {
          body: { periode_id: periode.id, skema_id: skemaId, kuota: Number(kuota), salin_dari_aturan_id: salinId || undefined },
        }),
      ),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["program"] });
      tampilkan({ judul: "Program dibuka", pesan: "Lengkapi Aturan Skemanya sebelum Gate Program Readiness." });
      onTutup();
    },
  });

  const kirim = () => {
    if (!skemaId || !Number.isInteger(Number(kuota)) || Number(kuota) < 1) {
      setGalatLokal("Pilih skema dan isi kuota berupa bilangan bulat minimal 1.");
      return;
    }
    setGalatLokal(undefined);
    simpan.mutate();
  };

  return (
    <DialogForm
      judul="Buka Program"
      deskripsi={`Satu skema pada ${periode.nama}. Aturan Skema awalnya kosong atau disalin dari periode sebelumnya.`}
      labelKirim="Buka Program"
      onTutup={onTutup}
      onKirim={kirim}
      memproses={simpan.isPending}
      galat={galatLokal ?? (simpan.isError ? pesanGalat(simpan.error) : null)}
    >
      <FormField label="Skema">
        {(p) => (
          <Select {...p} value={skemaId} onChange={(e) => { setSkemaId(e.target.value); setSalinId(""); }}>
            <option value="">Pilih skema</option>
            {(skema.data ?? []).map((s) => (
              <option key={s.id} value={s.id}>
                {s.nama}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Kuota peserta">{(p) => <Input {...p} inputMode="numeric" value={kuota} onChange={(e) => setKuota(e.target.value)} />}</FormField>
      {skemaId && (
        <FormField label="Salin aturan dari" petunjuk="Versi baru dibuat dari aturan periode sebelumnya; aturan lama tidak berubah.">
          {(p) => (
            <Select {...p} value={salinId} onChange={(e) => setSalinId(e.target.value)}>
              <option value="">Mulai dari aturan kosong</option>
              {sumber.map((s) => (
                <option key={s.id} value={s.aturan_skema_id}>
                  Versi {s.aturan_versi} {s.aturan_terkunci ? "(terkunci)" : ""}
                </option>
              ))}
            </Select>
          )}
        </FormField>
      )}
    </DialogForm>
  );
}

function DialogKuota({ program, onTutup }: { program: Program; onTutup: () => void }) {
  const klienKueri = useQueryClient();
  const { tampilkan } = useToast();
  const [kuota, setKuota] = useState(String(program.kuota));
  const simpan = useMutation({
    mutationFn: async () => pastikan(await klien.PUT("/api/program/{id}", { params: { path: { id: program.id } }, body: { kuota: Number(kuota) } })),
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["program"] });
      tampilkan({ judul: "Kuota diperbarui" });
      onTutup();
    },
  });
  return (
    <DialogForm
      judul={`Ubah kuota ${program.skema}`}
      deskripsi="Kuota dapat diubah selama Program belum dibuka untuk pendaftaran."
      labelKirim="Simpan"
      onTutup={onTutup}
      onKirim={() => simpan.mutate()}
      memproses={simpan.isPending}
      galat={simpan.isError ? pesanGalat(simpan.error) : null}
    >
      <FormField label="Kuota peserta">{(p) => <Input {...p} inputMode="numeric" value={kuota} onChange={(e) => setKuota(e.target.value)} />}</FormField>
    </DialogForm>
  );
}

export function HalamanProgram() {
  const periode = usePeriode();
  const kelola = useBolehKelolaProgram();
  const [dipilih, setDipilih] = useState<string>("");
  const [dialog, setDialog] = useState<"periode-baru" | "periode-ubah" | "program-baru" | null>(null);
  const [kuotaProgram, setKuotaProgram] = useState<Program | null>(null);

  const daftarPeriode = periode.data ?? [];
  const aktif = daftarPeriode.find((p) => p.id === dipilih) ?? daftarPeriode[0];
  const program = useProgram(aktif?.id);

  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-extrabold text-navy">Program dan Aturan Skema</h1>

      <Card aria-labelledby="judul-periode">
        <CardHeader
          id="judul-periode"
          judul="Periode"
          deskripsi="Satu periode adalah satu angkatan Immersion."
          aksi={
            kelola && (
              <Button varian="outline" onClick={() => setDialog("periode-baru")}>
                <CalendarPlus className="size-4" aria-hidden="true" />
                Periode baru
              </Button>
            )
          }
        />
        {periode.isPending ? (
          <p className="px-4 py-6 text-sm text-text-muted sm:px-6" role="status">
            Memuat periode…
          </p>
        ) : periode.isError ? (
          <p role="alert" className="px-4 py-6 text-sm font-medium text-danger sm:px-6">
            {pesanGalat(periode.error)}
          </p>
        ) : !aktif ? (
          <EmptyState
            ikon={CalendarPlus}
            judul="Belum ada periode"
            deskripsi="Buat periode pertama (satu angkatan Immersion), lalu buka Program per skema di dalamnya."
            aksi={kelola ? <Button onClick={() => setDialog("periode-baru")}>Buat periode</Button> : undefined}
          />
        ) : (
          <div className="flex flex-wrap items-end gap-3 px-4 py-4 sm:px-6">
            <div className="min-w-56 flex-1">
              <FormField label="Periode yang dilihat">
                {(p) => (
                  <Select {...p} value={aktif.id} onChange={(e) => setDipilih(e.target.value)}>
                    {daftarPeriode.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.nama}
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            <p className="pb-2.5 text-sm text-text-muted">
              {formatTanggal(aktif.tanggal_buka)} sampai {formatTanggal(aktif.tanggal_tutup)}
            </p>
            {kelola && (
              <Button varian="ghost" onClick={() => setDialog("periode-ubah")}>
                <Pencil className="size-4" aria-hidden="true" />
                Ubah
              </Button>
            )}
          </div>
        )}
      </Card>

      {aktif && (
        <Card aria-labelledby="judul-program">
          <CardHeader
            id="judul-program"
            judul={`Program ${aktif.nama}`}
            deskripsi="Satu Program per skema per periode, dengan kuota dan Aturan Skema sendiri."
            aksi={kelola && <Button onClick={() => setDialog("program-baru")}>Buka Program</Button>}
          />
          {program.isPending ? (
            <p className="px-4 py-6 text-sm text-text-muted sm:px-6" role="status">
              Memuat Program…
            </p>
          ) : program.isError ? (
            <p role="alert" className="px-4 py-6 text-sm font-medium text-danger sm:px-6">
              {pesanGalat(program.error)}
            </p>
          ) : program.data.length === 0 ? (
            <EmptyState
              ikon={Route}
              judul="Belum ada Program di periode ini"
              deskripsi="Buka Program untuk tiap skema yang akan berjalan pada periode ini, lalu isi Aturan Skemanya."
              aksi={kelola ? <Button onClick={() => setDialog("program-baru")}>Buka Program</Button> : undefined}
            />
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-[15px]">
                <caption className="sr-only">Program per skema pada {aktif.nama}</caption>
                <thead>
                  <tr className="border-b border-border text-sm text-text-muted">
                    <th scope="col" className="px-4 py-2.5 font-semibold sm:px-6">Skema</th>
                    <th scope="col" className="px-4 py-2.5 font-semibold sm:px-6">Kuota</th>
                    <th scope="col" className="px-4 py-2.5 font-semibold sm:px-6">Aturan Skema</th>
                  </tr>
                </thead>
                <tbody>
                  {program.data.map((p) => (
                    <tr key={p.id} className="border-b border-border last:border-0">
                      <td className="px-4 py-3 font-semibold sm:px-6">{p.skema}</td>
                      <td className="px-4 py-3 sm:px-6">
                        <span className="mr-2">{p.kuota}</span>
                        {kelola && (
                          <Button varian="ghost" aria-label={`Ubah kuota ${p.skema}`} onClick={() => setKuotaProgram(p)}>
                            <Pencil className="size-4" aria-hidden="true" />
                          </Button>
                        )}
                      </td>
                      <td className="px-4 py-3 sm:px-6">
                        <div className="flex flex-wrap items-center gap-3">
                          <span
                            className={
                              "inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-sm font-semibold " +
                              (p.aturan_terkunci ? "bg-slate-100 text-slate-700" : "bg-blue-50 text-primary")
                            }
                          >
                            {p.aturan_terkunci ? <Lock className="size-4" aria-hidden="true" /> : <LockOpen className="size-4" aria-hidden="true" />}
                            Versi {p.aturan_versi} · {p.aturan_terkunci ? "Terkunci" : "Dapat diubah"}
                          </span>
                          <Link to={`/modul/program/aturan/${p.aturan_skema_id}`} className={kelasButton("outline")} aria-label={`${kelola && !p.aturan_terkunci ? "Atur" : "Lihat"} aturan ${p.skema}`}>
                            {kelola && !p.aturan_terkunci ? "Atur aturan" : "Lihat aturan"}
                          </Link>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      )}

      {dialog === "periode-baru" && <DialogPeriode onTutup={() => setDialog(null)} />}
      {dialog === "periode-ubah" && aktif && <DialogPeriode awal={aktif} onTutup={() => setDialog(null)} />}
      {dialog === "program-baru" && aktif && <DialogProgramBaru periode={aktif} onTutup={() => setDialog(null)} />}
      {kuotaProgram && <DialogKuota program={kuotaProgram} onTutup={() => setKuotaProgram(null)} />}
    </div>
  );
}
