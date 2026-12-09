import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const root = fileURLToPath(new URL(".", import.meta.url));

// The demo's root is this folder. The build goes to `demo/dist`.
export default defineConfig({
  root,
  plugins: [react(), tailwindcss()],
  server: { port: 5201, strictPort: true },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
