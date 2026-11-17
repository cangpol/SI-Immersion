import type { SelectHTMLAttributes } from "react";
import { cn } from "../../lib/cn";

export function Select({ className, ...sisa }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <select
      className={cn(
        "block min-h-11 w-full rounded-lg border border-border bg-card px-3 py-2 text-[15px] text-text aria-[invalid=true]:border-danger",
        className,
      )}
      {...sisa}
    />
  );
}
