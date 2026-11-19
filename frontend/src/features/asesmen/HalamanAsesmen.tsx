import { GraduationCap } from "lucide-react";
import { Link } from "react-router-dom";
import { useBerkasAsesmen, useDaftarPenilaian } from "../../api/asesmen";
import { useSaya } from "../../api/kueri";
import { kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { LABEL_STATUS_BERKAS, LencanaPenilaian } from "./lencana";
import { NavAsesmen } from "./NavAsesmen";

/**
 * Modul Asesmen: berkas yang terkait dengan Anda. Dosen dan Mentor membuka berkas untuk mengisi skor, Kaprodi
 * menetapkan nilai, mahasiswa melihat nilai dan rekognisinya. Tidak ada aksi di daftar ini; aksi ada di halaman berkas.
 */
export function HalamanAsesmen() {
  const saya = useSaya();
  const berkas = useBerkasAsesmen();
  const kaprodi = punyaPeran(saya.data, "kaprodi");
  const menunggu = useDaftarPenilaian("komponen_terisi", kaprodi);
  const mahasiswa = punyaPeran(saya.data, "mahasiswa");

  if (saya.data && !saya.data.menu.includes("asesmen")) return <HalamanModul kode="asesmen" />;

  return (
    <div>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Asesmen</h1>
      <p className="mb-4 text-sm text-text-muted">Penilaian per semester, rekognisi 40 SKS, dan Koreksi Nilai.</p>
      <NavAsesmen />
      <div className="flex flex-col gap-4">
        {kaprodi && menunggu.data && menunggu.data.length > 0 && (
          <Card aria-labelledby="judul-menunggu">
            <CardHeader id="judul-menunggu" judul="Menunggu penetapan Anda" deskripsi="Semua komponen sudah terisi. Tinjau skornya lalu tetapkan nilai semester." />
            <CardBody>
              <ul className="flex flex-col gap-2" aria-label="Penilaian menunggu penetapan">
                {menunggu.data.map((p) => (
                  <li key={p.id} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border px-3 py-2">
                    <span className="text-[15px] text-text">
                      <strong>{p.mahasiswa}</strong> ({p.nim}) · semester {p.semester}
                    </span>
                    <Link to={`/modul/asesmen/berkas/${p.berkas_id}`} className={kelasButton("outline")}>
                      Tinjau
                    </Link>
                  </li>
                ))}
              </ul>
            </CardBody>
          </Card>
        )}
        <Card aria-labelledby="judul-berkas">
          <CardHeader
            id="judul-berkas"
            judul={mahasiswa ? "Nilai dan rekognisi Anda" : "Berkas untuk dinilai"}
            deskripsi={mahasiswa ? "Nilai semester tampil setelah ditetapkan Kaprodi." : "Berkas yang sudah berjalan dan menjadi tanggung jawab Anda."}
          />
          <CardBody>
            {berkas.isPending ? (
              <p className="text-sm text-text-muted">Memuat berkas…</p>
            ) : berkas.isError ? (
              <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
                {pesanGalat(berkas.error)}
              </p>
            ) : berkas.data.length === 0 ? (
              <EmptyState
                ikon={GraduationCap}
                judul="Belum ada berkas untuk dinilai"
                deskripsi={
                  mahasiswa
                    ? "Penilaian muncul di sini setelah Immersion Anda berjalan."
                    : "Berkas muncul di sini setelah mahasiswa mulai menjalani Immersion dan Anda menjadi pembimbing, mentor, atau Kaprodinya."
                }
              />
            ) : (
              <ul className="flex flex-col gap-3" aria-label="Berkas asesmen">
                {berkas.data.map((b) => (
                  <li key={b.berkas_id}>
                    <Card className="flex flex-col gap-3 p-4">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                          <h3 className="text-base font-bold text-text">
                            {b.mahasiswa} <span className="font-normal text-text-muted">({b.nim})</span>
                          </h3>
                          <p className="text-sm text-text-muted">Status berkas: {LABEL_STATUS_BERKAS[b.status_berkas] ?? b.status_berkas}</p>
                        </div>
                        <Link to={`/modul/asesmen/berkas/${b.berkas_id}`} className={kelasButton("outline")}>
                          Buka penilaian
                        </Link>
                      </div>
                      <div className="flex flex-wrap gap-x-4 gap-y-2 text-sm">
                        <span className="flex items-center gap-2">
                          Semester 1 <LencanaPenilaian status={b.semester_1} />
                        </span>
                        <span className="flex items-center gap-2">
                          Semester 2 <LencanaPenilaian status={b.semester_2} />
                        </span>
                      </div>
                    </Card>
                  </li>
                ))}
              </ul>
            )}
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
