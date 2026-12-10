import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Builds the core's worker for the panel's build (real server), next to the panel's
// index.html: `dist/heem-bridge-worker.js` (the wasm lands in `dist/assets`).
// Run after the panel's own build, which empties `dist`. It needs the wasm
// from `just wasm-bundle`.
export default defineConfig({
  publicDir: false,
  build: {
    emptyOutDir: false,
    target: "esnext",
    lib: {
      entry: fileURLToPath(
        new URL("../../packages/bridge/src/worker-entry.ts", import.meta.url),
      ),
      formats: ["es"],
      fileName: () => "heem-bridge-worker.js",
    },
  },
});
