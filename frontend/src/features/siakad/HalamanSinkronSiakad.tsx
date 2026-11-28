import { useQueryClient } from "@tanstack/react-query";
import { DatabaseZap, Loader2 } from "lucide-react";
import { unggahSiakad, useStatusSinkron, type HasilSinkron, type StatusSinkron } from "../../api/siakad";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { BarisDitolak, ImporCsv } from "../../components/ui/ImporCsv";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";

const KOLOM: Record<string, string> = {
  nama: "nama",
  prodi: "prodi",
  semester: "semester",
  ipk: "IPK",
  sks_lulus: "SKS lulus",
  status_aktif: "status aktif",
  email: "email",
};

function Hasil({ data }: { data: HasilSinkron }) {
  const h = data.hasil;
  const berubah = h.dibuat + h.diperbarui;
  return (
    <>
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {[
          ["Baru", h.dibuat],
          ["Diperbarui", h.diperbarui],
          ["Tidak berubah", h.tetap],
          ["Ditolak", h.ditolak.length],
        ].map(([label, nilai]) => (
          <div key={label} className="rounded-lg border border-border p-3">
            <dt className="text-sm text-text-muted">{label}</dt>
            <dd className="text-xl font-bold text-text">{nilai}</dd>
          </div>
        ))}
      </dl>
      {h.perubahan.length > 0 && (
        <div>
          <h3 className="text-sm font-bold text-text">
            {berubah > h.perubahan.length ? `${h.perubahan.length} dari ${berubah} mahasiswa yang berubah` : "Mahasiswa yang berubah"}
          </h3>
          <ul aria-label="Mahasiswa yang berubah" className="mt-1 max-h-72 overflow-y-auto text-sm">
            {h.perubahan.map((p) => (
              <li key={p.nim} className="border-b border-border py-1.5 text-text">
                <span className="font-semibold">{p.nim}</span> {p.nama}
                <span className="block text-text-muted">
                  {p.jenis === "baru" ? "Mahasiswa baru" : `Berubah: ${p.kolom.map((k) => KOLOM[k] ?? k).join(", ")}`}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <BarisDitolak daftar={h.ditolak} />
    </>
  );
}

function KartuStatus({ s }: { s: StatusSinkron }) {
  const i = s.impor_terakhir;
  return (
    <Card aria-labelledby="judul-status">
      <CardHeader id="judul-status" judul="Periksa data terakhir" />
      {!s.terakhir_pada ? (
        <EmptyState ikon={DatabaseZap} judul="Belum pernah sinkron" deskripsi="Belum ada data mahasiswa. Unggah CSV dari SIAKAD, atau aktifkan sinkron folder." />
      ) : (
        <CardBody className="flex flex-col gap-2 text-sm text-text">
          <p>
            <span className="font-semibold">Sinkron terakhir:</span> {formatTanggalJam(s.terakhir_pada)}
          </p>
          <p>
            <span className="font-semibold">Mahasiswa di portal:</span> {s.jumlah_mahasiswa} ({s.jumlah_aktif} aktif)
          </p>
          {i && (
            <p>
              <span className="font-semibold">Perubahan terakhir:</span> {formatTanggalJam(i.waktu)}, {i.sumber ?? "sumber tidak tercatat"}, oleh{" "}
              {i.oleh ?? "job otomatis"}. {i.dibuat} baru, {i.diperbarui} diperbarui, {i.tetap} tetap, {i.ditolak} ditolak.
            </p>
          )}
        </CardBody>
      )}
    </Card>
  );
}

/** `/modul/siakad`: BAA atau Biro IT memantau dan, bila sinkron folder tidak aktif, mengunggah CSV SIAKAD. */
export function HalamanSinkronSiakad() {
  const q = useStatusSinkron();
  const klienKueri = useQueryClient();
  const s = q.data;
  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-extrabold text-navy">Sinkron SIAKAD</h1>
        <p className="mt-1 text-text-muted">Data akademik hanya masuk dari SIAKAD. Portal tidak menyediakan isian manual.</p>
      </div>
      {q.isPending && (
        <p role="status" className="flex items-center gap-2 text-text-muted">
          <Loader2 className="size-5 animate-spin" aria-hidden="true" />
          Memuat status sinkron…
        </p>
      )}
      {q.isError && (
        <div role="alert">
          <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
          <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
            Coba lagi
          </Button>
        </div>
      )}
      {s && (
        <>
          <KartuStatus s={s} />
          <Card aria-labelledby="judul-unggah-siakad">
            <CardHeader
              id="judul-unggah-siakad"
              judul="Unggah CSV SIAKAD"
              deskripsi="Kolom: nim, nama, kode_prodi, semester, ipk, sks_lulus, status_aktif. Kolom email opsional, dipakai saat mahasiswa pertama kali masuk."
            />
            <CardBody>
              {s.boleh_unggah ? (
                <ImporCsv
                  kirim={unggahSiakad}
                  hasil={(data) => <Hasil data={data} />}
                  jumlahDapatDiterapkan={(data) => data.hasil.dibuat + data.hasil.diperbarui + data.hasil.tetap}
                  onDiterapkan={() => void klienKueri.invalidateQueries({ queryKey: ["siakad"] })}
                />
              ) : (
                <p className="text-sm text-text">{s.alasan_tidak_bisa_unggah}</p>
              )}
            </CardBody>
          </Card>
        </>
      )}
    </div>
  );
}
