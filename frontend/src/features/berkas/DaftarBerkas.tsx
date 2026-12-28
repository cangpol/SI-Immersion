import { FolderSearch } from "lucide-react";
import { useCallback, useState } from "react";
import { Link } from "react-router-dom";
import { useDaftarBerkas, type BarisBerkas, type KelompokBerkas } from "../../api/berkas";
import { Button, kelasButton } from "../../components/ui/Button";
import { Card, CardBody, CardHeader } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FormField } from "../../components/ui/FormField";
import { Select } from "../../components/ui/Select";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Tabel, type Kolom } from "../../components/ui/Tabel";
import { formatDesimal } from "../../lib/format";
import { pesanGalat } from "../../lib/galat";

const UKURAN = 20;

const KELOMPOK: [KelompokBerkas, string][] = [
  ["pendaftaran", "Pendaftaran (Draf sampai Eligible)"],
  ["penempatan", "Matching sampai LA lengkap"],
  ["pelaksanaan", "Sedang pelaksanaan"],
  ["asesmen", "Selesai pelaksanaan sampai ditutup"],
  ["berhenti", "Berhenti atau tidak lolos"],
];

export type VarianDaftar = "berkas" | "pelaksanaan" | "presensi";

const TEKS: Record<VarianDaftar, { judul: string; deskripsi: string; kosong: string; deskripsiKosong: string }> = {
  berkas: {
    judul: "Cari berkas mahasiswa",
    deskripsi: "Semua berkas yang boleh Anda lihat, urut nama.",
    kosong: "Belum ada berkas pada tahap ini",
    deskripsiKosong: "Berkas muncul setelah mahasiswa memulai pendaftaran. Tugas yang menunggu Anda ada di Inbox.",
  },
  pelaksanaan: {
    judul: "Pantau logbook dan kehadiran",
    deskripsi: "Mahasiswa yang sedang menjalani pelaksanaan. Persetujuan tetap di Mentor Mitra lalu Dosen Pembimbing.",
    kosong: "Belum ada mahasiswa yang sedang pelaksanaan",
    deskripsiKosong: "Mahasiswa muncul di sini setelah Gate Placement ditetapkan dan pelaksanaannya dimulai.",
  },
  presensi: {
    judul: "Cek kehadiran tiap mahasiswa",
    deskripsi: "Hari hadir tervalidasi dibagi hari kerja menurut Learning Agreement, sampai kemarin.",
    kosong: "Belum ada mahasiswa yang absen",
    deskripsiKosong: "Mahasiswa muncul di sini setelah Gate Placement ditetapkan dan pelaksanaannya dimulai.",
  },
};

function Kehadiran({ b }: { b: BarisBerkas }) {
  const p = b.pelaksanaan;
  if (!p || p.persen_hadir == null) return <span className="text-sm text-text-muted">Belum ada data</span>;
  return (
    <span>
      <span className="font-semibold text-text">{formatDesimal(p.persen_hadir, 1)}%</span>{" "}
      <span className="block text-sm text-text-muted">
        {p.hari_hadir} dari {p.hari_wajib} hari
      </span>
    </span>
  );
}

function Mahasiswa({ b, denganStatus }: { b: BarisBerkas; denganStatus: boolean }) {
  return (
    <div>
      <p className="font-semibold text-text">{b.mahasiswa}</p>
      <p className="text-sm text-text-muted">
        {b.nim} · {b.prodi}
      </p>
      {!denganStatus && b.mitra && <p className="text-sm text-text-muted">{b.mitra}</p>}
      {denganStatus && <StatusBadge status={b.status} label={b.status_label} className="mt-1.5 md:hidden" />}
    </div>
  );
}

