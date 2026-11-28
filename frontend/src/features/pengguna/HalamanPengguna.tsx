import { Upload, UserCog } from "lucide-react";
import { useCallback, useState } from "react";
import { Link } from "react-router-dom";
import { useDaftarPengguna, type ParameterPengguna, type RingkasanPengguna } from "../../api/pengguna";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { pesanGalat } from "../../lib/galat";
import { LABEL_PERAN, type Peran } from "../../lib/peran";

const UKURAN = 20;

const labelPeran = (p: RingkasanPengguna) => (p.peran.length === 0 ? "Belum punya peran aktif" : p.peran.map((x) => LABEL_PERAN[x]).join(", "));

/** `/modul/pengguna`: Biro IT mencari pengguna untuk mengelola perannya. */
export function HalamanPengguna() {
  const [halaman, setHalaman] = useState(1);
  const [cari, setCari] = useState("");
  const [peran, setPeran] = useState<ParameterPengguna["peran"]>("");
  const q = useDaftarPengguna({ halaman, ukuran: UKURAN, cari, peran });
  const ubahCari = useCallback((n: string) => {
    setCari(n);
    setHalaman(1);
  }, []);

  const kolom: Kolom<RingkasanPengguna>[] = [
    {
      id: "pengguna",
      judul: "Pengguna",
      render: (p) => (
        <div className="min-w-0">
          <p className="font-semibold text-text">{p.nama}</p>
          <p className="break-all text-sm text-text-muted">{p.email}</p>
          <p className="text-sm text-text-muted md:hidden">{labelPeran(p)}</p>
          {(p.tipe === "mitra" || !p.aktif) && (
            <p className="text-sm font-medium text-text-muted">
              {p.tipe === "mitra" ? "Akun mitra" : "Akun kampus"}
              {!p.aktif && " · nonaktif"}
            </p>
          )}
        </div>
      ),
    },
    { id: "peran", judul: "Peran aktif", sembunyikanDiHp: true, render: (p) => <span className="text-sm text-text">{labelPeran(p)}</span> },
    {
      id: "aksi",
      judul: "Aksi",
      kanan: true,
      render: (p) => (
        <Link to={`/modul/pengguna/${p.id}`} className={kelasButton("outline")} aria-label={`Kelola peran ${p.nama}`}>
          Kelola
        </Link>
      ),
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-2xl font-extrabold text-navy">Pengguna dan Peran</h1>
          <p className="mt-1 text-text-muted">Cari pengguna, lalu beri atau cabut perannya. Semua perubahan tercatat.</p>
        </div>
        <Link to="/modul/pengguna/impor" className={kelasButton("outline", "w-full sm:w-auto")}>
          <Upload className="size-4" aria-hidden="true" />
          Impor dosen dan pejabat
        </Link>
      </div>

      <Card aria-labelledby="judul-cari-pengguna">
        <CardHeader id="judul-cari-pengguna" judul="Cari pengguna" />
        <CardBody className="pb-0">
          <div className="w-full sm:w-72">
            <FormField label="Peran aktif">
              {(p) => (
                <Select
                  {...p}
                  value={peran}
                  onChange={(e) => {
                    setPeran(e.target.value as Peran | "");
                    setHalaman(1);
                  }}
                >
                  <option value="">Semua pengguna</option>
                  {Object.entries(LABEL_PERAN).map(([kode, label]) => (
                    <option key={kode} value={kode}>
                      {label}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
          </div>
        </CardBody>
        {q.isError ? (
          <div role="alert" className="px-4 py-6 text-sm sm:px-6">
            <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
            <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
              Coba lagi
            </Button>
          </div>
        ) : (
          <Tabel
            keterangan="Daftar pengguna"
            kolom={kolom}
            data={q.data?.pengguna ?? []}
            kunci={(p) => p.id}
            memuat={q.isPending || q.isPlaceholderData}
            cari={{ nilai: cari, onUbah: ubahCari, placeholder: "Cari nama atau email" }}
            halaman={{ nomor: halaman, ukuran: UKURAN, total: q.data?.total ?? 0, onUbah: setHalaman }}
            kosong={
              <EmptyState
                ikon={UserCog}
                judul="Tidak ada pengguna dengan peran ini"
                deskripsi="Daftarkan dosen dan pejabat lewat impor CSV, atau pilih peran lain."
                aksi={
                  <Link to="/modul/pengguna/impor" className={kelasButton("primary")}>
                    Buka impor CSV
                  </Link>
                }
              />
            }
          />
        )}
      </Card>
    </div>
  );
}
