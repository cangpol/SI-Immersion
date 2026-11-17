import { Send } from "lucide-react";
import { useState } from "react";
import { useKandidatBerkas, usePreferensi, useRekomendasi, useShortlist } from "../../api/matching";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { useToast } from "../../components/ui/Toast";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaKandidat } from "./lencana";

type Rekomendasi = components["schemas"]["LowonganRekomendasi"];

function Istilah({ label, daftar }: { label: string; daftar: string[] }) {
  if (daftar.length === 0) return null;
  return (
    <p className="text-sm text-text-muted">
      <span className="font-semibold text-text">{label}:</span> {daftar.join(", ")}
    </p>
  );
}

function BarisRekomendasi({ r, dipilih, terkunci, onUbah }: { r: Rekomendasi; dipilih: boolean; terkunci: boolean; onUbah: (pilih: boolean) => void }) {
  return (
    <li className="rounded-lg border border-border p-3">
      <label className="flex min-h-11 cursor-pointer items-start gap-3">
        <input
          type="checkbox"
          className="mt-1 size-5 shrink-0 accent-primary"
          checked={dipilih}
          disabled={terkunci}
          onChange={(e) => onUbah(e.target.checked)}
          aria-label={`Shortlist ${r.judul} di ${r.mitra}`}
        />
        <span className="min-w-0 flex-1">
          <span className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-semibold text-text">{r.judul}</span>
            <span className="rounded-full bg-blue-50 px-2.5 py-1 text-sm font-semibold text-primary">Kecocokan {r.skor} dari 100</span>
          </span>
          <span className="block text-sm text-text-muted">
            {r.mitra}
            {r.lokasi ? ` · ${r.lokasi}` : ""} · kuota {r.kuota}
          </span>
          <Istilah label="Cocok dengan minat atau motivasi" daftar={r.istilah_minat} />
          <Istilah label="Cocok dengan CPL prodi" daftar={r.istilah_cpl} />
          {r.urutan_pilihan != null && <span className="mt-1 inline-block text-sm font-semibold text-primary">Pilihan ke-{r.urutan_pilihan} mahasiswa</span>}
          {terkunci && <span className="mt-1 block text-sm text-text-muted">Sudah dishortlist untuk berkas ini.</span>}
        </span>
      </label>
    </li>
  );
}

/**
 * Panel Matching bagi Staf dan Kepala Biro pada berkas berstatus Matching: preferensi mahasiswa, rekomendasi
 * kecocokan (hanya masukan), pengiriman shortlist ke mitra, dan keputusan mitra atas shortlist sebelumnya.
 */
