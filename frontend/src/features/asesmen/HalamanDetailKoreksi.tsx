import { ArrowLeft } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { useAksiKoreksi, useKoreksi } from "../../api/asesmen";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { angka, LencanaKoreksi } from "./lencana";

function DialogTolak({ id, onTutup }: { id: string; onTutup: () => void }) {
  const aksi = useAksiKoreksi(id);
  const { tampilkan } = useToast();
  const [catatan, setCatatan] = useState("");
  const [galat, setGalat] = useState<string>();
  return (
    <DialogForm
      judul="Tolak Koreksi Nilai"
      deskripsi="Tulis catatan supaya Kaprodi tahu apa yang perlu diperbaiki sebelum mengajukan lagi. Nilai tidak berubah."
      labelKirim="Tolak koreksi"
      onTutup={onTutup}
      onKirim={() => {
        if (!catatan.trim()) return setGalat("Tulis catatan penolakan.");
        setGalat(undefined);
        aksi.mutate(
          { aksi: "tolak", catatan: catatan.trim() },
          {
            onSuccess: () => {
              tampilkan({ judul: "Koreksi ditolak", pesan: "Kaprodi diberi tahu." });
              onTutup();
            },
          },
        );
      }}
      memproses={aksi.isPending}
      galat={galat ?? (aksi.isError ? pesanGalat(aksi.error) : null)}
    >
      <FormField label="Catatan penolakan">{(p) => <Textarea {...p} rows={3} maxLength={2000} value={catatan} onChange={(e) => setCatatan(e.target.value)} />}</FormField>
    </DialogForm>
  );
}

/** Detail Koreksi Nilai: skor lama dan baru, dampak pada nilai akhir (dihitung server), dan putusan BAA. */
export function HalamanDetailKoreksi() {
  const { id = "" } = useParams();
  const koreksi = useKoreksi(id);
  const aksi = useAksiKoreksi(id);
  const { tampilkan } = useToast();
  const [dialog, setDialog] = useState<"setujui" | "tolak" | null>(null);

  return (
    <div>
      <Link to="/modul/asesmen/koreksi" className={kelasButton("ghost", "-ml-3 mb-2")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Semua koreksi
      </Link>
      {koreksi.isPending ? (
        <p className="text-sm text-text-muted">Memuat koreksi…</p>
      ) : koreksi.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(koreksi.error)}
        </p>
      ) : (
        (() => {
          const k = koreksi.data;
          const bisaSetuju = k.aksi_tersedia.includes("setujui");
          const bisaTolak = k.aksi_tersedia.includes("tolak");
          return (
            <div className="flex flex-col gap-4">
              <Card>
                <CardHeader
                  judul={`Koreksi Nilai ${k.mahasiswa}`}
                  deskripsi={`${k.nim} · diajukan ${k.diajukan_oleh.nama}, ${formatTanggalJam(k.diajukan_pada)}`}
                  aksi={<LencanaKoreksi status={k.status} />}
                />
                <CardBody className="flex flex-col gap-3 text-[15px]">
                  <p className="text-text">
                    <strong>Alasan:</strong> {k.alasan}
                  </p>
                  {k.diputus_oleh && (
                    <p className="text-text-muted">
                      Diputus {k.diputus_oleh.nama}
                      {k.diputus_pada ? `, ${formatTanggalJam(k.diputus_pada)}` : ""}
                      {k.catatan_putusan ? ` · ${k.catatan_putusan}` : ""}
                    </p>
                  )}
                </CardBody>
              </Card>
              <Card aria-labelledby="judul-perubahan">
                <CardHeader id="judul-perubahan" judul="Perubahan skor" />
                <CardBody>
                  <ul className="flex flex-col gap-2" aria-label="Perubahan skor">
                    {k.perubahan.map((p) => (
                      <li key={`${p.semester}-${p.komponen}`} className="text-[15px] text-text">
                        Semester {p.semester} · {p.komponen}: {angka(p.skor_lama)} menjadi <strong>{angka(p.skor_baru)}</strong>
                      </li>
                    ))}
                  </ul>
                </CardBody>
              </Card>
              <Card aria-labelledby="judul-dampak">
                <CardHeader id="judul-dampak" judul="Dampak pada nilai" deskripsi={k.status === "diajukan" ? "Perkiraan dari skor sekarang; dihitung ulang saat diputus." : "Dibekukan saat putusan."} />
                <CardBody className="flex flex-col gap-1 text-[15px] text-text">
                  {k.dampak.semester.map((s) => (
                    <p key={s.semester}>
                      Semester {s.semester}: {angka(s.lama)} menjadi <strong>{angka(s.baru)}</strong>
                    </p>
                  ))}
                  <p>
                    Nilai akhir: {angka(k.dampak.nilai_akhir_lama)} ({k.dampak.huruf_lama}) menjadi{" "}
                    <strong>
                      {angka(k.dampak.nilai_akhir_baru)} ({k.dampak.huruf_baru})
                    </strong>
                  </p>
                </CardBody>
              </Card>
              {(bisaSetuju || bisaTolak) && (
                <Card>
                  <CardHeader judul="Putusan BAA" />
                  <CardBody className="flex flex-col gap-2 sm:flex-row">
                    {bisaSetuju && <Button onClick={() => setDialog("setujui")}>Setujui dan posting ulang</Button>}
                    {bisaTolak && (
                      <Button varian="outline" onClick={() => setDialog("tolak")}>
                        Tolak
                      </Button>
                    )}
                  </CardBody>
                </Card>
              )}
              <ConfirmDialog
                terbuka={dialog === "setujui"}
                onTutup={() => setDialog(null)}
                judul="Setujui Koreksi Nilai?"
                deskripsi="Skor menjadi versi baru, nilai dihitung ulang, dan rekognisi versi berikutnya dikirim ke SIAKAD. Versi lama tetap tersimpan."
                labelKonfirmasi="Setujui dan posting ulang"
                memproses={aksi.isPending}
                galat={aksi.isError ? pesanGalat(aksi.error) : null}
                onKonfirmasi={() =>
                  aksi.mutate(
                    { aksi: "setujui" },
                    {
                      onSuccess: () => {
                        setDialog(null);
                        tampilkan({ judul: "Koreksi disetujui", pesan: "Nilai diposting ulang ke SIAKAD." });
                      },
                    },
                  )
                }
              />
              {dialog === "tolak" && <DialogTolak id={k.id} onTutup={() => setDialog(null)} />}
            </div>
          );
        })()
      )}
    </div>
  );
}
