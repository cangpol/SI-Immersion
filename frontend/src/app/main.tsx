import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RouterProvider } from "react-router-dom";
import "../styles/index.css";
import { bersihkanDrafKedaluwarsa } from "../features/pelaksanaan/drafLokal";
import { Providers } from "./providers";
import { router } from "./router";

// Draf logbook yang lebih dari 7 hari tidak ditinggalkan di perangkat, juga bila minggunya tidak dibuka lagi.
bersihkanDrafKedaluwarsa();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Providers>
      <RouterProvider router={router} />
    </Providers>
  </StrictMode>,
);
