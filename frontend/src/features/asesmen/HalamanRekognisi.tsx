import { Award } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useDaftarRekognisi } from "../../api/asesmen";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { pesanGalat } from "../../lib/galat";
import { LABEL_STATUS_BERKAS } from "./lencana";
import { NavAsesmen } from "./NavAsesmen";

/** Daftar kerja posting rekognisi untuk BAA (dan bacaan Staf serta Kepala Biro). Aksi posting ada di halaman berkas. */
export function HalamanRekognisi() {
  const [tampil, setTampil] = useState<"menunggu" | "terposting">("menunggu");
  const daftar = useDaftarRekognisi(tampil);
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Asesmen</h1>
      <p className="mb-4 text-sm text-text-muted">Rekognisi 40 SKS: berkas yang menunggu posting ke SIAKAD dan yang sudah terposting.</p>
      <NavAsesmen />
      <Card>
        <header className="border-b border-border px-4 py-4 sm:px-6">
          <div className="w-full sm:w-64">
            <FormField label="Tampilkan">
              {(p) => (
                <Select {...p} value={tampil} onChange={(e) => setTampil(e.target.value as "menunggu" | "terposting")}>
                  <option value="menunggu">Menunggu posting</option>
                  <option value="terposting">Sudah terposting</option>
                </Select>
              )}
            </FormField>
          </div>
        </header>
        <CardBody>
          {daftar.isPending ? (
            <p className="text-sm text-text-muted">Memuat daftar…</p>
          ) : daftar.isError ? (
            <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {pesanGalat(daftar.error)}
            </p>
          ) : daftar.data.length === 0 ? (
            <EmptyState
              ikon={Award}
              judul={tampil === "menunggu" ? "Tidak ada berkas menunggu posting" : "Belum ada rekognisi terposting"}
              deskripsi={
                tampil === "menunggu"
                  ? "Berkas muncul di sini setelah Gate Completion menetapkannya dinilai dan kedua nilai semester ditetapkan Kaprodi."
                  : "Berkas yang sudah diposting ke SIAKAD muncul di sini."
              }
            />
          ) : (
            <ul className="flex flex-col gap-3" aria-label="Daftar rekognisi">
              {daftar.data.map((r) => (
                <li key={r.berkas_id}>
                  <Card className="flex flex-col gap-2 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <h2 className="text-base font-bold text-text">
                          {r.mahasiswa} <span className="font-normal text-text-muted">({r.nim})</span>
                        </h2>
                        <p className="text-sm text-text-muted">Status berkas: {LABEL_STATUS_BERKAS[r.status_berkas] ?? r.status_berkas}</p>
                      </div>
                      <Link to={`/modul/asesmen/berkas/${r.berkas_id}`} className={kelasButton(r.siap ? "primary" : "outline")}>
                        {r.siap ? "Tinjau dan posting" : "Buka berkas"}
                      </Link>
                    </div>
                    {r.siap === true && <p className="text-sm font-medium text-success">Semua syarat terpenuhi, siap diposting.</p>}
                    {r.siap === false && (
                      <ul className="list-disc pl-5 text-sm text-text" aria-label="Yang belum terpenuhi">
                        {r.belum.map((b) => (
                          <li key={b}>{b}</li>
                        ))}
                      </ul>
                    )}
                  </Card>
                </li>
              ))}
            </ul>
          )}
        </CardBody>
      </Card>
    </div>
  );
}
