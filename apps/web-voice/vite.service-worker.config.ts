import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Builds the service worker next to the page's index.html, as one classic
// script: `dist/service-worker.js`. The name has no hash, as a browser asks for
// it again by that name. Run after the page's own build, which empties `dist`.
export default defineConfig({
  base: "/app/",
  publicDir: false,
  build: {
    emptyOutDir: false,
    target: "esnext",
    lib: {
      entry: fileURLToPath(
        new URL("src/serviceWorker/serviceWorker.ts", import.meta.url),
      ),
      formats: ["iife"],
      name: "heemServiceWorker",
      fileName: () => "service-worker.js",
    },
  },
});
