import { NavLink } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { cn } from "../../lib/cn";
import { punyaPeran } from "../monitoring/peran";

/** Tab antarhalaman modul Asesmen; item yang tampil mengikuti peran (server tetap menegakkan akses). */
export function NavAsesmen() {
  const saya = useSaya();
  const rekognisi = punyaPeran(saya.data, "baa", "staf_biro_immersion", "kepala_biro_immersion");
  const koreksi = punyaPeran(saya.data, "kaprodi", "baa", "staf_biro_immersion", "kepala_biro_immersion");
  const item = [
    { ke: "/modul/asesmen", label: "Penilaian", akhir: true, tampil: true },
    { ke: "/modul/asesmen/rekognisi", label: "Rekognisi", akhir: false, tampil: rekognisi },
    { ke: "/modul/asesmen/koreksi", label: "Koreksi Nilai", akhir: false, tampil: koreksi },
  ].filter((i) => i.tampil);
  if (item.length < 2) return null;
  return (
    <nav aria-label="Asesmen" className="mb-4 flex flex-wrap gap-1 rounded-xl bg-surface p-1">
      {item.map((i) => (
        <NavLink
          key={i.ke}
          to={i.ke}
          end={i.akhir}
          className={({ isActive }) =>
            cn(
              "flex min-h-11 items-center whitespace-nowrap rounded-lg px-3 text-[15px] font-semibold",
              isActive ? "bg-card text-primary shadow-kartu" : "text-text-muted hover:text-primary",
            )
          }
        >
          {i.label}
        </NavLink>
      ))}
    </nav>
  );
}
