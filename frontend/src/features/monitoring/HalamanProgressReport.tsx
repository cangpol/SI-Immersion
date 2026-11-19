import { ArrowLeft, ClipboardList } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { useIsiProgressReport, useProgressReport } from "../../api/monitoring";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { formatTanggalJam } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";

const NAMA_BULAN = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

/** `2026-11` menjadi `November 2026`. */
function namaBulan(b: string): string {
  const [tahun, bulan] = b.split("-");
  return `${NAMA_BULAN[Number(bulan) - 1] ?? bulan} ${tahun}`;
}

function FormProgress({ berkasId, bulanPilihan }: { berkasId: string; bulanPilihan: string[] }) {
  const isi = useIsiProgressReport(berkasId);
  const { tampilkan } = useToast();
  const [bulan, setBulan] = useState(bulanPilihan[0] ?? "");
  const [nilai, setNilai] = useState("");
  const [ringkasan, setRingkasan] = useState("");
  const [catatan, setCatatan] = useState("");
  const [galat, setGalat] = useState<Record<string, string>>({});

  const kirim = () => {
    const g: Record<string, string> = {};
    const n = Number(nilai.trim().replace(",", "."));
    if (!bulan) g.bulan = "Pilih bulan yang dilaporkan.";
    if (nilai.trim() === "" || !Number.isFinite(n) || !Number.isInteger(n) || n < 0 || n > 100) g.nilai = "Nilai formatif berupa angka bulat 0 sampai 100.";
    if (!ringkasan.trim()) g.ringkasan = "Tulis ringkasan kinerja mahasiswa pada bulan itu.";
    setGalat(g);
    if (Object.keys(g).length) return;
    isi.mutate(
      { bulan, nilai_formatif: n, ringkasan: ringkasan.trim(), catatan },
      {
        onSuccess: (r) => {
          tampilkan({ judul: "Progress report tersimpan", pesan: r.versi > 1 ? `Versi ${r.versi}; versi sebelumnya tetap tersimpan.` : "Terima kasih." });
          setNilai("");
          setRingkasan("");
          setCatatan("");
        },
      },
    );
  };

  return (
    <form
      noValidate
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        kirim();
      }}
    >
      <FormField label="Bulan" galat={galat.bulan} petunjuk="Bulan yang belum diisi, atau bulan yang sudah diisi bila ingin mengoreksi (versi baru; versi lama tetap tersimpan).">
        {(p) => (
          <Select {...p} value={bulan} onChange={(e) => setBulan(e.target.value)}>
            {bulanPilihan.map((b) => (
              <option key={b} value={b}>
                {namaBulan(b)}
              </option>
            ))}
          </Select>
        )}
      </FormField>
      <FormField label="Nilai formatif (0 sampai 100)" galat={galat.nilai}>
        {(p) => <Input {...p} inputMode="numeric" value={nilai} onChange={(e) => setNilai(e.target.value)} />}
      </FormField>
      <FormField label="Ringkasan kinerja" galat={galat.ringkasan}>
        {(p) => <Textarea {...p} rows={4} maxLength={2000} value={ringkasan} onChange={(e) => setRingkasan(e.target.value)} />}
      </FormField>
      <FormField label="Catatan perbaikan (opsional)">{(p) => <Textarea {...p} rows={3} maxLength={2000} value={catatan} onChange={(e) => setCatatan(e.target.value)} />}</FormField>
      {isi.isError && (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(isi.error)}
        </p>
      )}
      <Button type="submit" memproses={isi.isPending} className="w-full sm:w-auto sm:self-start">
        Simpan progress report
      </Button>
    </form>
  );
}

/**
 * Progress report bulanan Mentor untuk satu berkas. Hanya Mentor penempatan yang mengisi; pembaca lain (Dosen, Kaprodi,
 * Staf, Kepala Biro) hanya melihat. Mahasiswa tidak melihat nilai formatif (nilai sementara adalah wilayah asesmen).
 */
export function HalamanProgressReport() {
  const { berkasId = "" } = useParams();
  const data = useProgressReport(berkasId);

  return (
    <div>
      <Link to="/modul/pelaksanaan" className={kelasButton("ghost", "-ml-3 mb-2")}>
        <ArrowLeft className="size-4" aria-hidden="true" />
        Kembali
      </Link>
      <h1 className="mb-1 text-2xl font-extrabold text-navy">Progress report</h1>
      <p className="mb-4 text-sm text-text-muted">Penilaian kinerja bulanan dari Mentor Mitra. Nilai formatif dipakai untuk peringatan dini.</p>
      {data.isPending ? (
        <p className="text-sm text-text-muted">Memuat progress report…</p>
      ) : data.isError ? (
        <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-sm font-medium text-danger">
          {pesanGalat(data.error)}
        </p>
      ) : (
        (() => {
          const d = data.data;
          // Bulan belum diisi lebih dulu, lalu bulan berjalan (bulannya dari server), lalu bulan yang sudah diisi untuk koreksi.
          const sudah = d.laporan.map((l) => l.bulan);
          const bulanPilihan = [...d.bulan_belum_diisi, ...(sudah.includes(d.bulan_berjalan) ? [] : [d.bulan_berjalan]), ...sudah];
          return (
            <div className="flex flex-col gap-4">
              {d.boleh_mengisi && (
                <Card>
                  <CardHeader judul="Isi progress report" deskripsi={d.bulan_belum_diisi.length ? `Belum diisi: ${d.bulan_belum_diisi.map(namaBulan).join(", ")}.` : "Semua bulan yang sudah lewat telah diisi."} />
                  <CardBody>
                    {bulanPilihan.length ? (
                      <FormProgress berkasId={berkasId} bulanPilihan={bulanPilihan} />
                    ) : (
                      <p className="text-sm text-text-muted">Belum ada bulan yang dapat dilaporkan. Progress report dapat diisi untuk bulan berjalan dan bulan yang sudah lewat.</p>
                    )}
                  </CardBody>
                </Card>
              )}
              <Card>
                <CardHeader judul="Riwayat progress report" />
                <CardBody>
                  {d.laporan.length === 0 ? (
                    <EmptyState
                      ikon={ClipboardList}
                      judul="Belum ada progress report"
                      deskripsi={d.boleh_mengisi ? "Isi progress report bulan yang sudah lewat lewat formulir di atas." : "Progress report muncul di sini setelah Mentor mengisinya."}
                    />
                  ) : (
                    <ul className="flex flex-col gap-3" aria-label="Progress report">
                      {d.laporan.map((l) => (
                        <li key={l.id}>
                          <Card className="flex flex-col gap-1.5 p-4 text-sm">
                            <div className="flex flex-wrap items-center justify-between gap-2">
                              <h3 className="text-base font-bold text-text">{namaBulan(l.bulan)}</h3>
                              <p className="font-semibold text-text">Nilai formatif {l.nilai_formatif}</p>
                            </div>
                            <p className="whitespace-pre-line text-text">{l.ringkasan}</p>
                            {l.catatan && <p className="whitespace-pre-line text-text-muted">Catatan perbaikan: {l.catatan}</p>}
                            <p className="text-text-muted">
                              Versi {l.versi} · {l.diisi_oleh} · {formatTanggalJam(l.diisi_pada)}
                            </p>
                          </Card>
                        </li>
                      ))}
                    </ul>
                  )}
                </CardBody>
              </Card>
            </div>
          );
        })()
      )}
    </div>
  );
}
