import { defineConfig } from "vite";

// The test page of the saved copy. Its root is this folder, given on the
// command line. It is built first and then served, so no code of a development
// server runs in it.
export default defineConfig({
  worker: { format: "es" },
  build: { outDir: "dist", emptyOutDir: true, target: "esnext" },
  preview: { host: "127.0.0.1", port: 5198, strictPort: true },
});
