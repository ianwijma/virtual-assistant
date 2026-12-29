import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Builds the worker of the core that keeps the saved copy, next to the page's
// index.html: `dist/heem-bridge-worker.js`. A library build of Vite puts the
// wasm inside that file. Run after the page's own build, which empties `dist`.
// It needs the wasm from `just wasm-bundle-app`.
export default defineConfig({
  base: "/app/",
  publicDir: false,
  build: {
    emptyOutDir: false,
    target: "esnext",
    lib: {
      entry: fileURLToPath(
        new URL(
          "../../packages/bridge/src/saved-copy-worker-entry.ts",
          import.meta.url,
        ),
      ),
      formats: ["es"],
      fileName: () => "heem-bridge-worker.js",
    },
  },
});
