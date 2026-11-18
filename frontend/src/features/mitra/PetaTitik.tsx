import "leaflet/dist/leaflet.css";
import type { LatLngExpression } from "leaflet";
import { Circle, CircleMarker, MapContainer, TileLayer, Tooltip, useMap, useMapEvents } from "react-leaflet";
import { Fragment, useEffect } from "react";

export type TitikPeta = { id: string; nama: string; latitude: number; longitude: number; radius_m: number; terverifikasi: boolean };

type Props = {
  titik: TitikPeta[];
  /** Bila diisi, klik pada peta memanggil ini dengan koordinat yang diklik (hanya untuk PIC pada lowongan Draf). */
  onKlik?: (latitude: number, longitude: number) => void;
  /** Titik yang sedang dipilih (disorot dan menjadi pusat peta). */
  dipilihId?: string;
  /** Posisi pengguna saat ini (mis. sebelum absen), ditandai terpisah dari titik absen. */
  posisi?: { latitude: number; longitude: number };
  /** Kelas tinggi peta; bawaannya peta besar untuk PIC. */
  tinggi?: string;
};

// Pusat awal: tengah Indonesia, sampai ada titik yang bisa dijadikan pusat.
const PUSAT_BAWAAN: LatLngExpression = [-2.5, 118];

function Pengikut({ pusat }: { pusat?: LatLngExpression }) {
  const peta = useMap();
  useEffect(() => {
    if (pusat) peta.setView(pusat, Math.max(peta.getZoom(), 16));
  }, [peta, pusat]);
  return null;
}

function Penangkap({ onKlik }: { onKlik: (lat: number, lng: number) => void }) {
  useMapEvents({ click: (e) => onKlik(Number(e.latlng.lat.toFixed(6)), Number(e.latlng.lng.toFixed(6))) });
  return null;
}

/**
 * Peta OpenStreetMap dengan lingkaran radius tiap titik absen. Ubin peta diminta dari tile.openstreetmap.org
 * (pihak ketiga; pengaturan CSP/Caddy produksi perlu mengizinkannya). Peta tidak dapat dipakai dengan papan ketik,
 * karena itu koordinat selalu bisa diisi lewat formulir.
 */
export default function PetaTitik({ titik, onKlik, dipilihId, posisi, tinggi = "h-72 sm:h-96" }: Props) {
  const fokus = titik.find((t) => t.id === dipilihId) ?? titik[0];
  const pusat: LatLngExpression | undefined = fokus
    ? [fokus.latitude, fokus.longitude]
    : posisi
      ? [posisi.latitude, posisi.longitude]
      : undefined;
  return (
    <MapContainer
      center={pusat ?? PUSAT_BAWAAN}
      zoom={pusat ? 16 : 5}
      scrollWheelZoom={false}
      className={`z-0 w-full rounded-lg border border-border ${tinggi}`}
      aria-label="Peta titik absen"
    >
      <TileLayer attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>' url="https://tile.openstreetmap.org/{z}/{x}/{y}.png" />
      <Pengikut pusat={pusat} />
      {onKlik && <Penangkap onKlik={onKlik} />}
      {posisi && (
        <CircleMarker center={[posisi.latitude, posisi.longitude]} radius={9} pathOptions={{ color: "#fff", weight: 3, fillColor: "#1D4ED8", fillOpacity: 1 }}>
          <Tooltip permanent direction="top">
            Posisi Anda
          </Tooltip>
        </CircleMarker>
      )}
      {titik.map((t) => {
        const warna = t.terverifikasi ? "#15803D" : "#B45309";
        const posisi: LatLngExpression = [t.latitude, t.longitude];
        return (
          <Fragment key={t.id}>
            <Circle center={posisi} radius={t.radius_m} pathOptions={{ color: warna, weight: t.id === dipilihId ? 3 : 2, fillOpacity: 0.12 }} />
            <CircleMarker center={posisi} radius={7} pathOptions={{ color: "#fff", weight: 2, fillColor: warna, fillOpacity: 1 }}>
              <Tooltip>
                {t.nama} · {t.radius_m} m · {t.terverifikasi ? "terverifikasi" : "belum diverifikasi"}
              </Tooltip>
            </CircleMarker>
          </Fragment>
        );
      })}
    </MapContainer>
  );
}
