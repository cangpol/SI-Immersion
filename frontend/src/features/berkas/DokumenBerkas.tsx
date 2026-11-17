import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CircleCheck, CircleDashed, CircleX, Download, Hourglass, Upload, type LucideIcon } from "lucide-react";
import { useRef, useState } from "react";
import { klien } from "../../api/klien";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Lencana, type Nada } from "../../components/ui/Lencana";
import { formatUkuran, labelJenisDokumen } from "../../lib/format";
import { GalatPermintaan, pastikan, pesanGalat } from "../../lib/galat";

type Wajib = components["schemas"]["DokumenWajib"];

const MAKS_BYTE = 5 * 1024 * 1024;

const STATUS: Record<string, { ikon: LucideIcon; nada: Nada; label: string }> = {
  belum: { ikon: CircleDashed, nada: "netral", label: "Belum diunggah" },
  menunggu: { ikon: Hourglass, nada: "info", label: "Menunggu verifikasi" },
  terverifikasi: { ikon: CircleCheck, nada: "sukses", label: "Terverifikasi" },
  ditolak: { ikon: CircleX, nada: "bahaya", label: "Ditolak" },
};

function BarisDokumen({ berkasId, d, boleh }: { berkasId: string; d: Wajib; boleh: boolean }) {
  const klienKueri = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [galatLokal, setGalatLokal] = useState<string>();
  const label = labelJenisDokumen(d.jenis);
  const s = STATUS[d.status] ?? STATUS.belum!;

  const unggah = useMutation({
    mutationFn: async (berkas: File) =>
      pastikan(
        await klien.POST("/api/berkas/{id}/dokumen", {
          params: { path: { id: berkasId }, query: { jenis: d.jenis, nama: berkas.name } },
          // Isi berkas dikirim mentah (bukan JSON/multipart); server menentukan jenisnya dari isi.
          body: berkas as unknown as number[],
          bodySerializer: (b: unknown) => b as BodyInit,
          headers: { "Content-Type": "application/octet-stream" },
        }),
      ),
    onSuccess: async () => {
      setGalatLokal(undefined);
      await klienKueri.invalidateQueries({ queryKey: ["berkas"] });
    },
  });

  const unduh = useMutation({
    mutationFn: async () => {
      const { data, error, response } = await klien.GET("/api/dokumen/{id}/unduh", { params: { path: { id: d.dokumen_id ?? "" } } });
      if (!data) throw new GalatPermintaan(response.status, error as { kode?: string; pesan?: string });
      // Tautan bertanda tangan berlaku 5 menit; berkas diunduh (Content-Disposition: attachment), halaman tidak berpindah.
      window.location.assign(data.url);
    },
  });

  const pilih = (berkas: File | undefined) => {
    if (!berkas) return;
    if (berkas.size > MAKS_BYTE) {
      setGalatLokal("Berkas lebih dari 5 MB. Kecilkan ukurannya (misalnya kompres PDF) lalu unggah lagi.");
      return;
    }
    setGalatLokal(undefined);
    unggah.mutate(berkas);
  };

  const galat = galatLokal ?? (unggah.isError ? pesanGalat(unggah.error) : unduh.isError ? pesanGalat(unduh.error) : undefined);

  return (
    <li className="flex flex-col gap-2 py-4 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-semibold text-text">{label}</p>
        <Lencana ikon={s.ikon} nada={s.nada}>
          {s.label}
        </Lencana>
      </div>
      {d.nama_asli && (
        <p className="text-sm text-text-muted">
          {d.nama_asli}
          {d.ukuran_byte ? ` · ${formatUkuran(d.ukuran_byte)}` : ""}
          {d.versi && d.versi > 1 ? ` · versi ${d.versi}` : ""}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {boleh && (
          <>
            <input
              ref={input}
              type="file"
              accept="application/pdf,image/png,image/jpeg"
              aria-label={`Berkas untuk ${label}`}
              className="sr-only"
              tabIndex={-1}
              onChange={(e) => {
                pilih(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
            <Button varian="outline" memproses={unggah.isPending} onClick={() => input.current?.click()}>
              <Upload className="size-4" aria-hidden="true" />
              {d.dokumen_id ? `Ganti ${label}` : `Unggah ${label}`}
            </Button>
          </>
        )}
        {d.dokumen_id && (
          <Button varian="ghost" memproses={unduh.isPending} onClick={() => unduh.mutate()} aria-label={`Unduh ${label}`}>
            <Download className="size-4" aria-hidden="true" />
            Unduh
          </Button>
        )}
      </div>
      {galat && (
        <p role="alert" className="text-sm font-medium text-danger">
          {galat}
        </p>
      )}
    </li>
  );
}

/** Dokumen wajib menurut Aturan Skema program. Unggah hanya oleh pemilik saat Draf; PDF, PNG, atau JPEG, maksimal 5 MB. */
export function DokumenBerkas({ berkasId, dokumen, boleh }: { berkasId: string; dokumen: Wajib[]; boleh: boolean }) {
  return (
    <Card aria-labelledby="judul-dokumen">
      <CardHeader
        id="judul-dokumen"
        judul="Dokumen"
        deskripsi={boleh ? "Unggah berkas PDF, PNG, atau JPEG, maksimal 5 MB per dokumen." : "Dokumen yang diminta untuk program ini."}
      />
      <CardBody>
        {dokumen.length === 0 ? (
          <EmptyState ikon={CircleDashed} judul="Tidak ada dokumen wajib" deskripsi="Program ini tidak meminta dokumen. Anda dapat langsung melengkapi formulir dan mengajukan." />
        ) : (
          <ul className="divide-y divide-border">
            {dokumen.map((d) => (
              <BarisDokumen key={d.jenis} berkasId={berkasId} d={d} boleh={boleh} />
            ))}
          </ul>
        )}
      </CardBody>
    </Card>
  );
}
