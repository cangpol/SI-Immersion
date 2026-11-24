import { defineConfig, loadEnv } from "vite";
import { configDefaults } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig(({ mode }) => {
  // vite.config tidak memuat .env ke process.env sendiri; lingkungan (mis. e2e) tetap diutamakan, lalu frontend/.env.
  const env = loadEnv(mode, process.cwd(), "VITE_");
  return {
    plugins: [react(), tailwindcss()],
    server: {
      proxy: {
        "/api": process.env.VITE_API_TARGET ?? env.VITE_API_TARGET ?? "http://localhost:8080",
      },
    },
    test: {
      environment: "jsdom",
      setupFiles: ["./src/test-setup.ts"],
      globals: true,
      // Tes ujung ke ujung dijalankan Playwright (npm run e2e), bukan vitest.
      exclude: [...configDefaults.exclude, "e2e/**"],
    },
  };
});
