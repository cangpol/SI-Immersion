import { createBrowserRouter } from "react-router-dom";
import { HalamanBerkasSaya, HalamanDetailBerkas } from "../features/berkas/HalamanBerkas";
import { HalamanMasuk } from "../features/auth/HalamanMasuk";
import { HalamanBeranda } from "../features/beranda/HalamanBeranda";
import { HalamanGate } from "../features/gate/HalamanGate";
import { HalamanPaketGate } from "../features/gate/HalamanPaketGate";
import { HalamanKesehatan } from "../features/kesehatan/HalamanKesehatan";
import { HalamanMatching } from "../features/matching/HalamanMatching";
import { HalamanModul } from "../features/modul/HalamanModul";
import { HalamanLogbookMinggu } from "../features/pelaksanaan/HalamanLogbookMinggu";
import { HalamanPelaksanaan } from "../features/pelaksanaan/HalamanPelaksanaan";
import { TinjauLaporan } from "../features/pelaksanaan/TinjauLaporan";
import { HalamanKehadiran } from "../features/presensi/HalamanKehadiran";
import { TinjauLogbook } from "../features/pelaksanaan/TinjauLogbook";
import { HalamanDetailMitra } from "../features/mitra/HalamanDetailMitra";
import { HalamanDetailLowongan } from "../features/mitra/HalamanDetailLowongan";
import { HalamanLowongan } from "../features/mitra/HalamanLowongan";
import { HalamanMitra } from "../features/mitra/HalamanMitra";
import { HalamanAturan } from "../features/program/HalamanAturan";
import { HalamanProgram } from "../features/program/HalamanProgram";
import { Layout } from "./Layout";

export const router = createBrowserRouter([
  { path: "/masuk", element: <HalamanMasuk /> },
  { path: "/kesehatan", element: <HalamanKesehatan /> },
  {
    element: <Layout />,
    children: [
      { path: "/", element: <HalamanBeranda /> },
      { path: "/modul/berkas", element: <HalamanBerkasSaya /> },
      { path: "/modul/berkas/:id", element: <HalamanDetailBerkas /> },
      { path: "/modul/program", element: <HalamanProgram /> },
      { path: "/modul/program/aturan/:id", element: <HalamanAturan /> },
      { path: "/modul/mitra", element: <HalamanMitra /> },
      { path: "/modul/mitra/lowongan", element: <HalamanLowongan /> },
      { path: "/modul/mitra/lowongan/:id", element: <HalamanDetailLowongan /> },
      { path: "/modul/mitra/:id", element: <HalamanDetailMitra /> },
      { path: "/modul/matching", element: <HalamanMatching /> },
      { path: "/modul/gate", element: <HalamanGate /> },
      { path: "/modul/gate/paket/:id", element: <HalamanPaketGate /> },
      { path: "/modul/pelaksanaan", element: <HalamanPelaksanaan /> },
      { path: "/modul/pelaksanaan/logbook/:minggu", element: <HalamanLogbookMinggu /> },
      { path: "/modul/pelaksanaan/tinjau/logbook/:berkasId/:minggu", element: <TinjauLogbook /> },
      { path: "/modul/pelaksanaan/tinjau/laporan/:berkasId/:laporanId", element: <TinjauLaporan /> },
      { path: "/modul/pelaksanaan/kehadiran/:berkasId", element: <HalamanKehadiran /> },
      { path: "/modul/:kode", element: <HalamanModul /> },
    ],
  },
]);