export function PanelMatching({ berkasId }: { berkasId: string }) {
  const rekomendasi = useRekomendasi(berkasId);
  const preferensi = usePreferensi(berkasId);
  const kandidat = useKandidatBerkas(berkasId);
  const shortlist = useShortlist(berkasId);
  const { tampilkan } = useToast();
  const [pilihan, setPilihan] = useState<string[]>([]);

  const aktif = new Set((kandidat.data?.kandidat ?? []).filter((k) => k.status === "diajukan" || k.status === "diterima").map((k) => k.lowongan_id));
  const ubah = (id: string, pilih: boolean) => setPilihan((p) => (pilih ? [...p, id] : p.filter((x) => x !== id)));

  const kirim = () =>
    shortlist.mutate(pilihan, {
      onSuccess: () => {
        setPilihan([]);
        tampilkan({ judul: "Shortlist terkirim", pesan: "PIC mitra terkait diberi tahu dan akan memutuskan." });
      },
    });

  return (
    <Card aria-labelledby="judul-panel-matching">
      <CardHeader
        id="judul-panel-matching"
        judul="Matching: rekomendasi dan shortlist"
        deskripsi="Skor kecocokan hanya masukan dari minat, motivasi, dan CPL prodi. Keputusan shortlist ada pada Biro Immersion, dan keputusan akhir pada mitra."
      />
      <CardBody className="flex flex-col gap-6">
        <div>
          <h3 className="text-base font-bold text-text">Preferensi mahasiswa</h3>
          {preferensi.isPending ? (
            <p role="status" className="mt-2 text-sm text-text-muted">
              Memuat preferensi…
            </p>
          ) : preferensi.isError ? (
            <p role="alert" className="mt-2 text-sm font-medium text-danger">
              {pesanGalat(preferensi.error)}
            </p>
          ) : preferensi.data.dipilih.length === 0 ? (
            <p className="mt-2 text-sm text-text-muted">Mahasiswa belum memilih preferensi.</p>
          ) : (
            <ol className="mt-2 list-decimal pl-6 text-sm text-text">
              {preferensi.data.dipilih.map((l) => (
                <li key={l.id}>
                  <span className="font-semibold">{l.judul}</span> · {l.mitra}
                </li>
              ))}
            </ol>
          )}
        </div>

        <div>
          <h3 className="text-base font-bold text-text">Rekomendasi lowongan</h3>
          {rekomendasi.isPending ? (
            <p role="status" className="mt-2 text-sm text-text-muted">
              Memuat rekomendasi…
            </p>
          ) : rekomendasi.isError ? (
            <p role="alert" className="mt-2 text-sm font-medium text-danger">
              {pesanGalat(rekomendasi.error)}
            </p>
          ) : rekomendasi.data.lowongan.length === 0 ? (
            <EmptyState
              ikon={Send}
              judul="Belum ada lowongan untuk program ini"
              deskripsi="Lowongan dipublikasikan setelah diajukan mitra dan diverifikasi Biro Immersion. Berkas tetap berstatus Matching sampai ada lowongan yang dapat dishortlist."
            />
          ) : (
            <ul className="mt-3 flex flex-col gap-3" aria-label="Lowongan, skor kecocokan tertinggi lebih dulu">
              {rekomendasi.data.lowongan.map((r) => (
                <BarisRekomendasi
                  key={r.lowongan_id}
                  r={r}
                  dipilih={pilihan.includes(r.lowongan_id) || aktif.has(r.lowongan_id)}
                  terkunci={aktif.has(r.lowongan_id)}
                  onUbah={(p) => ubah(r.lowongan_id, p)}
                />
              ))}
            </ul>
          )}
        </div>

        {shortlist.isError && (
          <p role="alert" className="text-sm font-medium text-danger">
            {pesanGalat(shortlist.error)}
          </p>
        )}
        <div>
          <Button memproses={shortlist.isPending} disabled={pilihan.length === 0} onClick={kirim}>
            <Send className="size-4" aria-hidden="true" />
            {pilihan.length > 0 ? `Kirim shortlist (${pilihan.length})` : "Kirim shortlist"}
          </Button>
        </div>

        <div>
          <h3 className="text-base font-bold text-text">Shortlist dan keputusan mitra</h3>
          {kandidat.isPending ? (
            <p role="status" className="mt-2 text-sm text-text-muted">
              Memuat shortlist…
            </p>
          ) : kandidat.isError ? (
            <p role="alert" className="mt-2 text-sm font-medium text-danger">
              {pesanGalat(kandidat.error)}
            </p>
          ) : kandidat.data.kandidat.length === 0 ? (
            <p className="mt-2 text-sm text-text-muted">Belum ada shortlist. Pilih lowongan di atas lalu kirim ke mitra.</p>
          ) : (
            <ul className="mt-3 flex flex-col gap-3" aria-label="Shortlist">
              {kandidat.data.kandidat.map((k) => (
                <li key={k.id} className="flex flex-wrap items-start justify-between gap-2 rounded-lg bg-surface p-3">
                  <div className="min-w-0">
                    <p className="font-semibold text-text">{k.lowongan}</p>
                    <p className="text-sm text-text-muted">
                      {k.mitra} · dikirim {formatTanggal(k.diajukan_pada)}
                    </p>
                    {k.alasan && <p className="mt-1 text-sm text-text">Alasan: {k.alasan}</p>}
                  </div>
                  <LencanaKandidat status={k.status} />
                </li>
              ))}
            </ul>
          )}
        </div>
      </CardBody>
    </Card>
  );
}
