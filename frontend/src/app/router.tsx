import { createBrowserRouter, Navigate, useLocation } from "react-router-dom";
import { HalamanBerkasSaya, HalamanDetailBerkas } from "../features/berkas/HalamanBerkas";
import { HalamanLaporan } from "../features/laporan/HalamanLaporan";
import { HalamanPembimbing } from "../features/berkas/HalamanPembimbing";
import { HalamanGantiSandi } from "../features/auth/HalamanGantiSandi";
import { HalamanLupaSandi } from "../features/auth/HalamanLupaSandi";
import { HalamanMasuk } from "../features/auth/HalamanMasuk";
import { HalamanBeranda } from "../features/beranda/HalamanBeranda";
import { HalamanGate } from "../features/gate/HalamanGate";
import { HalamanPaketGate } from "../features/gate/HalamanPaketGate";
import { HalamanKesehatan } from "../features/kesehatan/HalamanKesehatan";
import { HalamanBursa } from "../features/matching/HalamanBursa";
import { HalamanMatching } from "../features/matching/HalamanMatching";
import { HalamanModul } from "../features/modul/HalamanModul";
import { HalamanLogbookMinggu } from "../features/pelaksanaan/HalamanLogbookMinggu";
import { HalamanPelaksanaan } from "../features/pelaksanaan/HalamanPelaksanaan";
import { HalamanPantauBerkas } from "../features/pelaksanaan/HalamanPantauBerkas";
import { TinjauLaporan } from "../features/pelaksanaan/TinjauLaporan";
import { HalamanKodeAbsen } from "../features/presensi/HalamanKodeAbsen";
import { HalamanKehadiran } from "../features/presensi/HalamanKehadiran";
import { HalamanPresensi } from "../features/presensi/HalamanPresensi";
import { TinjauLogbook } from "../features/pelaksanaan/TinjauLogbook";
import { HalamanDetailMitra } from "../features/mitra/HalamanDetailMitra";
import { HalamanDetailLowongan } from "../features/mitra/HalamanDetailLowongan";
import { HalamanLowongan } from "../features/mitra/HalamanLowongan";
import { HalamanMitra } from "../features/mitra/HalamanMitra";
import { HalamanTimMentor } from "../features/mitra/HalamanTimMentor";
import { HalamanDetailPengguna } from "../features/pengguna/HalamanDetailPengguna";
import { HalamanImporPengguna } from "../features/pengguna/HalamanImporPengguna";
import { HalamanPengguna } from "../features/pengguna/HalamanPengguna";
import { HalamanSinkronSiakad } from "../features/siakad/HalamanSinkronSiakad";
import { HalamanAturan } from "../features/program/HalamanAturan";
import { HalamanProgram } from "../features/program/HalamanProgram";
import { HalamanAsesmen } from "../features/asesmen/HalamanAsesmen";
import { HalamanKeuangan } from "../features/keuangan/HalamanKeuangan";
import { HalamanOutcome } from "../features/outcome/HalamanOutcome";
import { HalamanDetailKoreksi } from "../features/asesmen/HalamanDetailKoreksi";
import { HalamanKoreksi } from "../features/asesmen/HalamanKoreksi";
import { HalamanNilaiBerkas } from "../features/asesmen/HalamanNilaiBerkas";
import { HalamanRekognisi } from "../features/asesmen/HalamanRekognisi";
import { HalamanAmbang } from "../features/monitoring/HalamanAmbang";
import { HalamanDetailKasus } from "../features/monitoring/HalamanDetailKasus";
import { HalamanDetailKunjungan } from "../features/monitoring/HalamanDetailKunjungan";
import { HalamanKasus } from "../features/monitoring/HalamanKasus";
import { HalamanKunjungan } from "../features/monitoring/HalamanKunjungan";
import { HalamanPengaturan } from "../features/monitoring/HalamanPengaturan";
import { HalamanPeringatan } from "../features/monitoring/HalamanPeringatan";
import { HalamanProgressReport } from "../features/monitoring/HalamanProgressReport";
import { Layout } from "./Layout";

function AlihkanKeLogin() {
  const { search } = useLocation();
  return <Navigate to={`/login${search}`} replace />;
}

