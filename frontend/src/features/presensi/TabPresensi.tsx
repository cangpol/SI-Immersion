import { Camera, CalendarClock, CircleAlert, LogOut, QrCode } from "lucide-react";
import { useState } from "react";
import { useSearchParams } from "react-router-dom";
import { usePresensi, type JenisPresensi } from "../../api/presensi";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { formatTanggal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";
import { tampilanKode } from "./kode";
import { DialogAbsen } from "./DialogAbsen";
import { DialogIzin } from "./DialogIzin";
import { KalenderKehadiran } from "./KalenderKehadiran";

/**
 * Presensi mahasiswa: tombol absen hanya aktif sesuai keadaan dari server (jam kerja LA, belum absen, tanpa izin), foto
 * dan lokasi diambil di dialog absen, dan kalender kehadiran bulanan. Browser tidak pernah memutuskan boleh atau tidaknya.
 */
export function TabPresensi({ berkasId }: { berkasId: string }) {
  const [bulan, setBulan] = useState<string>();
  const [absen, setAbsen] = useState<JenisPresensi | null>(null);
  const [izin, setIzin] = useState(false);
  // QR di layar tempat magang membuka halaman ini dengan ?kode=...
  const [param, setParam] = useSearchParams();
  const kode = param.get("kode") ?? "";
  const q = usePresensi(berkasId, bulan);

  if (q.isPending) return <p className="text-sm text-text-muted">Memuat presensi…</p>;
  if (q.isError || !q.data) {
    return (
      <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
        {pesanGalat(q.error)}
      </p>
    );
  }
  const d = q.data;
  const h = d.hari_ini;
  return (
    <div className="flex flex-col gap-4">
      {h && (
        <Card aria-labelledby="judul-hari-ini">
          <CardHeader
            id="judul-hari-ini"
            judul="Absen hari ini"
            deskripsi={`${formatTanggal(h.tanggal)} · ${h.jadwal_hari_ini ? `jam kerja ${h.jadwal_hari_ini.replaceAll(":", ".")} WIB` : "bukan hari kerja menurut Learning Agreement"}`}
          />
          <CardBody className="flex flex-col gap-3">
            <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-text-muted">
              <li>Masuk: {h.sudah_masuk ? "sudah absen" : "belum absen"}</li>
              <li>Pulang: {h.sudah_pulang ? "sudah absen" : "belum absen"}</li>
            </ul>
            {h.alasan && !h.bisa_masuk && !h.bisa_pulang && (
              <p className="flex items-start gap-2 rounded-lg bg-amber-50 px-3 py-2 text-sm text-warning">
                <CircleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                {h.alasan}
              </p>
            )}
            {kode && h.perlu_kode && (h.bisa_masuk || h.bisa_pulang) && (
              <p role="status" className="flex items-start gap-2 rounded-lg bg-green-50 px-3 py-2 text-sm text-success">
                <QrCode className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                Kode {tampilanKode(kode)} terbaca. Lanjutkan absen sekarang, kode ini berlaku sekitar dua menit.
              </p>
            )}
            {!kode && h.perlu_kode && (h.bisa_masuk || h.bisa_pulang) && (
              <p className="text-sm text-text-muted">Pindai QR di layar tempat magang dengan kamera HP, atau siapkan kodenya untuk diketik.</p>
            )}
            <div className="flex flex-col gap-2 sm:flex-row">
              <Button className="w-full sm:w-auto" varian={h.bisa_masuk ? "primary" : "outline"} disabled={!h.bisa_masuk} onClick={() => setAbsen("masuk")}>
                <Camera className="size-4" aria-hidden="true" />
                Absen masuk
              </Button>
              <Button className="w-full sm:w-auto" varian={h.bisa_pulang ? "primary" : "outline"} disabled={!h.bisa_pulang} onClick={() => setAbsen("pulang")}>
                <LogOut className="size-4" aria-hidden="true" />
                Absen pulang
              </Button>
            </div>
          </CardBody>
        </Card>
      )}
      <Card aria-labelledby="judul-kalender">
        <CardHeader
          id="judul-kalender"
          judul="Kalender kehadiran"
          deskripsi="Absen di luar titik, tanpa kode, atau terpilih acak menunggu konfirmasi Mentor. Sakit, izin, dan kerja di lokasi lain diajukan lewat tombol Ajukan izin."
          aksi={
            <Button varian="outline" onClick={() => setIzin(true)}>
              <CalendarClock className="size-4" aria-hidden="true" />
              Ajukan izin
            </Button>
          }
        />
        <CardBody>
          <KalenderKehadiran data={d} onGeser={setBulan} />
        </CardBody>
      </Card>
      {absen && <DialogAbsen berkasId={berkasId} jenis={absen} titik={d.titik} perluKode={h?.perlu_kode ?? false} kodeAwal={kode} onTutup={() => {
        setAbsen(null);
        // Kode dari QR hanya untuk satu absen.
        if (kode) setParam({}, { replace: true });
      }} />}
      {izin && <DialogIzin berkasId={berkasId} onTutup={() => setIzin(false)} />}
    </div>
  );
}
