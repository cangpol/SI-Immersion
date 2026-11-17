import { createBrowserRouter } from "react-router-dom";
import { HalamanBerkasSaya, HalamanDetailBerkas } from "../features/berkas/HalamanBerkas";
import { HalamanMasuk } from "../features/auth/HalamanMasuk";
import { HalamanBeranda } from "../features/beranda/HalamanBeranda";
import { HalamanKesehatan } from "../features/kesehatan/HalamanKesehatan";
import { HalamanMatching } from "../features/matching/HalamanMatching";
import { HalamanModul } from "../features/modul/HalamanModul";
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
      { path: "/modul/:kode", element: <HalamanModul /> },
    ],
  },
]);
