import { defineConfig } from "vite";

// The demo's root is the folder given on the command line (`demo`). The build
// goes to `demo/dist`.
export default defineConfig({
  base: "./",
  server: { port: 5198, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
});