export const router = createBrowserRouter([
  { path: "/login", element: <HalamanMasuk /> },
  { path: "/lupa-sandi", element: <HalamanLupaSandi /> },
  { path: "/ganti-sandi", element: <HalamanGantiSandi /> },
  // Alamat lama (dan tujuan pengalihan galat SSO dari server) tetap berfungsi, termasuk parameter ?galat=.
  { path: "/masuk", element: <AlihkanKeLogin /> },
  { path: "/kesehatan", element: <HalamanKesehatan /> },
  {
    element: <Layout />,
    children: [
      { path: "/", element: <HalamanBeranda /> },
      { path: "/modul/berkas", element: <HalamanBerkasSaya /> },
      { path: "/modul/berkas/pembimbing", element: <HalamanPembimbing /> },
      { path: "/modul/berkas/:id", element: <HalamanDetailBerkas /> },
      { path: "/modul/program", element: <HalamanProgram /> },
      { path: "/modul/program/aturan/:id", element: <HalamanAturan /> },
      { path: "/modul/mitra", element: <HalamanMitra /> },
      { path: "/modul/mitra/lowongan", element: <HalamanLowongan /> },
      { path: "/modul/mitra/tim-mentor", element: <HalamanTimMentor /> },
      { path: "/modul/mitra/lowongan/:id", element: <HalamanDetailLowongan /> },
      { path: "/modul/mitra/:id", element: <HalamanDetailMitra /> },
      { path: "/modul/pengguna", element: <HalamanPengguna /> },
      { path: "/modul/pengguna/impor", element: <HalamanImporPengguna /> },
      { path: "/modul/pengguna/:id", element: <HalamanDetailPengguna /> },
      { path: "/modul/siakad", element: <HalamanSinkronSiakad /> },
      { path: "/modul/lowongan", element: <HalamanBursa /> },
      { path: "/modul/matching", element: <HalamanMatching /> },
      { path: "/modul/gate", element: <HalamanGate /> },
      { path: "/modul/gate/paket/:id", element: <HalamanPaketGate /> },
      { path: "/modul/pelaksanaan", element: <HalamanPelaksanaan /> },
      { path: "/modul/pelaksanaan/berkas/:berkasId", element: <HalamanPantauBerkas /> },
      { path: "/modul/pelaksanaan/logbook/:minggu", element: <HalamanLogbookMinggu /> },
      { path: "/modul/pelaksanaan/tinjau/logbook/:berkasId/:minggu", element: <TinjauLogbook /> },
      { path: "/modul/pelaksanaan/tinjau/laporan/:berkasId/:laporanId", element: <TinjauLaporan /> },
      { path: "/modul/pelaksanaan/kehadiran/:berkasId", element: <HalamanKehadiran /> },
      { path: "/modul/presensi/kode", element: <HalamanKodeAbsen /> },
      { path: "/modul/presensi", element: <HalamanPresensi /> },
      { path: "/modul/laporan", element: <HalamanLaporan /> },
      { path: "/modul/keuangan", element: <HalamanKeuangan /> },
      { path: "/modul/outcome", element: <HalamanOutcome /> },
      { path: "/modul/asesmen", element: <HalamanAsesmen /> },
      { path: "/modul/asesmen/berkas/:id", element: <HalamanNilaiBerkas /> },
      { path: "/modul/asesmen/rekognisi", element: <HalamanRekognisi /> },
      { path: "/modul/asesmen/koreksi", element: <HalamanKoreksi /> },
      { path: "/modul/asesmen/koreksi/:id", element: <HalamanDetailKoreksi /> },
      { path: "/modul/monitoring", element: <HalamanKasus /> },
      { path: "/modul/monitoring/kasus/:id", element: <HalamanDetailKasus /> },
      { path: "/modul/monitoring/kunjungan", element: <HalamanKunjungan /> },
      { path: "/modul/monitoring/kunjungan/:id", element: <HalamanDetailKunjungan /> },
      { path: "/modul/monitoring/peringatan", element: <HalamanPeringatan /> },
      { path: "/modul/monitoring/pengaturan", element: <HalamanAmbang /> },
      { path: "/modul/monitoring/progress-report/:berkasId", element: <HalamanProgressReport /> },
      { path: "/pengaturan", element: <HalamanPengaturan /> },
      { path: "/modul/:kode", element: <HalamanModul /> },
    ],
  },
]);
