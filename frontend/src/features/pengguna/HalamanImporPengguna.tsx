import { useQueryClient } from "@tanstack/react-query";
import { ArrowLeft } from "lucide-react";
import { Link } from "react-router-dom";
import { imporPengguna, usePilihanPengguna, type HasilImporPengguna } from "../../api/pengguna";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { BarisDitolak, ImporCsv } from "../../components/ui/ImporCsv";

const CONTOH = `nama,email,peran,kode_prodi,fakultas,nidn,berlaku_mulai,berlaku_sampai
Nama Dosen,dosen@kampus.ac.id,dosen_pembimbing,TI,,0012345678,,
Nama Dekan,dekan@kampus.ac.id,dekan,,Fakultas Sains dan Teknologi,,2027-01-01,2030-12-31`;

function Hasil({ data }: { data: HasilImporPengguna }) {
  return (
    <>
      {data.diterima.length > 0 && (
        <div>
          <h3 className="text-sm font-bold text-text">
            {data.diterima.length} baris {data.diterapkan ? "diterapkan" : "akan diterapkan"}
          </h3>
          <ul aria-label="Baris diterima" className="mt-1 max-h-72 overflow-y-auto text-sm">
            {data.diterima.map((b) => (
              <li key={b.nomor} className="border-b border-border py-1.5">
                <span className="font-semibold text-text">Baris {b.nomor}:</span> <span className="break-all text-text">{b.email}</span>, {b.peran}
                <span className="block text-text-muted">{b.keterangan}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <BarisDitolak daftar={data.ditolak} />
    </>
  );
}

/** `/modul/pengguna/impor`: daftarkan dosen dan pejabat beserta perannya. */
export function HalamanImporPengguna() {
  const klienKueri = useQueryClient();
  const pilihan = usePilihanPengguna();
  return (
    <div className="flex flex-col gap-6">
      <div>
        <Link to="/modul/pengguna" className={kelasButton("ghost", "-ml-3 w-fit")}>
          <ArrowLeft className="size-4" aria-hidden="true" />
          Kembali ke daftar pengguna
        </Link>
        <h1 className="text-2xl font-extrabold text-navy">Impor dosen dan pejabat</h1>
        <p className="mt-1 text-text-muted">Satu baris untuk satu peran. Pengguna yang belum ada akan didaftarkan; nama yang sudah tersimpan tidak ditimpa.</p>
      </div>

      <Card aria-labelledby="judul-format">
        <CardHeader id="judul-format" judul="Siapkan berkas" deskripsi="Kolom nama, email, dan peran wajib. Tanggal ditulis YYYY-MM-DD." />
        <CardBody className="flex flex-col gap-3">
          <pre className="overflow-x-auto rounded-lg bg-surface p-3 text-sm text-text" tabIndex={0} aria-label="Contoh isi CSV">
            {CONTOH}
          </pre>
          {pilihan.data && (
            <p className="text-sm text-text-muted">
              Kode peran:{" "}
              {pilihan.data.peran
                .map((p) => (p.cakupan === "tidak" ? p.peran : `${p.peran} (isi ${p.cakupan === "prodi" ? "kode_prodi" : "fakultas"})`))
                .join(", ")}
              . Baris dosen_pembimbing juga mengisi nidn.
            </p>
          )}
        </CardBody>
      </Card>

      <Card aria-labelledby="judul-unggah">
        <CardHeader id="judul-unggah" judul="Periksa lalu terapkan" deskripsi="Pratinjau menunjukkan baris yang ditolak sebelum ada yang disimpan." />
        <CardBody>
          <ImporCsv
            kirim={imporPengguna}
            hasil={(data) => <Hasil data={data} />}
            jumlahDapatDiterapkan={(data) => data.diterima.length}
            onDiterapkan={() => void klienKueri.invalidateQueries({ queryKey: ["pengguna"] })}
          />
        </CardBody>
      </Card>
    </div>
  );
}
