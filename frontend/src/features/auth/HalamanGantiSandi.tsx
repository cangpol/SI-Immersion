import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Loader2, TriangleAlert } from "lucide-react";
import { useForm } from "react-hook-form";
import { Link, Navigate, useNavigate } from "react-router-dom";
import { z } from "zod";
import { klien } from "../../api/klien";
import { useSaya } from "../../api/kueri";
import { Button, kelasButton } from "../../components/ui/Button";
import { FormField } from "../../components/ui/FormField";
import { Input } from "../../components/ui/Input";
import { useToast } from "../../components/ui/Toast";
import { GalatPermintaan, pesanGalat } from "../../lib/galat";
import { KerangkaMasuk } from "./KerangkaMasuk";
import { PETUNJUK_SANDI, isianSandiBaru, samaDenganUlangan, wajibGantiSandi } from "./sandi";
import { useKeluar } from "./useKeluar";

const skema = z
  .object({ sandi_lama: z.string().min(1, "Isi kata sandi yang sekarang Anda pakai."), ...isianSandiBaru })
  .refine(samaDenganUlangan.cek, samaDenganUlangan.galat);

function FormGantiSandi({ dipaksa }: { dipaksa: boolean }) {
  const klienKueri = useQueryClient();
  const navigasi = useNavigate();
  const keluar = useKeluar();
  const { tampilkan } = useToast();
  const form = useForm<z.infer<typeof skema>>({ resolver: zodResolver(skema) });
  const ganti = useMutation({
    mutationFn: async (v: z.infer<typeof skema>) => {
      const { error, response } = await klien.POST("/api/auth/mitra/sandi", { body: { sandi_lama: v.sandi_lama, sandi_baru: v.sandi_baru } });
      if (!response.ok) throw new GalatPermintaan(response.status, error);
    },
    onSuccess: () => {
      tampilkan({ judul: "Kata sandi diganti", pesan: "Perangkat lain yang memakai akun ini sudah dikeluarkan." });
      // Profil dimuat ulang oleh halaman tujuan; hasil lama ("wajib ganti sandi") dibuang.
      klienKueri.removeQueries({ queryKey: ["saya"] });
      navigasi("/", { replace: true });
    },
  });
  const galat = form.formState.errors;

  return (
    <KerangkaMasuk pengantar={dipaksa ? "Satu langkah lagi sebelum memakai portal." : "Perbarui kata sandi akun mitra Anda."}>
      <h2 className="text-xl font-bold text-navy">Ganti kata sandi</h2>
      {dipaksa && (
        <p className="mt-3 flex items-start gap-2 rounded-lg bg-amber-50 px-3 py-2 text-sm text-text">
          <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden="true" />
          <span>
            Anda masih memakai <strong>kata sandi sementara</strong> yang juga diketahui pengundang Anda. Buat kata sandi sendiri untuk melanjutkan.
          </span>
        </p>
      )}
      <form onSubmit={form.handleSubmit((v) => ganti.mutate(v))} className="mt-4 flex flex-col gap-4" noValidate>
        <FormField label={dipaksa ? "Kata sandi sementara" : "Kata sandi lama"} galat={galat.sandi_lama?.message}>
          {(p) => <Input {...p} type="password" autoComplete="current-password" {...form.register("sandi_lama")} />}
        </FormField>
        <FormField label="Kata sandi baru" petunjuk={PETUNJUK_SANDI} galat={galat.sandi_baru?.message}>
          {(p) => <Input {...p} type="password" autoComplete="new-password" {...form.register("sandi_baru")} />}
        </FormField>
        <FormField label="Ulangi kata sandi baru" galat={galat.ulangi?.message}>
          {(p) => <Input {...p} type="password" autoComplete="new-password" {...form.register("ulangi")} />}
        </FormField>
        {ganti.isError && (
          <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
            {pesanGalat(ganti.error)}
          </p>
        )}
        <Button type="submit" memproses={ganti.isPending}>
          Simpan kata sandi baru
        </Button>
        {dipaksa ? (
          <Button varian="ghost" onClick={() => keluar.mutate()} memproses={keluar.isPending}>
            Keluar
          </Button>
        ) : (
          <Link to="/pengaturan" className={kelasButton("ghost")}>
            Kembali ke Pengaturan
          </Link>
        )}
      </form>
    </KerangkaMasuk>
  );
}

/** `/ganti-sandi`: dipaksa sesudah masuk dengan kata sandi sementara, atau dibuka sendiri dari Pengaturan (akun mitra). */
export function HalamanGantiSandi() {
  const saya = useSaya();
  const dipaksa = wajibGantiSandi(saya.error);

  if (saya.isPending) {
    return (
      <div className="flex min-h-screen items-center justify-center" role="status">
        <Loader2 className="size-6 animate-spin text-primary" aria-hidden="true" />
        <span className="sr-only">Memuat…</span>
      </div>
    );
  }
  if (!dipaksa) {
    if (saya.isError) {
      return (
        <div className="mx-auto flex min-h-screen max-w-md flex-col items-center justify-center gap-3 px-4 text-center">
          <h1 className="text-xl font-bold">Server tidak terjangkau</h1>
          <p className="text-text-muted">Periksa sambungan Anda, lalu muat ulang halaman ini.</p>
          <Button onClick={() => void saya.refetch()}>Coba lagi</Button>
        </div>
      );
    }
    if (!saya.data) return <Navigate to="/login?cara=mitra" replace />;
    if (saya.data.tipe !== "mitra") return <Navigate to="/" replace />;
  }
  return <FormGantiSandi dipaksa={dipaksa} />;
}
