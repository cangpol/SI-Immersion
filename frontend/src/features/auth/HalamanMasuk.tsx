import { zodResolver } from "@hookform/resolvers/zod";
import * as Tabs from "@radix-ui/react-tabs";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Navigate, useNavigate, useSearchParams } from "react-router-dom";
import { z } from "zod";
import { klien } from "../../api/klien";
import { useSaya } from "../../api/kueri";
import { Button, kelasButton } from "../../components/ui/Button";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { cn } from "../../lib/cn";
import { GalatPermintaan, pesanGalat } from "../../lib/galat";

const skemaMitra = z.object({
  email: z.string().trim().min(1, "Isi email akun mitra Anda.").email("Email belum benar. Contoh: nama@perusahaan.co.id"),
  kata_sandi: z.string().min(1, "Isi kata sandi Anda."),
});
const skemaOtp = z.object({
  kode: z.string().regex(/^\d{6}$/, "Kode terdiri dari 6 angka yang dikirim ke email Anda."),
});

const KELAS_TAB =
  "flex min-h-11 flex-1 items-center justify-center rounded-lg px-3 text-[15px] font-semibold text-text-muted " +
  "data-[state=active]:bg-card data-[state=active]:text-primary data-[state=active]:shadow-kartu";

function FormMitra() {
  const klienKueri = useQueryClient();
  const navigasi = useNavigate();
  const [tantangan, setTantangan] = useState<string | null>(null);

  const formMitra = useForm<z.infer<typeof skemaMitra>>({ resolver: zodResolver(skemaMitra) });
  const formOtp = useForm<z.infer<typeof skemaOtp>>({ resolver: zodResolver(skemaOtp) });

  const masuk = useMutation({
    mutationFn: async (v: z.infer<typeof skemaMitra>) => {
      const { data, error, response } = await klien.POST("/api/auth/mitra/masuk", { body: v });
      if (!data) throw new GalatPermintaan(response.status, error);
      return data;
    },
    onSuccess: (d) => setTantangan(d.tantangan_id),
  });
  const otp = useMutation({
    mutationFn: async (v: z.infer<typeof skemaOtp>) => {
      const { error, response } = await klien.POST("/api/auth/mitra/otp", { body: { tantangan_id: tantangan!, kode: v.kode } });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["saya"] });
      navigasi("/", { replace: true });
    },
  });

  if (tantangan) {
    return (
      <form key="otp" onSubmit={formOtp.handleSubmit((v) => otp.mutate(v))} className="flex flex-col gap-4" noValidate>
        <p className="text-sm text-text-muted">Kami mengirim kode 6 angka ke email Anda. Kode berlaku beberapa menit.</p>
        <FormField label="Kode dari email" galat={formOtp.formState.errors.kode?.message}>
          {(p) => <Input {...p} inputMode="numeric" autoComplete="one-time-code" maxLength={6} {...formOtp.register("kode")} />}
        </FormField>
        {otp.isError && (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(otp.error)}
          </p>
        )}
        <Button type="submit" memproses={otp.isPending}>
          Verifikasi dan masuk
        </Button>
        <Button varian="ghost" onClick={() => setTantangan(null)}>
          Ulangi dari awal
        </Button>
      </form>
    );
  }

  return (
    <form key="mitra" onSubmit={formMitra.handleSubmit((v) => masuk.mutate(v))} className="flex flex-col gap-4" noValidate>
      <FormField label="Email" galat={formMitra.formState.errors.email?.message}>
        {(p) => <Input {...p} type="email" autoComplete="username" {...formMitra.register("email")} />}
      </FormField>
      <FormField label="Kata sandi" galat={formMitra.formState.errors.kata_sandi?.message}>
        {(p) => <Input {...p} type="password" autoComplete="current-password" {...formMitra.register("kata_sandi")} />}
      </FormField>
      {masuk.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(masuk.error)}
        </p>
      )}
      <Button type="submit" memproses={masuk.isPending}>
        Lanjut
      </Button>
    </form>
  );
}

/** Akun contoh dari backend/seeds (dev.sql, dev_dummy*.sql). Hanya dipakai di mode pengembangan. */
const AKUN_DEMO = [
  { peran: "Mahasiswa", nama: "Mahasiswa Contoh 1", email: "mhs1@contoh.upitra.test" },
  { peran: "Mentor Mitra", nama: "Mentor Mitra Contoh", email: "mentor@mitra-a.contoh.test" },
  { peran: "Dosen Pembimbing", nama: "Dosen Pembimbing Contoh", email: "dosen@contoh.upitra.test" },
  { peran: "Staf Biro Immersion", nama: "Staf Biro Immersion Contoh", email: "staf.biro@contoh.upitra.test" },
  { peran: "Admin (Biro IT)", nama: "Biro IT Contoh", email: "it@contoh.upitra.test" },
] as const;

