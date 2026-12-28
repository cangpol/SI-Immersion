import { useRingkasanPresensi } from "../../api/presensi";
import { useSaya } from "../../api/kueri";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { DaftarBerkas } from "../berkas/DaftarBerkas";
import { HalamanModul } from "../modul/HalamanModul";
import { punyaPeran } from "../monitoring/peran";
import { TabelBatang } from "../outcome/TabelBatang";
import { HalamanPelaksanaan } from "../pelaksanaan/HalamanPelaksanaan";

/** Persentase kehadiran per program untuk Biro Immersion. Angka dihitung server, sama dengan peringatan dini. */
function RingkasanProgram() {
  const q = useRingkasanPresensi();
  return (
    <Card aria-labelledby="judul-ringkasan-presensi">
      <CardHeader id="judul-ringkasan-presensi" judul="Bandingkan kehadiran tiap program" deskripsi="Hanya hari hadir yang sudah tervalidasi; sakit dan izin yang disetujui tidak mengurangi persentase." />
      <CardBody>
        {q.isPending ? (
          <p className="text-sm text-text-muted">Memuat ringkasan…</p>
        ) : q.isError ? (
          <p role="alert" className="text-sm font-medium text-danger">
            {pesanGalat(q.error)}
          </p>
        ) : q.data.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada program yang pesertanya sedang menjalani pelaksanaan.</p>
        ) : (
          <TabelBatang
            keterangan="Persentase kehadiran per program"
            kolomLabel="Program"
            kolomNilai="Kehadiran"
            baris={q.data.map((p) => ({
              label: `${p.skema} · ${p.periode}`,
              nilai: p.persen_hadir ?? null,
              teks: p.persen_hadir == null ? "Belum ada data" : `${formatDesimal(p.persen_hadir, 1)}% (${p.peserta} peserta)`,
            }))}
          />
        )}
      </CardBody>
    </Card>
  );
}

/**
 * `/modul/presensi`. Mahasiswa mendapat tab Presensi yang sama dengan modul Pelaksanaan (satu tempat absen); Mentor dan
 * Biro mendapat daftar kehadiran yang membuka halaman kehadiran yang sudah ada.
 */
export function HalamanPresensi() {
  const saya = useSaya();
  if (saya.isPending) return <p className="text-sm text-text-muted">Memuat…</p>;
  if (!saya.data?.menu.includes("presensi")) return <HalamanModul kode="presensi" />;
  if (punyaPeran(saya.data, "mahasiswa")) return <HalamanPelaksanaan tabAwal="presensi" />;
  return (
    <div className="flex flex-col gap-4">
      <div>
        <h1 className="mb-1 text-2xl font-extrabold text-navy">Presensi</h1>
        <p className="text-sm text-text-muted">Absen di luar titik, tanpa kode, atau terpilih acak, serta izin, diputuskan Mentor Mitra.</p>
      </div>
      {punyaPeran(saya.data, "staf_biro_immersion", "kepala_biro_immersion") && <RingkasanProgram />}
      <DaftarBerkas varian="presensi" />
    </div>
  );
}
