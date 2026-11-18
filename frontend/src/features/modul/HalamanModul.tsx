import { DoorClosed } from "lucide-react";
import { Link, useParams } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { namaModul } from "../../app/menu";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { kelasButton } from "../../components/ui/Button";

/**
 * Tempat sementara modul yang belum dibangun. Sesuai spesifikasi, proses yang modulnya belum ada BELUM DIBUKA
 * (tidak dijalankan sementara di tempat lain). Hanya modul yang diizinkan /api/saya yang dapat dibuka.
 */
export function HalamanModul({ kode: kodeProp }: { kode?: string } = {}) {
  const { kode: kodeRute = "" } = useParams();
  const kode = kodeProp ?? kodeRute;
  const saya = useSaya();
  const diizinkan = saya.data?.menu.includes(kode) ?? false;
  const nama = namaModul(kode);

  return (
    <div>
      <h1 className="mb-4 text-2xl font-extrabold text-navy">{diizinkan ? nama : "Halaman tidak tersedia"}</h1>
      <Card>
        {diizinkan ? (
          <EmptyState
            ikon={DoorClosed}
            judul={`Modul ${nama} belum dibuka`}
            deskripsi="Modul ini sedang dibangun. Selama belum dibuka, prosesnya belum dijalankan di mana pun supaya tidak ada jalur ganda. Tugas yang menunggu Anda tetap muncul di Beranda."
            aksi={
              <Link to="/" className={kelasButton("primary")}>
                Kembali ke Beranda
              </Link>
            }
          />
        ) : (
          <EmptyState
            ikon={DoorClosed}
            judul="Anda tidak memiliki akses ke halaman ini"
            deskripsi="Peran Anda tidak mencakup modul ini. Bila seharusnya Anda memilikinya, hubungi Biro IT untuk memeriksa peran akun Anda."
            aksi={
              <Link to="/" className={kelasButton("primary")}>
                Kembali ke Beranda
              </Link>
            }
          />
        )}
      </Card>
    </div>
  );
}