function kolomUntuk(varian: VarianDaftar): Kolom<BarisBerkas>[] {
  const mahasiswa: Kolom<BarisBerkas> = { id: "mahasiswa", judul: "Mahasiswa", render: (b) => <Mahasiswa b={b} denganStatus={varian === "berkas"} /> };
  const kehadiran: Kolom<BarisBerkas> = { id: "kehadiran", judul: "Kehadiran", render: (b) => <Kehadiran b={b} /> };
  const dari = { path: `/modul/${varian}`, label: `Kembali ke ${varian === "berkas" ? "Berkas" : varian === "presensi" ? "Presensi" : "Pelaksanaan"}` };
  const buka = (teks: string, tujuan: (b: BarisBerkas) => string): Kolom<BarisBerkas> => ({
    id: "buka",
    judul: "Aksi",
    kanan: true,
    render: (b) =>
      varian === "berkas" || b.boleh_buka_pelaksanaan ? (
        <Link to={tujuan(b)} state={{ dari }} aria-label={`${teks} ${b.mahasiswa}`} className={kelasButton("outline")}>
          Buka
        </Link>
      ) : (
        <span className="text-sm text-text-muted">Ringkasan saja</span>
      ),
  });

  if (varian === "berkas") {
    return [
      mahasiswa,
      { id: "status", judul: "Status", sembunyikanDiHp: true, render: (b) => <StatusBadge status={b.status} label={b.status_label} /> },
      {
        id: "pembimbing",
        judul: "Mitra dan pembimbing",
        sembunyikanDiHp: true,
        render: (b) => (
          <div className="text-sm">
            <p className="text-text">{b.mitra ?? "Belum ditempatkan"}</p>
            <p className="text-text-muted">{b.pembimbing ?? "Belum ada pembimbing"}</p>
          </div>
        ),
      },
      buka("Buka berkas", (b) => `/modul/berkas/${b.id}`),
    ];
  }
  if (varian === "presensi") {
    return [
      mahasiswa,
      kehadiran,
      { id: "menunggu", judul: "Menunggu Mentor", sembunyikanDiHp: true, render: (b) => b.pelaksanaan?.presensi_menunggu ?? 0 },
      buka("Buka kehadiran", (b) => `/modul/pelaksanaan/kehadiran/${b.id}`),
    ];
  }
  return [
    mahasiswa,
    {
      id: "logbook",
      judul: "Logbook",
      sembunyikanDiHp: true,
      render: (b) => (
        <ul className="text-sm text-text-muted">
          <li>{b.pelaksanaan?.logbook_menunggu_mentor ?? 0} menunggu Mentor</li>
          <li>{b.pelaksanaan?.logbook_menunggu_dosen ?? 0} menunggu Dosen</li>
          <li>{b.pelaksanaan?.logbook_divalidasi ?? 0} divalidasi</li>
        </ul>
      ),
    },
    kehadiran,
    buka("Buka logbook", (b) => `/modul/pelaksanaan/berkas/${b.id}`),
  ];
}

/** Daftar berkas menurut cakupan peran. Hanya membaca: tidak ada aksi yang mengubah status dari sini. */
export function DaftarBerkas({ varian }: { varian: VarianDaftar }) {
  const [halaman, setHalaman] = useState(1);
  const [cari, setCari] = useState("");
  const [pilihan, setPilihan] = useState<KelompokBerkas | "">("");
  const kelompok = varian === "berkas" ? pilihan || undefined : "pelaksanaan";
  const q = useDaftarBerkas({ halaman, ukuran: UKURAN, cari, kelompok });
  const ubahCari = useCallback((n: string) => {
    setCari(n);
    setHalaman(1);
  }, []);
  const teks = TEKS[varian];

  return (
    <Card aria-labelledby="judul-daftar-berkas">
      <CardHeader id="judul-daftar-berkas" judul={teks.judul} deskripsi={teks.deskripsi} />
      {varian === "berkas" && (
        <CardBody className="pb-0">
          <div className="w-full sm:w-80">
            <FormField label="Tahap">
              {(p) => (
                <Select
                  {...p}
                  value={pilihan}
                  onChange={(e) => {
                    setPilihan(e.target.value as KelompokBerkas | "");
                    setHalaman(1);
                  }}
                >
                  <option value="">Semua tahap</option>
                  {KELOMPOK.map(([nilai, label]) => (
                    <option key={nilai} value={nilai}>
                      {label}
                    </option>
                  ))}
                </Select>
              )}
            </FormField>
          </div>
        </CardBody>
      )}
      {q.isError ? (
        <div role="alert" className="px-4 py-6 text-sm sm:px-6">
          <p className="font-semibold text-danger">{pesanGalat(q.error)}</p>
          <Button varian="outline" className="mt-3" onClick={() => void q.refetch()}>
            Coba lagi
          </Button>
        </div>
      ) : (
        <Tabel
          keterangan={teks.judul}
          kolom={kolomUntuk(varian)}
          data={q.data?.berkas ?? []}
          kunci={(b) => b.id}
          memuat={q.isPending || q.isPlaceholderData}
          cari={{ nilai: cari, onUbah: ubahCari, placeholder: "Cari nama, NIM, prodi, atau mitra" }}
          halaman={{ nomor: halaman, ukuran: UKURAN, total: q.data?.total ?? 0, onUbah: setHalaman }}
          kosong={
            <EmptyState
              ikon={FolderSearch}
              judul={teks.kosong}
              deskripsi={teks.deskripsiKosong}
              aksi={
                pilihan ? (
                  <Button varian="outline" onClick={() => setPilihan("")}>
                    Tampilkan semua tahap
                  </Button>
                ) : (
                  <Link to="/" className={kelasButton("outline")}>
                    Buka Inbox di Beranda
                  </Link>
                )
              }
            />
          }
        />
      )}
    </Card>
  );
}
