// Klien kecil untuk skrip seed dev: masuk lewat login pengembangan (cookie sesi + token CSRF) dan memanggil API.
// Hanya untuk pengembangan lokal (backend harus berjalan dengan APP_ENV=development).

export const API = process.env.API ?? "http://127.0.0.1:8080";
export const PDF = Buffer.from("%PDF-1.7\n1 0 obj << >> endobj\n%%EOF\n");

export const AKUN = {
  staf: "staf.biro@contoh.upitra.test",
  kepala: "kepala.biro@contoh.upitra.test",
  kaprodiTI: "kaprodi@contoh.upitra.test",
  dekan: "dekan@contoh.upitra.test",
  wr: "wr@contoh.upitra.test",
  rektor: "rektor@contoh.upitra.test",
  pic: "pic@mitra-a.contoh.test",
};
export const mhs = (n) => `mhs${n}@contoh.upitra.test`;

const jeda = (ms) => new Promise((r) => setTimeout(r, ms));
const sesi = new Map();

export async function masuk(email) {
  if (sesi.has(email)) return sesi.get(email);
  for (let i = 0; i < 5; i++) {
    const r = await fetch(`${API}/api/auth/dev/masuk`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email }),
    });
    if (r.status === 429) { await jeda(15000); continue; }
    if (!r.ok) throw new Error(`Masuk ${email} gagal (${r.status}): ${await r.text()}`);
    const kuki = r.headers.getSetCookie().map((c) => c.split(";")[0]);
    const csrf = kuki.find((c) => c.startsWith("csrf="))?.slice(5) ?? "";
    const s = { kuki: kuki.join("; "), csrf };
    sesi.set(email, s);
    return s;
  }
  throw new Error(`Masuk ${email} dibatasi laju terus-menerus`);
}

export async function panggil(email, metode, path, { json, bytes } = {}) {
  const s = await masuk(email);
  const headers = { cookie: s.kuki, "x-csrf-token": s.csrf };
  let body;
  if (json !== undefined) { headers["content-type"] = "application/json"; body = JSON.stringify(json); }
  if (bytes) { headers["content-type"] = "application/octet-stream"; body = bytes; }
  let r;
  for (let i = 0; i < 6; i++) {
    r = await fetch(`${API}${path}`, { method: metode, headers, body });
    if (r.status !== 429) break;
    await jeda(15000); // pembatas laju per menit: tunggu lalu ulangi
  }
  const teks = await r.text();
  let data; try { data = teks ? JSON.parse(teks) : null; } catch { data = teks; }
  return { status: r.status, data };
}

export async function pastikan(res, konteks) {
  if (res.status >= 400) throw new Error(`${konteks}: ${res.status} ${JSON.stringify(res.data)}`);
  return res.data;
}

/** Aksi berkas lewat satu pintu: POST /api/berkas/{id}/aksi. */
export async function aksi(email, berkasId, nama, alasan) {
  await pastikan(await panggil(email, "POST", `/api/berkas/${berkasId}/aksi`, { json: alasan ? { aksi: nama, alasan } : { aksi: nama } }), `aksi ${nama}`);
}
