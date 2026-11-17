import createClient from "openapi-fetch";
import type { paths } from "./schema";

// Klien dibangkitkan dari OpenAPI backend (npm run gen:api); jangan menulis tipe manual.
export const klien = createClient<paths>({
  baseUrl: window.location.origin,
  fetch: (permintaan) => fetch(permintaan),
});
