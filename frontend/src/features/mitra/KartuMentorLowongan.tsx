import { CircleOff, UserRoundCheck } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { useTautkanMentor, useTimMentor } from "../../api/mentor";
import type { components } from "../../api/schema";
import { Button } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { FormField } from "../../components/ui/FormField";
import { Textarea } from "../../components/ui/Input";
import { Lencana } from "../../components/ui/Lencana";
import { Select } from "../../components/ui/Select";
import { useToast } from "../../components/ui/Toast";
import { pesanGalat } from "../../lib/galat";

type Detail = components["schemas"]["DetailLowongan"];

/** Formulir PIC untuk menautkan atau mengganti Mentor lowongan. Server memeriksa ulang peran, cakupan, dan Mentornya. */
function FormTautkan({ l }: { l: Detail }) {
  const tim = useTimMentor(l.mitra_id);
  const tautkan = useTautkanMentor(l.id);
  const { tampilkan } = useToast();
  const [mentorId, setMentorId] = useState("");
  const [alasan, setAlasan] = useState("");
  const [galatAlasan, setGalatAlasan] = useState<string>();
  const mengganti = !!l.mentor_id;
  const pilihan = (tim.data?.mentor ?? []).filter((m) => m.aktif && m.id !== l.mentor_id);

  if (tim.isError) return <p className="text-sm font-medium text-danger">{pesanGalat(tim.error)}</p>;
  if (tim.data && pilihan.length === 0) {
    return (
      <p className="text-sm text-text-muted">
        {mengganti ? "Tidak ada Mentor aktif lain." : "Belum ada Mentor aktif."}{" "}
        <Link to="/modul/mitra/tim-mentor" className="font-semibold text-primary underline">
          Undang Mentor di Tim Mentor
        </Link>
        .
      </p>
    );
  }
  return (
    <form
      noValidate
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (!mentorId) return;
        if (mengganti && !alasan.trim()) return setGalatAlasan("Tulis alasan penggantian Mentor.");
        setGalatAlasan(undefined);
        tautkan.mutate(
          { mentor_id: mentorId, alasan: mengganti ? alasan.trim() : undefined },
          {
            onSuccess: () => {
              setMentorId("");
              setAlasan("");
              tampilkan({ judul: "Mentor ditautkan", pesan: "Dipakai untuk penempatan berikutnya di lowongan ini." });
            },
          },
        );
      }}
    >
      <div className="w-full sm:max-w-md">
        <FormField label={mengganti ? "Mentor pengganti" : "Pilih Mentor"}>
          {(p) => (
            <Select {...p} value={mentorId} onChange={(e) => setMentorId(e.target.value)}>
              <option value="">Pilih Mentor…</option>
              {pilihan.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.nama}
                </option>
              ))}
            </Select>
          )}
        </FormField>
      </div>
      {mengganti && (
        <FormField label="Alasan penggantian" galat={galatAlasan} petunjuk="Penempatan yang sudah berjalan diganti dari layar Tim Mentor.">
          {(p) => <Textarea {...p} rows={2} maxLength={1000} value={alasan} onChange={(e) => setAlasan(e.target.value)} />}
        </FormField>
      )}
      {tautkan.isError && (
        <p role="alert" className="text-sm font-medium text-danger">
          {pesanGalat(tautkan.error)}
        </p>
      )}
      <Button type="submit" className="w-full sm:w-auto sm:self-start" memproses={tautkan.isPending} disabled={!mentorId}>
        <UserRoundCheck className="size-4" aria-hidden="true" />
        Tautkan Mentor
      </Button>
    </form>
  );
}

export function KartuMentorLowongan({ l }: { l: Detail }) {
  return (
    <Card aria-labelledby="judul-mentor">
      <CardHeader id="judul-mentor" judul="Mentor lowongan" deskripsi="Penempatan di lowongan ini hanya bisa ditetapkan bila Mentornya aktif." />
      <CardBody className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-2">
          <p className="font-semibold text-text">{l.mentor ?? <span className="text-text-muted">Belum ada Mentor</span>}</p>
          {l.mentor && !l.mentor_aktif && (
            <Lencana ikon={CircleOff} nada="peringatan">
              Nonaktif
            </Lencana>
          )}
        </div>
        {l.boleh_tautkan_mentor && <FormTautkan l={l} />}
      </CardBody>
    </Card>
  );
}
