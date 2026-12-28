import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ClipboardList, UserRoundPlus } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { klien } from "../../api/klien";
import { useSaya } from "../../api/kueri";
import { usePendaftaranSaya } from "../../api/pendaftaran";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { TautanKembali } from "../../components/ui/TautanKembali";
import { formatDesimal, labelJenisDokumen } from "../../lib/format";
import { pastikan, pesanGalat } from "../../lib/galat";
import { HalamanModul } from "../modul/HalamanModul";
import { DaftarBerkas } from "./DaftarBerkas";
import { DetailBerkas } from "./DetailBerkas";
import { KartuAkademik } from "./KartuAkademik";

type Program = components["schemas"]["ProgramPendaftaran"];

function RingkasSyarat({ p }: { p: Program }) {
  const s = p.syarat_eligibilitas;
  const syarat: string[] = [];
  if (s.ipk_minimum != null) syarat.push(`IPK minimal ${formatDesimal(s.ipk_minimum)}`);
  if (s.sks_lulus_minimum != null) syarat.push(`SKS lulus minimal ${s.sks_lulus_minimum}`);
  if (s.semester_minimum != null) syarat.push(`semester minimal ${s.semester_minimum}`);
  return (
    <dl className="grid gap-3 rounded-lg bg-surface p-3 text-sm sm:grid-cols-2">
      <div>
        <dt className="font-semibold text-text">Syarat akademik</dt>
        <dd className="text-text-muted">{syarat.length ? syarat.join(", ") : "Tidak ada syarat tambahan selain berstatus aktif."}</dd>
      </div>
      <div>
        <dt className="font-semibold text-text">Dokumen wajib</dt>
        <dd className="text-text-muted">{p.dokumen_wajib.length ? p.dokumen_wajib.map(labelJenisDokumen).join(", ") : "Tidak ada."}</dd>
      </div>
    </dl>
  );
}

/** Mahasiswa yang belum punya Berkas: lihat data akademik (terkunci), pilih satu program, lalu mulai pendaftaran. */
function MulaiPendaftaran({ data }: { data: components["schemas"]["PendaftaranSaya"] }) {
  const klienKueri = useQueryClient();
  const [pilihan, setPilihan] = useState("");
  const program = data.program_tersedia.find((p) => p.id === pilihan) ?? data.program_tersedia[0];
  const m = data.mahasiswa;

  const mulai = useMutation({
    mutationFn: async (programId: string) => pastikan(await klien.POST("/api/pendaftaran", { body: { program_id: programId } })),
    onSuccess: () => klienKueri.invalidateQueries({ queryKey: ["berkas"] }),
  });

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-extrabold text-navy">Daftar Immersion</h1>
        <p className="mt-1 text-sm text-text-muted">
          Belum yakin program mana yang cocok?{" "}
          <Link to="/modul/lowongan" className="font-semibold text-primary underline">
            Lihat lowongan tiap program di Cari Magang
          </Link>
          .
        </p>
      </div>
      <div className="grid gap-6 lg:grid-cols-2 lg:items-start">
      <KartuAkademik d={{ nim: m.nim, nama: m.nama, prodi: m.prodi, ipk: m.ipk, sks_lulus: m.sks_lulus, semester: m.semester, status_aktif: m.status_aktif, disinkronkan_pada: m.disinkronkan_pada }} />
      <Card aria-labelledby="judul-pilih-program">
        <CardHeader id="judul-pilih-program" judul="Pilih program dan mulai pendaftaran" deskripsi="Satu program per periode. Setelah memilih, Anda mengisi formulir, mengunggah dokumen, lalu mengajukan." />
        {data.program_tersedia.length === 0 || !program ? (
          <EmptyState
            ikon={ClipboardList}
            judul="Belum ada program yang membuka pendaftaran"
            deskripsi="Pendaftaran dibuka oleh Biro Layanan Immersion per periode. Cek kembali nanti; Anda akan melihat program di sini begitu pendaftaran dibuka."
            aksi={
              <Link to="/" className={kelasButton("outline")}>
                Kembali ke Beranda
              </Link>
            }
          />
        ) : (
          <CardBody className="flex flex-col gap-4">
            <FormField label="Program (skema)">
              {(f) => (
                <Select {...f} value={program.id} onChange={(e) => setPilihan(e.target.value)}>
                  {data.program_tersedia.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.skema} · {p.periode}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
            <RingkasSyarat p={program} />
            {mulai.isError && (
              <p role="alert" className="text-sm font-medium text-danger">
                {pesanGalat(mulai.error)}
              </p>
            )}
            <Button className="w-full sm:w-auto sm:self-start" memproses={mulai.isPending} onClick={() => mulai.mutate(program.id)}>
              <UserRoundPlus className="size-4" aria-hidden="true" />
              Mulai pendaftaran
            </Button>
          </CardBody>
        )}
      </Card>
      </div>
    </div>
  );
}

/** `/modul/berkas`: halaman "Daftar Immersion" untuk mahasiswa; peran lain mendapat daftar berkas menurut cakupannya. */
export function HalamanBerkasSaya() {
  const saya = useSaya().data;
  const mahasiswa = saya?.peran.some((p) => p.peran === "mahasiswa") ?? false;
  const q = usePendaftaranSaya(mahasiswa);
  if (!saya) return null;

  if (!mahasiswa) {
    if (!saya.menu.includes("berkas")) return <HalamanModul kode="berkas" />;
    const stafBiro = saya.peran.some((p) => p.peran === "staf_biro_immersion");
    return (
      <div className="flex flex-col gap-4">
        <div>
          <h1 className="mb-1 text-2xl font-extrabold text-navy">Berkas</h1>
          <p className="text-sm text-text-muted">
            Berkas yang menunggu keputusan Anda ada di{" "}
            <Link to="/" className="font-semibold text-primary underline">
              Inbox di Beranda
            </Link>
            .
          </p>
        </div>
        {stafBiro && (
          <Card aria-labelledby="judul-penunjukan">
            <CardHeader id="judul-penunjukan" judul="Tunjuk Dosen Pembimbing" deskripsi="Pilih pembimbing untuk mahasiswa di semua prodi, atau ganti pembimbing yang sudah ditunjuk." />
            <CardBody>
              <Link to="/modul/berkas/pembimbing" className={kelasButton("primary", "w-full sm:w-auto")}>
                Buka Penunjukan Pembimbing
              </Link>
            </CardBody>
          </Card>
        )}
        <DaftarBerkas varian="berkas" />
      </div>
    );
  }
  if (q.isPending) {
    return (
      <p role="status" className="py-6 text-sm text-text-muted">
        Memuat pendaftaran…
      </p>
    );
  }
  if (q.isError) {
    return (
      <div role="alert" className="py-6">
        <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
        <Link to="/" className={kelasButton("outline", "mt-3")}>
          Kembali ke Beranda
        </Link>
      </div>
    );
  }
  return q.data.berkas_id ? <DetailBerkas id={q.data.berkas_id} /> : <MulaiPendaftaran data={q.data} />;
}

/** `/modul/berkas/:id`: detail satu berkas bagi pemiliknya maupun peninjau yang berwenang (server menyaring cakupan). */
export function HalamanDetailBerkas() {
  const { id = "" } = useParams();
  return (
    <div className="flex flex-col gap-4">
      <TautanKembali path="/" label="Kembali ke Inbox" />
      <DetailBerkas id={id} />
    </div>
  );
}
