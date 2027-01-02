import { ArrowRight, Briefcase, Building2, ChevronDown, FlaskConical, GraduationCap, Handshake, Lightbulb, Mail, ShieldCheck, Sprout, Users } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Link } from "react-router-dom";
import { kelasButton } from "../../components/ui/Button";
import { TAHAP } from "../../components/ui/Stepper";
import { cn } from "../../lib/cn";
import { FooterDepan } from "./FooterDepan";

/**
 * Halaman depan publik (belum masuk). Hanya konten informasi dari spesifikasi; tidak memanggil API dan tidak memuat
 * data pribadi, angka peserta, nama mitra, atau berita karangan. Syarat angka (IPK, SKS) sengaja tidak ditulis di sini
 * karena nilainya diatur per periode dan dibaca server.
 */

const SKEMA: { nama: string; ikon: LucideIcon; ringkas: string; tempat: string }[] = [
  { nama: "Internship/Co-op", ikon: Briefcase, ringkas: "Bekerja penuh di perusahaan atau instansi dengan mentor industri dan target kerja yang jelas.", tempat: "Perusahaan dan instansi mitra" },
  { nama: "Research & Outreach", ikon: FlaskConical, ringkas: "Terlibat dalam proyek riset atau pengabdian bersama dosen pembimbing dan mitra riset atau desa binaan.", tempat: "Lembaga riset dan desa binaan" },
  { nama: "Entrepreneurship", ikon: Lightbulb, ringkas: "Membangun dan memvalidasi usaha dengan pendampingan inkubator, dari model bisnis sampai pasar.", tempat: "Inkubator dan usaha sendiri" },
  { nama: "Learning Experience", ikon: Sprout, ringkas: "Mengikuti program belajar terstruktur di mitra untuk memperdalam kompetensi sesuai prodi.", tempat: "Program belajar mitra" },
];

const GATE: Record<number, string> = {
  2: "Gate Program Readiness",
  3: "Gate Eligibility",
  4: "Gate Placement",
  6: "Gate Completion",
};

const MANFAAT: { judul: string; ikon: LucideIcon; butir: string[] }[] = [
  { judul: "Untuk mahasiswa", ikon: GraduationCap, butir: ["Pengalaman kerja nyata selama satu tahun, diakui 40 SKS.", "Logbook, presensi, dan laporan dari HP.", "Nilai dan rekognisi tercatat langsung ke SIAKAD."] },
  { judul: "Untuk program studi", ikon: Users, butir: ["Capaian pembelajaran lulusan dipetakan ke penempatan.", "Dosen pembimbing memvalidasi logbook dan laporan.", "Data akreditasi tersusun dari kegiatan nyata."] },
  { judul: "Untuk mitra industri", ikon: Building2, butir: ["Shortlist kandidat tanpa data akademik yang tidak perlu.", "Mentor mengonfirmasi kegiatan mahasiswa secara berkala.", "Kerja sama tercatat lewat PKS yang jelas masa berlakunya."] },
];

const SYARAT = [
  "Mahasiswa aktif di SIAKAD Universitas Pignatelli Triputra.",
  "SKS lulus memenuhi minimum yang ditetapkan untuk periode berjalan.",
  "Memenuhi syarat skema yang dipilih (misalnya IPK dan semester).",
  "Melengkapi dokumen wajib skema, misalnya CV dan portofolio.",
];

const FAQ: { tanya: string; jawab: string }[] = [
  { tanya: "Berapa lama program Immersion?", jawab: "Satu tahun, terdiri atas dua semester, dengan bobot 40 SKS yang direkognisi setelah penilaian dan administrasi selesai." },
  { tanya: "Apakah data akademik saya perlu diisi manual?", jawab: "Tidak. IPK, SKS, dan status aktif dibaca dari SIAKAD dan tidak bisa diubah di portal, sehingga Anda hanya mengisi minat, motivasi, dan dokumen." },
  { tanya: "Siapa yang menentukan penempatan saya?", jawab: "Anda memilih preferensi, Biro Immersion menyusun shortlist, mitra memutuskan kandidat, lalu penempatan ditetapkan dan dituangkan dalam Learning Agreement tiga pihak. Preferensi bukan jaminan penempatan." },
  { tanya: "Bagaimana logbook dan presensi bekerja?", jawab: "Logbook diisi mingguan dan dikonfirmasi Mentor Mitra, lalu divalidasi Dosen Pembimbing. Presensi memakai foto dan lokasi yang diambil hanya saat Anda menekan tombol absen." },
  { tanya: "Bagaimana mitra bergabung?", jawab: "Hubungi Biro Kerja Sama untuk verifikasi mitra dan penandatanganan PKS. Setelah itu mitra mendapat akun untuk mengelola lowongan dan menilai peserta." },
  { tanya: "Saya lupa cara masuk. Ke mana harus bertanya?", jawab: "Mahasiswa, dosen, dan staf masuk dengan akun SSO kampus. Mitra masuk dengan akun dari undangan. Bila bermasalah, hubungi Biro IT atau Biro Immersion." },
];

