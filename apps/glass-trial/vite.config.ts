import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Tauri loads dist/ in the app and http://localhost:1420 in dev.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
