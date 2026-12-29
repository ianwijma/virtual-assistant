import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Builds the core's worker next to the page's index.html, as the admin panel
// does: `dist/heem-bridge-worker.js`. Run after the page's own build, which
// empties `dist`. It needs the wasm from `just wasm-bundle`.
export default defineConfig({
  base: "/app/",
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
