import type { ReactNode } from "react";

/** Bingkai halaman di luar aplikasi (masuk, lupa kata sandi, ganti kata sandi): logo, nama program, satu kartu. */
export function KerangkaMasuk({ pengantar, children }: { pengantar: string; children: ReactNode }) {
  return (
    <div className="flex min-h-screen items-center justify-center px-4 py-8">
      <div className="w-full max-w-md">
        <div className="mb-6 flex flex-col items-center gap-3 text-center">
          <img src="/logo.png" alt="Logo IMMERSION Universitas Pignatelli Triputra" width={72} height={72} className="size-[72px]" />
          <div>
            <h1 className="teks-gradasi font-judul text-2xl font-extrabold tracking-wide">IMMERSION</h1>
            <p className="text-sm font-semibold text-text-muted">Universitas Pignatelli Triputra</p>
          </div>
          <p className="text-text-muted">{pengantar}</p>
        </div>
        <div className="rounded-kartu border border-border bg-card p-5 shadow-kartu sm:p-6">{children}</div>
      </div>
    </div>
  );
}
