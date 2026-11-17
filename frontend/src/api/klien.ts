import createClient, { type Middleware } from "openapi-fetch";
import type { paths } from "./schema";

function cookie(nama: string): string | null {
  const cocok = document.cookie.split("; ").find((c) => c.startsWith(`${nama}=`));
  return cocok ? decodeURIComponent(cocok.slice(nama.length + 1)) : null;
}

// Token CSRF double-submit: cookie `csrf` (terbaca) dikirim ulang sebagai header pada request yang mengubah data.
const sertakanCsrf: Middleware = {
  onRequest({ request }) {
    if (!["GET", "HEAD", "OPTIONS"].includes(request.method)) {
      const token = cookie("csrf");
      if (token) request.headers.set("X-CSRF-Token", token);
    }
    return request;
  },
};

// Klien dibangkitkan dari OpenAPI backend (npm run gen:api); jangan menulis tipe manual.
export const klien = createClient<paths>({
  baseUrl: window.location.origin,
  fetch: (permintaan) => fetch(permintaan),
});
klien.use(sertakanCsrf);
