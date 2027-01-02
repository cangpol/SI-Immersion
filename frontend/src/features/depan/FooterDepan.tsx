import { ArrowRight, ArrowUp, Handshake, Mail, ShieldCheck } from "lucide-react";
import { Link } from "react-router-dom";
import { kelasButton } from "../../components/ui/Button";

const JELAJAHI = [
  { href: "#skema", label: "Empat skema" },
  { href: "#alur", label: "Alur dan gate" },
  { href: "#manfaat", label: "Manfaat" },
  { href: "#syarat", label: "Persyaratan" },
];

const BANTUAN = [
  { href: "#mitra", label: "Bergabung sebagai mitra" },
  { href: "#faq", label: "Tanya jawab" },
];

const KELAS_TAUTAN =
  "inline-flex min-h-11 items-center gap-2 rounded-md text-[15px] text-text-muted transition-colors hover:text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary";

function Kolom({ judul, id, children }: { judul: string; id: string; children: React.ReactNode }) {
  return (
    <nav aria-labelledby={id}>
      <h2 id={id} className="text-sm font-bold uppercase tracking-wide text-navy">
        {judul}
      </h2>
      <ul className="mt-2 flex flex-col">{children}</ul>
    </nav>
  );
}

/**
 * Footer halaman depan publik. Latar terang (biru hanya untuk aksi): strip aksen tipis, satu kartu ajakan dengan satu
 * tombol primary, empat kolom, dan bilah bawah. Hanya informasi umum; tidak ada data pribadi atau angka karangan.
 */
export function FooterDepan() {
  return (
    <footer aria-label="Informasi situs" className="relative bg-surface">
      <div aria-hidden="true" className="h-1 w-full bg-gradient-to-r from-navy via-primary via-60% to-aksen" />

      <div className="mx-auto max-w-6xl px-4 pb-8 pt-12">
        {/* Kartu ajakan: satu tombol primary */}
        <section aria-labelledby="judul-ajakan" className="-mt-2 flex flex-col gap-4 rounded-kartu border border-border bg-card p-5 shadow-kartu sm:flex-row sm:items-center sm:justify-between sm:p-6">
          <div className="flex items-start gap-3">
            <span className="flex size-11 shrink-0 items-center justify-center rounded-lg bg-surface text-primary">
              <ShieldCheck className="size-6" aria-hidden="true" />
            </span>
            <div>
              <h2 id="judul-ajakan" className="font-judul text-lg font-extrabold text-navy">
                Siap memulai perjalanan IMMERSION Anda?
              </h2>
              <p className="mt-0.5 text-sm text-text-muted">Masuk dengan akun SSO kampus atau akun mitra untuk melihat periode yang dibuka dan mendaftar.</p>
            </div>
          </div>
          <Link to="/login" className={kelasButton("primary", "w-full shrink-0 sm:w-auto")}>
            Masuk ke portal
            <ArrowRight className="size-4" aria-hidden="true" />
          </Link>
        </section>

        {/* Kolom */}
        <div className="mt-10 grid gap-8 sm:grid-cols-2 lg:grid-cols-[1.6fr_1fr_1fr_1.2fr]">
          <div className="sm:col-span-2 lg:col-span-1">
            <div className="flex items-center gap-3">
              <span className="flex size-12 items-center justify-center rounded-xl border border-border bg-card shadow-kartu">
                <img src="/logo.png" alt="" aria-hidden="true" width={36} height={36} className="size-9" />
              </span>
              <p className="leading-tight">
                <span className="teks-gradasi block font-judul text-xl font-extrabold tracking-wide">IMMERSION</span>
                <span className="block text-sm text-text-muted">Universitas Pignatelli Triputra</span>
              </p>
            </div>
            <p className="mt-4 max-w-sm text-[15px] text-text-muted">
              Program magang satu tahun yang menghubungkan mahasiswa dengan industri, lembaga riset, desa binaan, dan inkubator, dengan seluruh prosesnya di satu portal.
            </p>
          </div>

          <Kolom judul="Jelajahi" id="footer-jelajahi">
            {JELAJAHI.map((n) => (
              <li key={n.href}>
                <a href={n.href} className={KELAS_TAUTAN}>
                  {n.label}
                </a>
              </li>
            ))}
          </Kolom>

          <Kolom judul="Bantuan" id="footer-bantuan">
            {BANTUAN.map((n) => (
              <li key={n.href}>
                <a href={n.href} className={KELAS_TAUTAN}>
                  {n.label}
                </a>
              </li>
            ))}
            <li>
              <Link to="/login" className={KELAS_TAUTAN}>
                Masuk ke portal
              </Link>
            </li>
          </Kolom>

          <section aria-labelledby="footer-kontak">
            <h2 id="footer-kontak" className="text-sm font-bold uppercase tracking-wide text-navy">
              Hubungi kami
            </h2>
            <ul className="mt-2 flex flex-col">
              <li>
                <a href="mailto:info@upitra.ac.id" className={KELAS_TAUTAN}>
                  <Mail className="size-4 shrink-0 text-primary" aria-hidden="true" />
                  info@upitra.ac.id
                </a>
              </li>
              <li>
                <a href="mailto:info@upitra.ac.id?subject=Kerja%20sama%20mitra%20Immersion" className={KELAS_TAUTAN}>
                  <Handshake className="size-4 shrink-0 text-primary" aria-hidden="true" />
                  Kerja sama mitra
                </a>
              </li>
            </ul>
            <p className="mt-2 text-sm text-text-muted">Biro Immersion, Universitas Pignatelli Triputra</p>
          </section>
        </div>

        {/* Bilah bawah */}
        <div className="mt-10 flex flex-col gap-3 border-t border-border pt-5 sm:flex-row sm:items-center sm:justify-between">
          <p className="text-sm text-text-muted">© Universitas Pignatelli Triputra. Semua hak dilindungi.</p>
          <a href="#konten" className={KELAS_TAUTAN + " w-fit font-semibold text-navy"}>
            <ArrowUp className="size-4" aria-hidden="true" />
            Kembali ke atas
          </a>
        </div>
      </div>
    </footer>
  );
}
