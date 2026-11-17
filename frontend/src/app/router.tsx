import { createBrowserRouter } from "react-router-dom";
import { HalamanMasuk } from "../features/auth/HalamanMasuk";
import { HalamanBeranda } from "../features/beranda/HalamanBeranda";
import { HalamanKesehatan } from "../features/kesehatan/HalamanKesehatan";
import { HalamanModul } from "../features/modul/HalamanModul";
import { Layout } from "./Layout";

export const router = createBrowserRouter([
  { path: "/masuk", element: <HalamanMasuk /> },
  { path: "/kesehatan", element: <HalamanKesehatan /> },
  {
    element: <Layout />,
    children: [
      { path: "/", element: <HalamanBeranda /> },
      { path: "/modul/:kode", element: <HalamanModul /> },
    ],
  },
]);
