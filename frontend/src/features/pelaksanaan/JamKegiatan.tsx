import { formatDesimal } from "../../lib/format";

/**
 * Jam hadir minggu ini dari presensi tervalidasi (sesuai titik atau dikonfirmasi Mentor). Dihitung server saat dibaca;
 * tidak diisi manual. Istirahat tidak dipotong.
 */
export function JamKegiatan({ jam, tersedia, untukMahasiswa = false }: { jam?: number | null; tersedia: boolean; untukMahasiswa?: boolean }) {
  return (
    <p className="rounded-lg bg-surface px-3 py-2 text-sm text-text-muted">
      {tersedia && jam != null
        ? `Jam hadir tervalidasi minggu ini: ${formatDesimal(jam, 1)} jam, dihitung dari presensi yang sesuai titik atau dikonfirmasi Mentor.`
        : `Jam kegiatan: belum tersedia. Jam terisi otomatis dari presensi yang tervalidasi${untukMahasiswa ? ", jadi tidak perlu Anda isi" : ""}.`}
    </p>
  );
}
