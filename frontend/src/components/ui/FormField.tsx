import { CircleAlert } from "lucide-react";
import { useId, type ReactNode } from "react";

type PropsKontrol = { id: string; "aria-describedby"?: string; "aria-invalid"?: true };

/**
 * Label + kontrol + petunjuk + pesan galat. Pesan galat menjelaskan cara memperbaiki dan terbaca pembaca layar
 * (`role="alert"` dan `aria-describedby`).
 */
export function FormField({
  label,
  galat,
  petunjuk,
  children,
}: {
  label: string;
  galat?: string;
  petunjuk?: string;
  children: (props: PropsKontrol) => ReactNode;
}) {
  const id = useId();
  const idGalat = `${id}-galat`;
  const idPetunjuk = `${id}-petunjuk`;
  const deskripsi = [galat && idGalat, petunjuk && idPetunjuk].filter(Boolean).join(" ") || undefined;
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-sm font-semibold text-text">
        {label}
      </label>
      {children({ id, "aria-describedby": deskripsi, "aria-invalid": galat ? true : undefined })}
      {petunjuk && (
        <p id={idPetunjuk} className="text-sm text-text-muted">
          {petunjuk}
        </p>
      )}
      {galat && (
        <p id={idGalat} role="alert" className="flex items-start gap-1.5 text-sm font-medium text-danger">
          <CircleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          {galat}
        </p>
      )}
    </div>
  );
}