const NAVIGASI = [
  { href: "#skema", label: "Skema" },
  { href: "#alur", label: "Alur" },
  { href: "#manfaat", label: "Manfaat" },
  { href: "#syarat", label: "Syarat" },
  { href: "#mitra", label: "Mitra" },
  { href: "#faq", label: "Tanya jawab" },
];

function Judul({ id, kecil, judul, deskripsi }: { id: string; kecil: string; judul: string; deskripsi?: string }) {
  return (
    <div className="mx-auto mb-8 max-w-2xl text-center">
      <p className="text-sm font-bold uppercase tracking-wide text-primary">{kecil}</p>
      <h2 id={id} className="mt-1 font-judul text-2xl font-extrabold text-navy sm:text-3xl">
        {judul}
      </h2>
      <span aria-hidden="true" className="mx-auto mt-3 block h-1 w-12 rounded-full bg-aksen" />
      {deskripsi && <p className="mt-3 text-text-muted">{deskripsi}</p>}
    </div>
  );
}

function Seksi({ id, judulId, latar, children }: { id: string; judulId: string; latar?: "surface"; children: React.ReactNode }) {
  return (
    <section id={id} aria-labelledby={judulId} className={cn("scroll-mt-20 px-4 py-14 sm:py-16", latar === "surface" && "bg-surface")}>
      <div className="mx-auto max-w-6xl">{children}</div>
    </section>
  );
}

