import { ArrowLeft, CircleCheck, CircleOff, TriangleAlert, UserPlus, UserRoundCheck, Users } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { useMitraPic } from "../../api/lowongan";
import { useAksiAkunMentor, useMentorPenempatan, useTimMentor, useUndangMentor } from "../../api/mentor";
import type { components } from "../../api/schema";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { DialogForm } from "../../components/ui/DialogForm";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Input, Textarea } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";
import { DialogSandi } from "./DialogSandi";

type Anggota = components["schemas"]["AnggotaMentor"];
type Penempatan = components["schemas"]["PenempatanMentor"];
type Sandi = { judul: string; deskripsi: string; sandi: string };

const sandiMentor = (judul: string, email: string, sandi: string): Sandi => ({
  judul,
  sandi,
  deskripsi: `Serahkan kata sandi sementara ini kepada Mentor (${email}) lewat jalur yang aman. Kata sandi hanya tampil sekali ini dan tidak dapat dilihat lagi.`,
});

function DialogUndangMentor({ mitraId, onTutup, onSandi }: { mitraId: string; onTutup: () => void; onSandi: (s: Sandi) => void }) {
  const emailSaya = useSaya().data?.email;
  const undang = useUndangMentor(mitraId);
  const { tampilkan } = useToast();
  const [nama, setNama] = useState("");
  const [email, setEmail] = useState("");
  const [jabatan, setJabatan] = useState("");
  const [galatLokal, setGalatLokal] = useState<string>();
  const sendiri = !!emailSaya && email.trim().toLowerCase() === emailSaya.toLowerCase();

  return (
    <DialogForm
      judul="Undang Mentor"
      deskripsi="Membuat akun Mentor untuk organisasi Anda. Mentor masuk dengan kata sandi sementara dan kode OTP yang dikirim ke emailnya."
      labelKirim="Undang Mentor"
      onTutup={onTutup}
      memproses={undang.isPending}
      galat={galatLokal ?? (undang.isError ? pesanGalat(undang.error) : null)}
      onKirim={() => {
        if ((!sendiri && !nama.trim()) || !email.trim() || !jabatan.trim()) {
          setGalatLokal("Lengkapi nama, email, dan jabatan Mentor.");
          return;
        }
        setGalatLokal(undefined);
        undang.mutate(
          { nama: nama.trim(), email: email.trim(), jabatan: jabatan.trim() },
          {
            onSuccess: (h) => {
              if (h.kata_sandi_sementara) onSandi(sandiMentor("Mentor diundang", email.trim(), h.kata_sandi_sementara));
              else tampilkan({ judul: "Anda kini juga Mentor", pesan: "Peran Mentor ditambahkan ke akun Anda; cara masuk tidak berubah." });
              onTutup();
            },
          },
        );
      }}
    >
      <FormField label="Nama Mentor">{(p) => <Input {...p} value={nama} onChange={(e) => setNama(e.target.value)} maxLength={150} disabled={sendiri} />}</FormField>
      <FormField label="Email Mentor" petunjuk={sendiri ? "Ini email Anda: peran Mentor akan ditambahkan ke akun Anda sendiri." : "Dipakai untuk masuk dan menerima kode OTP. Pakai email milik Mentor sendiri."}>
        {(p) => <Input {...p} type="email" value={email} onChange={(e) => setEmail(e.target.value)} />}
      </FormField>
      <FormField label="Jabatan">{(p) => <Input {...p} value={jabatan} onChange={(e) => setJabatan(e.target.value)} maxLength={100} />}</FormField>
    </DialogForm>
  );
}

