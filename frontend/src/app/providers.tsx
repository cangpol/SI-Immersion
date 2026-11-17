import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { ToastProvider } from "../components/ui/Toast";

export function Providers({ children }: { children: ReactNode }) {
  const [klien] = useState(() => new QueryClient({ defaultOptions: { queries: { refetchOnWindowFocus: false } } }));
  return (
    <QueryClientProvider client={klien}>
      <ToastProvider>{children}</ToastProvider>
    </QueryClientProvider>
  );
}
