import { ArrowLeft } from "lucide-react";
import { Link, useLocation } from "react-router-dom";
import { kelasButton } from "./Button";

/** Halaman asal, dikirim lewat `state={{ dari }}` pada tautan yang membuka sebuah halaman rincian. */
export type Asal = { path: string; label: string };

/** Tautan kembali ke halaman asal bila diketahui; selain itu (mis. tautan dibuka langsung) ke tujuan bawaan. */
export function TautanKembali({ path, label }: Asal) {
  const state = useLocation().state as { dari?: Asal } | null;
  const tujuan = state?.dari ?? { path, label };
  return (
    <Link to={tujuan.path} className={kelasButton("ghost", "-ml-3 mb-2 w-fit self-start")}>
      <ArrowLeft className="size-4" aria-hidden="true" />
      {tujuan.label}
    </Link>
  );
}
