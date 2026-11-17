import { useQuery } from "@tanstack/react-query";
import { CheckCircle2, Loader2, RefreshCw, XCircle } from "lucide-react";
import { klien } from "../../api/klien";

async function ambilStatus() {
  const { data, error } = await klien.GET("/api/health");
  if (error || !data) throw new Error("Backend tidak menjawab");
  return data;
}

export function HalamanKesehatan() {
  const { data, isPending, isError, refetch, isFetching } = useQuery({
    queryKey: ["kesehatan"],
    queryFn: ambilStatus,
    retry: false,
  });

  return (
    <main className="mx-auto flex min-h-screen max-w-lg flex-col justify-center gap-4 p-4">
      <h1 className="font-judul text-2xl font-bold text-navy">Portal Immersion UPITRA</h1>
      <section
        aria-live="polite"
        className="rounded-kartu border border-border bg-card p-5 shadow-kartu"
      >
        <h2 className="mb-3 text-sm font-medium text-text-muted">Status layanan backend</h2>
        {isPending && (
          <p className="flex items-center gap-2 text-text-muted">
            <Loader2 className="size-5 animate-spin" aria-hidden /> Memeriksa…
          </p>
        )}
        {data && (
          <p className="flex items-center gap-2 font-semibold text-success">
            <CheckCircle2 className="size-5" aria-hidden /> Backend {data.status}
          </p>
        )}
        {isError && (
          <div className="space-y-3">
            <p className="flex items-center gap-2 font-semibold text-danger">
              <XCircle className="size-5" aria-hidden /> Backend tidak terjangkau
            </p>
            <p className="text-sm text-text-muted">
              Jalankan backend dengan <code>cargo run</code> di folder backend, lalu coba lagi.
            </p>
            <button
              type="button"
              onClick={() => refetch()}
              disabled={isFetching}
              className="inline-flex min-h-11 items-center gap-2 rounded-lg bg-primary px-4 font-medium text-white hover:bg-primary-hover disabled:opacity-60"
            >
              <RefreshCw className="size-4" aria-hidden /> Periksa lagi
            </button>
          </div>
        )}
      </section>
    </main>
  );
}
