import { NavLink } from "react-router-dom";
import { useSaya } from "../../api/kueri";
import { cn } from "../../lib/cn";
import { punyaPeran } from "./peran";

/** Tab antarhalaman modul Monitoring; item yang tampil mengikuti peran (server tetap menegakkan akses). */
export function NavMonitoring() {
  const saya = useSaya();
  const peringatan = punyaPeran(saya.data, "dosen_pembimbing", "kaprodi", "staf_biro_immersion", "kepala_biro_immersion");
  const pengaturan = punyaPeran(saya.data, "kaprodi", "staf_biro_immersion", "kepala_biro_immersion");
  const item = [
    { ke: "/modul/monitoring", label: "Kasus", akhir: true, tampil: true },
    { ke: "/modul/monitoring/kunjungan", label: "Kunjungan", akhir: false, tampil: true },
    { ke: "/modul/monitoring/peringatan", label: "Peringatan dini", akhir: false, tampil: peringatan },
    { ke: "/modul/monitoring/pengaturan", label: "Ambang periode", akhir: false, tampil: pengaturan },
  ].filter((i) => i.tampil);
  return (
    <nav aria-label="Monitoring" className="mb-4 flex flex-wrap gap-1 rounded-xl bg-surface p-1">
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
