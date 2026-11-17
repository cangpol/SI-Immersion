import { createBrowserRouter } from "react-router-dom";
import { HalamanKesehatan } from "../features/kesehatan/HalamanKesehatan";

export const router = createBrowserRouter([{ path: "/", element: <HalamanKesehatan /> }]);
