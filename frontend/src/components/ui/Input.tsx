import type { InputHTMLAttributes, TextareaHTMLAttributes } from "react";
import { cn } from "../../lib/cn";

const DASAR =
  "block w-full min-h-11 rounded-lg border border-border bg-card px-3 py-2 text-[15px] text-text placeholder:text-text-muted " +
  "aria-[invalid=true]:border-danger";

export function Input({ className, ...sisa }: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={cn(DASAR, className)} {...sisa} />;
}

export function Textarea({ className, ...sisa }: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea className={cn(DASAR, "min-h-24", className)} {...sisa} />;
}
