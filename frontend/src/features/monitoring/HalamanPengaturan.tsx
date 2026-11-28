import { useState } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useAturWhatsapp, useWhatsapp } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

const FORMAT_NOMOR = /^\+[1-9][0-9]{7,14}$/;

/**
 * Pengaturan milik sendiri: kata sandi (akun mitra) dan notifikasi. Nomor WhatsApp opsional dan hanya dipakai untuk pemberitahuan (pengingat logbook
 * dan sejenisnya), tidak pernah untuk tindakan. Tersimpan hanya bila Anda menyetujui (UU 27/2022); dapat dihapus kapan saja.
 */
export function HalamanPengaturan() {
  const status = useWhatsapp();
  const atur = useAturWhatsapp();
  const { tampilkan } = useToast();
  const [nomor, setNomor] = useState("");
  const [setuju, setSetuju] = useState(false);
  const mitra = useSaya().data?.tipe === "mitra";
  const [galat, setGalat] = useState<{ nomor?: string; setuju?: string }>({});

  const simpan = () => {
    const g: typeof galat = {};
    if (!FORMAT_NOMOR.test(nomor.trim())) g.nomor = "Tulis nomor format internasional tanpa spasi atau tanda hubung, misalnya +6281234567890.";
    if (!setuju) g.setuju = "Centang persetujuan agar nomor dapat disimpan.";
    setGalat(g);
    if (g.nomor || g.setuju) return;
    atur.mutate(
      { nomor: nomor.trim(), setuju: true },
      {
        onSuccess: () => {
          tampilkan({ judul: "Nomor tersimpan", pesan: "Pengingat dapat dikirim lewat WhatsApp." });
          setNomor("");
          setSetuju(false);
        },
      },
    );
  };

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Pengaturan</h1>
      <p className="mb-4 text-sm text-text-muted">Cara portal memberi tahu Anda. Pemberitahuan tidak pernah meminta kata sandi, kode, atau persetujuan.</p>
      {mitra && (
        <Card className="mb-4">
          <CardHeader judul="Kata sandi" deskripsi="Dipakai untuk masuk sebagai akun mitra, bersama kode yang dikirim ke email Anda." />
          <CardBody>
            <Link to="/ganti-sandi" className={kelasButton("outline", "w-full sm:w-auto")}>
              Ganti kata sandi
            </Link>
          </CardBody>
        </Card>
      )}
      <Card>
        <CardHeader judul="Nomor WhatsApp" deskripsi="Opsional. Tanpa nomor, pemberitahuan tetap sampai lewat email dan terlihat di aplikasi." />
        <CardBody className="flex flex-col gap-4">
          {status.isPending ? (
            <p className="text-sm text-text-muted">Memuat…</p>
          ) : status.isError ? (
            <p role="alert" className="text-sm font-medium text-danger">
              {pesanGalat(status.error)}
            </p>
          ) : (
            <>
              <p className="text-sm text-text">
                {status.data.nomor_tersamar ? (
                  <>
                    Nomor tersimpan: <strong>{status.data.nomor_tersamar}</strong>
                  </>
                ) : (
                  "Belum ada nomor tersimpan."
                )}
              </p>
              <form
                noValidate
                className="flex flex-col gap-4"
                onSubmit={(e) => {
                  e.preventDefault();
                  simpan();
                }}
              >
                <FormField label={status.data.nomor_tersamar ? "Ganti nomor" : "Nomor WhatsApp"} galat={galat.nomor} petunjuk="Format internasional, misalnya +6281234567890.">
                  {(p) => <Input {...p} type="tel" inputMode="tel" autoComplete="tel" value={nomor} onChange={(e) => setNomor(e.target.value)} />}
                </FormField>
                <div className="flex flex-col gap-1.5">
                  <label className="flex min-h-11 items-start gap-3 text-sm">
                    <input type="checkbox" className="mt-1 size-5 shrink-0" checked={setuju} onChange={(e) => setSetuju(e.target.checked)} aria-describedby={galat.setuju ? "galat-setuju" : undefined} />
                    <span>Saya menyetujui portal mengirim pemberitahuan ke nomor ini lewat WhatsApp. Nomor hanya dipakai untuk pemberitahuan dan dapat saya hapus kapan saja.</span>
                  </label>
                  {galat.setuju && (
                    <p id="galat-setuju" role="alert" className="text-sm font-medium text-danger">
                      {galat.setuju}
                    </p>
                  )}
                </div>
                {atur.isError && (
                  <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                    {pesanGalat(atur.error)}
                  </p>
                )}
                <div className="flex flex-col gap-2 sm:flex-row">
                  <Button type="submit" memproses={atur.isPending}>
                    Simpan nomor
                  </Button>
                  {status.data.nomor_tersamar && (
                    <Button
                      varian="outline"
                      disabled={atur.isPending}
                      onClick={() => atur.mutate({ nomor: null, setuju: false }, { onSuccess: () => tampilkan({ judul: "Nomor dihapus", pesan: "Persetujuan Anda ikut dicabut." }) })}
                    >
                      Hapus nomor
                    </Button>
                  )}
                </div>
              </form>
            </>
          )}
        </CardBody>
      </Card>
    </div>
  );
}