function DaftarMentor({ mitraId, mentor, onSandi }: { mitraId: string; mentor: Anggota[]; onSandi: (s: Sandi) => void }) {
  const aksi = useAksiAkunMentor(mitraId);
  const { tampilkan } = useToast();
  const [undang, setUndang] = useState(false);
  const [dinonaktifkan, setDinonaktifkan] = useState<Anggota | null>(null);
  const [diaktifkan, setDiaktifkan] = useState<Anggota | null>(null);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  const tutup = () => {
    setDinonaktifkan(null);
    setDiaktifkan(null);
    setAlasan("");
    setGalatAlasan(undefined);
    aksi.reset();
  };
  const tombolUndang = (
    <Button onClick={() => setUndang(true)}>
      <UserPlus className="size-4" aria-hidden="true" />
      Undang Mentor
    </Button>
  );

  return (
    <Card aria-labelledby="judul-anggota">
      <CardHeader id="judul-anggota" judul="Kelola Mentor Anda" deskripsi="Mentor mengonfirmasi logbook, memeriksa laporan, dan memutuskan absen di luar titik." aksi={mentor.length > 0 ? tombolUndang : undefined} />
      {mentor.length === 0 ? (
        <EmptyState ikon={Users} judul="Belum ada Mentor" deskripsi="Undang Mentor lebih dulu, lalu tautkan ke lowongan. Tanpa Mentor, penempatan tidak dapat ditetapkan." aksi={tombolUndang} />
      ) : (
        <ul aria-label="Daftar Mentor" className="divide-y divide-border">
          {mentor.map((m) => (
            <li key={m.id} className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:justify-between sm:px-6">
              <div className="min-w-0">
                <p className="font-semibold text-text">
                  {m.nama}
                  {m.akun_sendiri && <span className="font-normal text-text-muted"> (Anda)</span>}
                </p>
                <p className="break-all text-sm text-text-muted">
                  {m.jabatan ? `${m.jabatan} · ` : ""}
                  {m.email}
                </p>
                <p className="text-sm text-text-muted">
                  {m.jumlah_mahasiswa} mahasiswa · {m.jumlah_lowongan} lowongan · {m.tugas_menunggu} tugas menunggu
                </p>
                <div className="mt-1">
                  {m.aktif ? (
                    <Lencana ikon={CircleCheck} nada="sukses">
                      Aktif
                    </Lencana>
                  ) : (
                    <Lencana ikon={CircleOff} nada="netral">
                      Nonaktif
                    </Lencana>
                  )}
                </div>
              </div>
              <Button
                varian="outline"
                className="shrink-0"
                aria-label={m.aktif ? `Nonaktifkan ${m.nama}` : `Aktifkan kembali ${m.nama}`}
                onClick={() => (m.aktif ? setDinonaktifkan(m) : setDiaktifkan(m))}
              >
                {m.aktif ? "Nonaktifkan" : "Aktifkan kembali"}
              </Button>
            </li>
          ))}
        </ul>
      )}

      {undang && <DialogUndangMentor mitraId={mitraId} onTutup={() => setUndang(false)} onSandi={onSandi} />}
      {dinonaktifkan && (
        <DialogForm
          judul={`Nonaktifkan ${dinonaktifkan.nama}?`}
          deskripsi={`Wewenang Mentornya berakhir sekarang. ${dinonaktifkan.jumlah_mahasiswa} mahasiswa akan ditandai perlu Mentor baru (tugasnya menunggu sampai diganti) dan ${dinonaktifkan.jumlah_lowongan} tautan lowongan dilepas.`}
          labelKirim="Nonaktifkan Mentor"
          memproses={aksi.isPending}
          galat={aksi.isError ? pesanGalat(aksi.error) : null}
          onTutup={tutup}
          onKirim={() => {
            if (!alasan.trim()) return setGalatAlasan("Tulis alasan singkat, mis. pindah divisi.");
            setGalatAlasan(undefined);
            aksi.mutate(
              { mentorId: dinonaktifkan.id, body: { aksi: "nonaktifkan_mentor", alasan: alasan.trim() } },
              {
                onSuccess: () => {
                  tampilkan({ judul: "Mentor dinonaktifkan" });
                  tutup();
                },
              },
            );
          }}
        >
          <FormField label="Alasan" galat={galatAlasan}>
            {(p) => <Textarea {...p} value={alasan} maxLength={1000} onChange={(e) => setAlasan(e.target.value)} />}
          </FormField>
        </DialogForm>
      )}
      {diaktifkan && (
        <ConfirmDialog
          terbuka
          judul={`Aktifkan kembali ${diaktifkan.nama}?`}
          deskripsi="Bila akunnya sempat dimatikan, kata sandi sementara baru dibuat dan ditampilkan sekali. Tautan lowongan tidak dipulihkan otomatis."
          labelKonfirmasi="Aktifkan kembali"
          memproses={aksi.isPending}
          galat={aksi.isError ? pesanGalat(aksi.error) : null}
          onTutup={tutup}
          onKonfirmasi={() =>
            aksi.mutate(
              { mentorId: diaktifkan.id, body: { aksi: "aktifkan_mentor" } },
              {
                onSuccess: (h) => {
                  if (h.kata_sandi_sementara) onSandi(sandiMentor("Mentor aktif kembali", diaktifkan.email, h.kata_sandi_sementara));
                  else tampilkan({ judul: "Mentor aktif kembali" });
                  tutup();
                },
              },
            )
          }
        />
      )}
    </Card>
  );
}

