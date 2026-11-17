import { CircleCheck, CircleX } from "lucide-react";
import type { components } from "../../api/schema";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { formatTanggalJam } from "../../lib/format";

type Syarat = components["schemas"]["HasilSyaratDto"];

const URUTAN = ["status_aktif", "ipk_minimum", "sks_lulus_minimum", "semester_minimum"];
const urut = (k: string) => (URUTAN.includes(k) ? URUTAN.indexOf(k) : URUTAN.length);

/** Hasil cek eligibilitas per syarat: ikon + teks (tidak hanya warna). Dihitung server, bukan diisi pengguna. */
export function Eligibilitas({ hasil: mentah, langsung, dicekPada }: { hasil: Syarat[]; langsung: boolean; dicekPada?: string | null }) {
  const hasil = [...mentah].sort((x, y) => urut(x.kunci) - urut(y.kunci)); // urutan sama untuk hasil langsung dan tersimpan
  const lolosSemua = hasil.length > 0 && hasil.every((s) => s.lolos);
  return (
    <Card aria-labelledby="judul-eligibilitas">
      <CardHeader
        id="judul-eligibilitas"
        judul="Cek eligibilitas"
        deskripsi={
          langsung
            ? "Dihitung sekarang dari data SIAKAD dan Aturan Skema program Anda."
            : dicekPada
              ? `Hasil pemeriksaan tersimpan, ${formatTanggalJam(dicekPada)}.`
              : "Belum ada hasil pemeriksaan tersimpan."
        }
      />
      <CardBody>
        {hasil.length === 0 ? (
          <p className="text-sm text-text-muted">Belum ada hasil. Hasil muncul setelah program dipilih dan berkas diajukan.</p>
        ) : (
          <>
            <p className={lolosSemua ? "mb-3 font-semibold text-success" : "mb-3 font-semibold text-warning"}>
              {lolosSemua ? "Semua syarat akademik terpenuhi." : "Ada syarat yang belum terpenuhi."}
            </p>
            <ul className="flex flex-col gap-3">
              {hasil.map((s) => (
                <li key={s.kunci} className="flex items-start gap-3">
                  {s.lolos ? (
                    <CircleCheck className="mt-0.5 size-5 shrink-0 text-success" aria-hidden="true" />
                  ) : (
                    <CircleX className="mt-0.5 size-5 shrink-0 text-danger" aria-hidden="true" />
                  )}
                  <div>
                    <p className="font-semibold text-text">
                      {s.label}: <span className={s.lolos ? "text-success" : "text-danger"}>{s.lolos ? "Lolos" : "Belum lolos"}</span>
                    </p>
                    <p className="text-sm text-text-muted">
                      {s.nilai_dibaca ? `Data Anda: ${s.nilai_dibaca}` : null}
                      {s.nilai_dibaca && s.nilai_syarat ? " · " : null}
                      {s.nilai_syarat ? `Syarat: ${s.nilai_syarat}` : null}
                    </p>
                    {!s.lolos && s.keterangan && <p className="text-sm font-medium text-danger">{s.keterangan}</p>}
                  </div>
                </li>
              ))}
            </ul>
          </>
        )}
      </CardBody>
    </Card>
  );
}
