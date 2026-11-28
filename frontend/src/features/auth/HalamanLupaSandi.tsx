import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation } from "@tanstack/react-query";
import { CircleCheck } from "lucide-react";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Link, Navigate } from "react-router-dom";
import { z } from "zod";
import { klien } from "../../api/klien";
import { useSaya } from "../../api/kueri";
import { Button, kelasButton } from "../../components/ui/Button";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { GalatPermintaan, pesanGalat } from "../../lib/galat";
import { KerangkaMasuk } from "./KerangkaMasuk";
import { PETUNJUK_SANDI, isianSandiBaru, samaDenganUlangan, wajibGantiSandi } from "./sandi";

const skemaEmail = z.object({
  email: z.string().trim().min(1, "Isi email akun mitra Anda.").email("Email belum benar. Contoh: nama@perusahaan.co.id"),
});
const skemaReset = z
  .object({ kode: z.string().regex(/^\d{6}$/, "Kode terdiri dari 6 angka yang dikirim ke email Anda."), ...isianSandiBaru })
  .refine(samaDenganUlangan.cek, samaDenganUlangan.galat);

type Permintaan = { email: string; tantangan_id: string };

function PesanGalat({ galat }: { galat: unknown }) {
  return (
    <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
      {pesanGalat(galat)}
    </p>
  );
}

function FormEmail({ onTerkirim }: { onTerkirim: (p: Permintaan) => void }) {
  const form = useForm<z.infer<typeof skemaEmail>>({ resolver: zodResolver(skemaEmail) });
  const minta = useMutation({
    mutationFn: async (v: z.infer<typeof skemaEmail>) => {
      const { data, error, response } = await klien.POST("/api/auth/mitra/lupa-sandi", { body: v });
      if (!data) throw new GalatPermintaan(response.status, error);
      return { email: v.email, tantangan_id: data.tantangan_id };
    },
    onSuccess: onTerkirim,
  });
  return (
    <form key="email" onSubmit={form.handleSubmit((v) => minta.mutate(v))} className="mt-4 flex flex-col gap-4" noValidate>
      <FormField label="Email akun mitra" galat={form.formState.errors.email?.message}>
        {(p) => <Input {...p} type="email" autoComplete="username" {...form.register("email")} />}
      </FormField>
      {minta.isError && <PesanGalat galat={minta.error} />}
      <Button type="submit" memproses={minta.isPending}>
        Kirim kode
      </Button>
    </form>
  );
}

function FormReset({ permintaan, onSelesai, onUlang }: { permintaan: Permintaan; onSelesai: () => void; onUlang: () => void }) {
  const form = useForm<z.infer<typeof skemaReset>>({ resolver: zodResolver(skemaReset) });
  const reset = useMutation({
    mutationFn: async (v: z.infer<typeof skemaReset>) => {
      const { error, response } = await klien.POST("/api/auth/mitra/reset-sandi", {
        body: { ...permintaan, kode: v.kode, sandi_baru: v.sandi_baru },
      });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: onSelesai,
  });
  const galat = form.formState.errors;
  return (
    <form key="reset" onSubmit={form.handleSubmit((v) => reset.mutate(v))} className="mt-4 flex flex-col gap-4" noValidate>
      <p role="status" className="text-sm text-text-muted">
        Bila <strong className="break-all text-text">{permintaan.email}</strong> terdaftar sebagai akun mitra aktif, kami mengirim kode 6 angka ke sana.
        Kode berlaku beberapa menit. Belum ada email? Periksa folder spam dan pastikan alamatnya benar.
      </p>
      <FormField label="Kode dari email" galat={galat.kode?.message}>
        {(p) => <Input {...p} inputMode="numeric" autoComplete="one-time-code" maxLength={6} {...form.register("kode")} />}
      </FormField>
      <FormField label="Kata sandi baru" petunjuk={PETUNJUK_SANDI} galat={galat.sandi_baru?.message}>
        {(p) => <Input {...p} type="password" autoComplete="new-password" {...form.register("sandi_baru")} />}
      </FormField>
      <FormField label="Ulangi kata sandi baru" galat={galat.ulangi?.message}>
        {(p) => <Input {...p} type="password" autoComplete="new-password" {...form.register("ulangi")} />}
      </FormField>
      {reset.isError && <PesanGalat galat={reset.error} />}
      <Button type="submit" memproses={reset.isPending}>
        Simpan kata sandi baru
      </Button>
      <Button varian="ghost" onClick={onUlang}>
        Minta kode baru
      </Button>
    </form>
  );
}

/** `/lupa-sandi`: reset kata sandi akun mitra dengan kode dari email. */
export function HalamanLupaSandi() {
  const saya = useSaya();
  const [permintaan, setPermintaan] = useState<Permintaan>();
  const [selesai, setSelesai] = useState(false);

  if (wajibGantiSandi(saya.error)) return <Navigate to="/ganti-sandi" replace />;
  if (saya.data) return <Navigate to="/" replace />;

  return (
    <KerangkaMasuk pengantar="Atur ulang kata sandi akun mitra. Akun kampus memakai SSO.">
      <h2 className="text-xl font-bold text-navy">Lupa kata sandi</h2>
      {selesai ? (
        <div className="mt-4 flex flex-col gap-4">
          <p role="status" className="flex items-start gap-2 text-sm text-text">
            <CircleCheck className="mt-0.5 size-5 shrink-0 text-success" aria-hidden="true" />
            Kata sandi berhasil diganti, dan semua perangkat yang memakai akun ini sudah dikeluarkan.
          </p>
          <Link to="/login?cara=mitra" className={kelasButton("primary")}>
            Masuk dengan kata sandi baru
          </Link>
        </div>
      ) : (
        <>
          {permintaan ? (
            <FormReset permintaan={permintaan} onSelesai={() => setSelesai(true)} onUlang={() => setPermintaan(undefined)} />
          ) : (
            <FormEmail onTerkirim={setPermintaan} />
          )}
          <Link to="/login?cara=mitra" className={kelasButton("ghost", "mt-3 w-full")}>
            Kembali ke halaman masuk
          </Link>
        </>
      )}
    </KerangkaMasuk>
  );
}