export function HalamanDepan() {
  return (
    <div className="min-h-screen bg-card text-text">
      <a href="#konten" className="sr-only focus:not-sr-only focus:fixed focus:left-2 focus:top-2 focus:z-[70] focus:rounded-lg focus:bg-card focus:px-4 focus:py-2 focus:font-semibold focus:text-primary">
        Lewati ke konten utama
      </a>

      <header className="sticky top-0 z-40 border-b border-border bg-card/95 backdrop-blur">
        <div className="mx-auto flex max-w-6xl items-center gap-4 px-4 py-2.5">
          <Link to="/" className="flex min-h-11 items-center gap-3" aria-label="IMMERSION Universitas Pignatelli Triputra, beranda">
            <img src="/logo.png" alt="" aria-hidden="true" width={36} height={36} className="size-9" />
            <span className="leading-tight">
              <span className="teks-gradasi block font-judul text-lg font-extrabold tracking-wide">IMMERSION</span>
              <span className="block text-xs text-text-muted">Universitas Pignatelli Triputra</span>
            </span>
          </Link>
          <nav aria-label="Bagian halaman" className="ml-auto hidden items-center gap-1 lg:flex">
            {NAVIGASI.map((n) => (
              <a key={n.href} href={n.href} className="flex min-h-11 items-center rounded-lg px-3 text-[15px] font-medium text-text-muted hover:bg-surface hover:text-navy">
                {n.label}
              </a>
            ))}
          </nav>
          <Link to="/login" className={kelasButton("primary", "ml-auto lg:ml-2")}>
            Masuk
          </Link>
        </div>
      </header>

      <main id="konten" className="scroll-mt-16">
        {/* Hero */}
        <section aria-labelledby="judul-hero" className="relative overflow-hidden bg-gradient-to-b from-surface via-card to-card px-4 pb-14 pt-12 sm:pb-20 sm:pt-16">
          <div aria-hidden="true" className="pointer-events-none absolute -right-24 -top-24 size-96 rounded-full bg-sky/20 blur-3xl" />
          <div aria-hidden="true" className="pointer-events-none absolute -bottom-32 -left-24 size-80 rounded-full bg-aksen/15 blur-3xl" />
          <div className="relative mx-auto grid max-w-6xl items-center gap-10 lg:grid-cols-[1.15fr_1fr]">
            <div>
              <p className="inline-flex items-center gap-2 rounded-full border border-border bg-card px-3 py-1 text-sm font-semibold text-primary">
                <ShieldCheck className="size-4" aria-hidden="true" />
                Kampus industri Universitas Pignatelli Triputra
              </p>
              <h1 id="judul-hero" className="teks-gradasi mt-4 font-judul text-3xl font-extrabold leading-tight sm:text-4xl lg:text-5xl">
                Belajar langsung di dunia industri, diakui 40 SKS
              </h1>
              <p className="mt-4 max-w-xl text-lg text-text-muted">
                Immersion adalah program satu tahun yang menempatkan mahasiswa di mitra industri, lembaga riset, desa binaan, dan inkubator. Seluruh prosesnya, dari pendaftaran sampai rekognisi nilai, berjalan di satu portal.
              </p>
              <div className="mt-6 flex flex-col gap-3 sm:flex-row">
                <Link to="/login" className={kelasButton("primary", "w-full sm:w-auto")}>
                  Masuk ke portal
                  <ArrowRight className="size-4" aria-hidden="true" />
                </Link>
                <a href="#alur" className={kelasButton("outline", "w-full sm:w-auto")}>
                  Lihat alur Immersion
                </a>
              </div>
            </div>

            <dl aria-label="Gambaran program" className="grid grid-cols-2 gap-3">
              {[
                { angka: "1 tahun", label: "dua semester pelaksanaan" },
                { angka: "40 SKS", label: "direkognisi setelah penilaian" },
                { angka: "4 skema", label: "pilihan jalur sesuai minat" },
                { angka: "8 tahap", label: "alur jelas dengan 4 gate pimpinan" },
              ].map((x) => (
                <div key={x.angka} className="rounded-kartu border border-border border-t-4 border-t-primary bg-card p-4 shadow-kartu">
                  <dd className="font-judul text-2xl font-extrabold text-navy sm:text-3xl">{x.angka}</dd>
                  <dt className="mt-1 text-sm text-text-muted">{x.label}</dt>
                </div>
              ))}
            </dl>
          </div>
        </section>

        {/* Skema */}
        <Seksi id="skema" judulId="judul-skema">
          <Judul id="judul-skema" kecil="Empat skema" judul="Pilih jalur yang sesuai dengan arah karier Anda" deskripsi="Alur dan gate sama untuk semua skema. Yang berbeda adalah syarat, dokumen, jenis laporan, dan bobot penilaiannya." />
          <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {SKEMA.map((s) => (
              <li key={s.nama} className="flex flex-col gap-3 rounded-kartu border border-border bg-card p-5 shadow-kartu motion-safe:transition motion-safe:duration-200 motion-safe:hover:-translate-y-0.5 hover:shadow-md">
                <span className="flex size-11 items-center justify-center rounded-lg bg-surface text-primary">
                  <s.ikon className="size-6" aria-hidden="true" />
                </span>
                <h3 className="font-judul text-lg font-bold text-navy">{s.nama}</h3>
                <p className="text-[15px] text-text-muted">{s.ringkas}</p>
                <p className="mt-auto border-t border-border pt-3 text-sm">
                  <span className="font-semibold text-text">Tempat: </span>
                  <span className="text-text-muted">{s.tempat}</span>
                </p>
              </li>
            ))}
          </ul>
        </Seksi>

        {/* Alur */}
        <Seksi id="alur" judulId="judul-alur" latar="surface">
          <Judul id="judul-alur" kecil="Alur Immersion" judul="Delapan tahap, empat gate, satu Berkas per mahasiswa" deskripsi="Setiap gate diputuskan pimpinan untuk satu periode sekaligus, dari paket yang disusun otomatis dari data." />
          <ol aria-label="Delapan tahap Immersion" className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            {TAHAP.map((nama, i) => {
              const gate = GATE[i + 1];
              return (
                <li key={nama} className={cn("flex flex-col gap-2 rounded-kartu border border-border bg-card p-4 shadow-kartu motion-safe:transition motion-safe:duration-200 motion-safe:hover:-translate-y-0.5 hover:shadow-md", gate && "border-primary/40")}>
                  <span className="flex size-8 items-center justify-center rounded-full bg-primary text-sm font-bold text-white" aria-hidden="true">
                    {i + 1}
                  </span>
                  <h3 className="font-judul text-base font-bold text-navy">
                    <span className="sr-only">Tahap {i + 1}: </span>
                    {nama}
                  </h3>
                  {gate && (
                    <p className="mt-auto inline-flex w-fit items-center gap-1.5 rounded-full border border-border bg-surface px-2.5 py-1 text-xs font-semibold text-navy">
                      <ShieldCheck className="size-3.5" aria-hidden="true" />
                      Setelahnya: {gate}
                    </p>
                  )}
                </li>
              );
            })}
          </ol>
        </Seksi>

        {/* Manfaat */}
        <Seksi id="manfaat" judulId="judul-manfaat">
          <Judul id="judul-manfaat" kecil="Manfaat" judul="Satu portal, tiga pihak yang diuntungkan" />
          <ul className="grid gap-4 md:grid-cols-3">
            {MANFAAT.map((m) => (
              <li key={m.judul} className="rounded-kartu border border-border bg-card p-5 shadow-kartu motion-safe:transition motion-safe:duration-200 motion-safe:hover:-translate-y-0.5 hover:shadow-md">
                <div className="flex items-center gap-3">
                  <span className="flex size-10 items-center justify-center rounded-lg bg-surface text-primary">
                    <m.ikon className="size-5" aria-hidden="true" />
                  </span>
                  <h3 className="font-judul text-lg font-bold text-navy">{m.judul}</h3>
                </div>
                <ul className="mt-4 flex flex-col gap-2 text-[15px] text-text-muted">
                  {m.butir.map((b) => (
                    <li key={b} className="flex gap-2">
                      <span className="mt-2 size-1.5 shrink-0 rounded-full bg-primary" aria-hidden="true" />
                      {b}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </Seksi>

        {/* Syarat */}
        <Seksi id="syarat" judulId="judul-syarat" latar="surface">
          <div className="grid items-center gap-8 lg:grid-cols-2">
            <div>
              <p className="text-sm font-bold uppercase tracking-wide text-primary">Persyaratan</p>
              <h2 id="judul-syarat" className="mt-1 font-judul text-2xl font-extrabold text-navy sm:text-3xl">
                Cek kesiapan Anda sebelum mendaftar
              </h2>
              <p className="mt-2 text-text-muted">Portal memeriksa syarat akademik otomatis dari SIAKAD saat Anda mendaftar, jadi tidak ada data akademik yang perlu diketik. Angka syarat berlaku per periode dan tampil setelah Anda masuk.</p>
              <Link to="/login" className={kelasButton("primary", "mt-5 w-full sm:w-auto")}>
                Masuk dan mulai pendaftaran
              </Link>
            </div>
            <ul className="flex flex-col gap-3">
              {SYARAT.map((s, i) => (
                <li key={s} className="flex items-start gap-3 rounded-kartu border border-border bg-card p-4 shadow-kartu">
                  <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-surface text-sm font-bold text-primary" aria-hidden="true">
                    {i + 1}
                  </span>
                  <span className="text-[15px]">{s}</span>
                </li>
              ))}
            </ul>
          </div>
        </Seksi>

        {/* Mitra */}
        <Seksi id="mitra" judulId="judul-mitra">
          <div className="rounded-kartu border border-border bg-card p-6 shadow-kartu sm:p-10">
            <div className="grid items-center gap-6 lg:grid-cols-[1.4fr_1fr]">
              <div>
                <span className="flex size-11 items-center justify-center rounded-lg bg-surface text-primary">
                  <Handshake className="size-6" aria-hidden="true" />
                </span>
                <h2 id="judul-mitra" className="mt-3 font-judul text-2xl font-extrabold text-navy sm:text-3xl">
                  Bergabung sebagai mitra Immersion
                </h2>
                <p className="mt-2 text-text-muted">
                  Industri, lembaga riset, desa binaan, dan inkubator dapat menerima mahasiswa terseleksi. Mitra memublikasikan lowongan, menerima shortlist kandidat, dan menilai kinerja peserta lewat akun khusus mitra.
                </p>
              </div>
              <div className="flex flex-col gap-3">
                <a href="mailto:info@upitra.ac.id?subject=Kerja%20sama%20mitra%20Immersion" className={kelasButton("primary", "w-full")}>
                  <Mail className="size-4" aria-hidden="true" />
                  Hubungi Biro Kerja Sama
                </a>
                <Link to="/login" className={kelasButton("outline", "w-full")}>
                  Masuk sebagai mitra
                </Link>
              </div>
            </div>
          </div>
        </Seksi>

        {/* FAQ */}
        <Seksi id="faq" judulId="judul-faq" latar="surface">
          <Judul id="judul-faq" kecil="Tanya jawab" judul="Pertanyaan yang sering diajukan" />
          <div className="mx-auto flex max-w-3xl flex-col gap-3">
            {FAQ.map((f) => (
              <details key={f.tanya} className="group rounded-kartu border border-border bg-card shadow-kartu">
                <summary className="flex min-h-11 cursor-pointer list-none items-center justify-between gap-3 rounded-kartu p-4 font-semibold text-navy focus-visible:outline-2 focus-visible:outline-primary [&::-webkit-details-marker]:hidden">
                  {f.tanya}
                  <ChevronDown className="size-5 shrink-0 text-text-muted transition-transform group-open:rotate-180" aria-hidden="true" />
                </summary>
                <p className="border-t border-border px-4 py-3 text-[15px] text-text-muted">{f.jawab}</p>
              </details>
            ))}
          </div>
        </Seksi>
      </main>

      <FooterDepan />
    </div>
  );
}