function MentorMahasiswa({ penempatan, mentor }: { penempatan: Penempatan[]; mentor: Anggota[] }) {
  const kirim = useMentorPenempatan();
  const { tampilkan } = useToast();
  const [terpilih, setTerpilih] = useState<ReadonlySet<string>>(new Set());
  const [mentorId, setMentorId] = useState("");
  const [dialog, setDialog] = useState(false);
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  // Hanya yang masih ada di daftar server yang dianggap terpilih.
  const dipilih = penempatan.filter((p) => terpilih.has(p.id));
  const punya = dipilih.filter((p) => p.mentor_id).length;
  const campur = punya > 0 && punya < dipilih.length;
  const ganti = dipilih.length > 0 && punya === dipilih.length;
  const pilihan = mentor.filter((m) => m.aktif);
  const dipakai = pilihan.find((m) => m.id === mentorId);

  const simpan = (denganAlasan?: string) => {
    if (!dipakai || dipilih.length === 0) return;
    kirim.mutate(
      { aksi: ganti ? "ganti_mentor" : "tunjuk_mentor", penempatan_ids: dipilih.map((p) => p.id), mentor_id: dipakai.id, alasan: denganAlasan },
      {
        onSuccess: (h) => {
          tampilkan({ judul: ganti ? "Mentor diganti" : "Mentor ditunjuk", pesan: `${h.mentor} kini menangani ${h.jumlah} mahasiswa pilihan Anda.` });
          setTerpilih(new Set());
          setMentorId("");
          setAlasan("");
          setDialog(false);
        },
      },
    );
  };

  return (
    <Card aria-labelledby="judul-penempatan">
      <CardHeader id="judul-penempatan" judul="Tentukan Mentor tiap mahasiswa" deskripsi="Mengganti Mentor memindahkan logbook, laporan, absen, dan izin yang menunggu ke Mentor baru." />
      {penempatan.length === 0 ? (
        <EmptyState
          ikon={Users}
          judul="Belum ada mahasiswa yang ditempatkan"
          deskripsi="Setelah penempatan ditetapkan, mahasiswa muncul di sini beserta Mentornya."
          aksi={
            <Link to="/modul/matching" className={kelasButton("outline")}>
              Lihat kandidat di Matching
            </Link>
          }
        />
      ) : (
        <>
          <ul aria-label="Mentor tiap mahasiswa" className="divide-y divide-border">
            {penempatan.map((p) => (
              <li key={p.id} className="flex items-start gap-2 px-2 py-2 sm:px-4">
                <label className="flex size-11 shrink-0 cursor-pointer items-center justify-center">
                  <input
                    type="checkbox"
                    className="size-5 accent-primary"
                    aria-label={`Pilih ${p.mahasiswa}`}
                    checked={terpilih.has(p.id)}
                    onChange={(e) => {
                      const baru = new Set(terpilih);
                      if (e.target.checked) baru.add(p.id);
                      else baru.delete(p.id);
                      setTerpilih(baru);
                      kirim.reset();
                    }}
                  />
                </label>
                <div className="min-w-0 flex-1">
                  <p className="font-semibold text-text">{p.mahasiswa}</p>
                  <p className="text-sm text-text-muted">
                    {p.lowongan} · Mentor: {p.mentor ?? "belum ada"}
                  </p>
                  <div className="mt-1 flex flex-wrap gap-2">
                    <StatusBadge status={p.status} label={p.status_label} />
                    {p.perlu_mentor && (
                      <Lencana ikon={TriangleAlert} nada="peringatan">
                        Perlu Mentor baru
                      </Lencana>
                    )}
                  </div>
                </div>
              </li>
            ))}
          </ul>
          <CardBody className="flex flex-col gap-3 border-t border-border">
            <div className="w-full sm:max-w-md">
              <FormField label="Mentor untuk pilihan" petunjuk={campur ? "Pilih mahasiswa yang sama-sama sudah, atau sama-sama belum, punya Mentor." : undefined}>
                {(f) => (
                  <Select {...f} value={dipakai?.id ?? ""} onChange={(e) => setMentorId(e.target.value)}>
                    <option value="">Pilih Mentor…</option>
                    {pilihan.map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.nama} ({m.jumlah_mahasiswa} mahasiswa)
                      </option>
                    ))}
                  </Select>
                )}
              </FormField>
            </div>
            {kirim.isError && !dialog && (
              <p role="alert" className="text-sm font-medium text-danger">
                {pesanGalat(kirim.error)}
              </p>
            )}
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <Button
                className="w-full sm:w-auto"
                disabled={!dipakai || dipilih.length === 0 || campur}
                memproses={kirim.isPending && !dialog}
                onClick={() => {
                  if (!ganti) return simpan();
                  kirim.reset();
                  setGalatAlasan(undefined);
                  setDialog(true);
                }}
              >
                <UserRoundCheck className="size-4" aria-hidden="true" />
                {ganti ? "Ganti Mentor" : "Tunjuk Mentor"}
              </Button>
              <p className="text-sm text-text-muted" aria-live="polite">
                {dipilih.length === 0 ? "Centang mahasiswa di daftar lebih dulu." : `${dipilih.length} mahasiswa dipilih.`}
              </p>
            </div>
          </CardBody>
        </>
      )}
      {dialog && dipakai && (
        <DialogForm
          judul="Ganti Mentor?"
          deskripsi={`${dipakai.nama} akan menangani ${dipilih.length} mahasiswa pilihan Anda. Tugas yang menunggu Mentor pindah ke antreannya.`}
          labelKirim="Ganti Mentor"
          memproses={kirim.isPending}
          galat={kirim.isError ? pesanGalat(kirim.error) : null}
          onTutup={() => {
            setDialog(false);
            kirim.reset();
          }}
          onKirim={() => {
            if (!alasan.trim()) return setGalatAlasan("Tulis alasan penggantian, mis. Mentor lama pindah divisi.");
            setGalatAlasan(undefined);
            simpan(alasan.trim());
          }}
        >
          <FormField label="Alasan penggantian" galat={galatAlasan}>
            {(f) => <Textarea {...f} value={alasan} maxLength={1000} onChange={(e) => setAlasan(e.target.value)} />}
          </FormField>
        </DialogForm>
      )}
    </Card>
  );
}

