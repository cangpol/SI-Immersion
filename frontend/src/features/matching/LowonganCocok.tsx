import { Briefcase } from "lucide-react";
import { Link } from "react-router-dom";
import { useBursa } from "../../api/matching";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { pesanGalat } from "../../lib/galat";
import { FaktaSingkat, tautanLowongan } from "./bursa";

/** Beranda mahasiswa yang belum ditempatkan: tiga lowongan paling cocok dan pintu ke Cari Magang. */
export function LowonganCocok() {
  const q = useBursa({ ukuran: 3 });
  if (q.data && !q.data.masih_memilih) return null;
  return (
    <Card aria-labelledby="judul-lowongan-cocok">
      <CardHeader
        id="judul-lowongan-cocok"
        judul="Lowongan yang cocok untuk Anda"
        deskripsi={
          q.data?.minat_terisi
            ? "Diurutkan dari minat dan motivasi Anda serta capaian prodi."
            : "Diurutkan dari capaian prodi. Isi minat di formulir pendaftaran agar urutannya lebih tepat."
        }
        aksi={
          <Link to="/modul/lowongan" className={kelasButton("primary")}>
            Cari magang
          </Link>
        }
      />
      {q.isPending ? (
        <p role="status" className="px-4 py-4 text-sm text-text-muted sm:px-6">
          Memuat lowongan…
        </p>
      ) : q.isError ? (
        <CardBody>
          <p role="alert" className="text-sm font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
          <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
            Coba lagi
          </Button>
        </CardBody>
      ) : q.data.lowongan.length === 0 ? (
        <EmptyState
          ikon={Briefcase}
          judul="Belum ada lowongan yang tayang"
          deskripsi="Lowongan muncul setelah diajukan mitra dan dipublikasikan Biro Immersion. Sambil menunggu, lengkapi pendaftaran di Berkas Saya."
        />
      ) : (
        <ul className="divide-y divide-border">
          {q.data.lowongan.map((l) => (
            <li key={l.id}>
              <Link to={tautanLowongan(l.id)} className="block px-4 py-3 hover:bg-surface sm:px-6">
                <span className="font-semibold text-primary">{l.judul}</span>
                <FaktaSingkat l={l} />
              </Link>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