/** Hanya dibuat saat pengembangan (`npm run dev`); tidak ikut ke build produksi. Server juga menolak di production. */
function MasukPengembangan() {
  const klienKueri = useQueryClient();
  const navigasi = useNavigate();
  const { register, handleSubmit, setValue } = useForm<{ email: string }>({ defaultValues: { email: "staf.biro@contoh.upitra.test" } });
  const masuk = useMutation({
    mutationFn: async (v: { email: string }) => {
      const { error, response } = await klien.POST("/api/auth/dev/masuk", { body: v });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: async () => {
      await klienKueri.invalidateQueries({ queryKey: ["saya"] });
      navigasi("/", { replace: true });
    },
  });
  return (
    <form onSubmit={handleSubmit((v) => masuk.mutate(v))} className="mt-6 flex flex-col gap-3 rounded-lg border border-dashed border-border p-4">
      <p className="text-sm font-semibold text-text">Mode pengembangan</p>
      <div role="group" aria-label="Akun demo" className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {AKUN_DEMO.map((a) => (
          <button
            key={a.email}
            type="button"
            disabled={masuk.isPending}
            onClick={() => {
              setValue("email", a.email);
              masuk.mutate({ email: a.email });
            }}
            className="flex min-h-11 flex-col items-start justify-center rounded-lg border border-border bg-card px-3 py-2 text-left transition-colors hover:bg-surface focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-60"
          >
            <span className="text-sm font-semibold text-navy">{a.peran}</span>
            <span className="text-xs text-text-muted">{a.nama}</span>
          </button>
        ))}
      </div>
      <FormField label="Masuk sebagai (email akun contoh)">{(p) => <Input {...p} {...register("email")} />}</FormField>
      {masuk.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(masuk.error)}
        </p>
      )}
      <Button type="submit" varian="outline" memproses={masuk.isPending}>
        Masuk (pengembangan)
      </Button>
    </form>
  );
}

export function HalamanMasuk() {
  const saya = useSaya();
  const [params] = useSearchParams();
  const kodeGalat = params.get("galat");

  if (saya.data) return <Navigate to="/" replace />;

  return (
    <div className="flex min-h-screen items-center justify-center px-4 py-8">
      <div className="w-full max-w-md">
        <div className="mb-6 flex flex-col items-center gap-3 text-center">
          <img src="/logo.png" alt="Logo IMMERSION Universitas Pignatelli Triputra" width={72} height={72} className="size-[72px]" />
          <div>
            <h1 className="text-2xl font-extrabold tracking-wide text-navy">IMMERSION</h1>
            <p className="text-sm font-semibold text-text-muted">Universitas Pignatelli Triputra</p>
          </div>
          <p className="text-text-muted">Masuk untuk melihat tugas dan berkas Immersion Anda.</p>
        </div>

        <div className="rounded-kartu border border-border bg-card p-5 shadow-kartu sm:p-6">
          {kodeGalat && (
            <p role="alert" className="mb-4 rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              Masuk dengan SSO belum berhasil (kode: {kodeGalat}). Coba lagi; bila berulang, hubungi Biro IT.
            </p>
          )}
          <Tabs.Root defaultValue="sso">
            <Tabs.List aria-label="Cara masuk" className="mb-5 flex gap-1 rounded-xl bg-surface p-1">
              <Tabs.Trigger value="sso" className={cn(KELAS_TAB)}>
                SSO Kampus
              </Tabs.Trigger>
              <Tabs.Trigger value="mitra" className={cn(KELAS_TAB)}>
                Akun Mitra
              </Tabs.Trigger>
            </Tabs.List>
            <Tabs.Content value="sso" className="flex flex-col gap-3">
              <p className="text-sm text-text-muted">Gunakan akun SSO kampus Anda (mahasiswa, dosen, dan staf).</p>
              {/* Navigasi penuh (bukan fetch): alur OIDC dimulai dan diakhiri server dengan pengalihan. */}
              <a href="/api/auth/oidc/masuk" className={kelasButton("primary")}>
                Masuk dengan SSO Kampus
              </a>
            </Tabs.Content>
            <Tabs.Content value="mitra">
              <FormMitra />
            </Tabs.Content>
          </Tabs.Root>
          {import.meta.env.DEV && <MasukPengembangan />}
        </div>
      </div>
    </div>
  );
}