/** `/modul/mitra/tim-mentor`: PIC Mitra mengundang dan mengelola Mentor, serta menentukan Mentor tiap mahasiswa. */
export function HalamanTimMentor() {
  const mitraId = useMitraPic();
  const tim = useTimMentor(mitraId);
  const [sandi, setSandi] = useState<Sandi | null>(null);

  return (
    <div className="flex flex-col gap-6">
      <div>
        <Link to="/modul/mitra" className={kelasButton("ghost", "-ml-3 w-fit")}>
          <ArrowLeft className="size-4" aria-hidden="true" />
          Kembali ke Mitra
        </Link>
        <h1 className="text-2xl font-extrabold text-navy">Tim Mentor</h1>
      </div>
      {!mitraId ? (
        <Card>
          <EmptyState
            ikon={Users}
            judul="Layar ini untuk PIC Mitra"
            deskripsi="Hanya PIC sebuah mitra yang mengelola Mentornya."
            aksi={
              <Link to="/" className={kelasButton("primary")}>
                Kembali ke Beranda
              </Link>
            }
          />
        </Card>
      ) : tim.isPending ? (
        <p role="status" className="text-sm text-text-muted">
          Memuat Tim Mentor…
        </p>
      ) : tim.isError ? (
        <p role="alert" className="font-medium text-danger">
          {pesanGalat(tim.error)}
        </p>
      ) : (
        <>
          <DaftarMentor mitraId={mitraId} mentor={tim.data.mentor} onSandi={setSandi} />
          <MentorMahasiswa penempatan={tim.data.penempatan} mentor={tim.data.mentor} />
        </>
      )}
      {sandi && <DialogSandi {...sandi} onTutup={() => setSandi(null)} />}
    </div>
  );
}
