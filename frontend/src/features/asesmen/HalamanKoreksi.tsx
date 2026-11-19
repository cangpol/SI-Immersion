import { FilePen } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useDaftarKoreksi } from "../../api/asesmen";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { LencanaKoreksi } from "./lencana";
import { NavAsesmen } from "./NavAsesmen";

/** Daftar Koreksi Nilai: Kaprodi melihat prodinya; BAA, Staf, dan Kepala Biro melihat semuanya. */
export function HalamanKoreksi() {
  const [status, setStatus] = useState("diajukan");
  const daftar = useDaftarKoreksi(status || undefined);
  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Asesmen</h1>
      <p className="mb-4 text-sm text-text-muted">Koreksi Nilai: satu-satunya jalan mengubah nilai yang sudah terposting. Diajukan Kaprodi, diputus BAA.</p>
      <NavAsesmen />
      <Card>
        <header className="border-b border-border px-4 py-4 sm:px-6">
          <div className="w-full sm:w-64">
            <FormField label="Tampilkan">
              {(p) => (
                <Select {...p} value={status} onChange={(e) => setStatus(e.target.value)}>
                  <option value="diajukan">Menunggu keputusan</option>
                  <option value="disetujui">Disetujui</option>
                  <option value="ditolak">Ditolak</option>
                  <option value="">Semua</option>
                </Select>
              )}
            </FormField>
          </div>
        </header>
        <CardBody>
          {daftar.isPending ? (
            <p className="text-sm text-text-muted">Memuat koreksi…</p>
          ) : daftar.isError ? (
            <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
              {pesanGalat(daftar.error)}
            </p>
          ) : daftar.data.length === 0 ? (
            <EmptyState
              ikon={FilePen}
              judul="Tidak ada Koreksi Nilai"
              deskripsi="Kaprodi mengajukan koreksi dari halaman berkas yang nilainya sudah terposting. Koreksi yang diajukan muncul di sini untuk diputus BAA."
            />
          ) : (
            <ul className="flex flex-col gap-3" aria-label="Daftar Koreksi Nilai">
              {daftar.data.map((k) => (
                <li key={k.id}>
                  <Card className="flex flex-col gap-2 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <h2 className="text-base font-bold text-text">
                        {k.mahasiswa} <span className="font-normal text-text-muted">({k.nim})</span>
                      </h2>
                      <LencanaKoreksi status={k.status} />
                    </div>
                    <p className="text-[15px] text-text">{k.alasan}</p>
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <p className="text-sm text-text-muted">Diajukan {formatTanggal(k.diajukan_pada)}</p>
                      <Link to={`/modul/asesmen/koreksi/${k.id}`} className={kelasButton("outline")}>
                        Buka koreksi
                      </Link>
                    </div>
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
