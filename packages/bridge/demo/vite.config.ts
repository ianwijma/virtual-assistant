import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const root = fileURLToPath(new URL(".", import.meta.url));

// The demo's root is this folder. The build goes to `demo/dist`.
export default defineConfig({
  root,
  plugins: [react()],
  // Relative paths, so the page also loads from the Tauri asset protocol.
  base: "./",
  worker: { format: "es" },
  server: { port: 5199, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
});
