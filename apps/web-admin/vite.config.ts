import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// The admin panel is served by the server in production. In dev it runs on
// http://localhost:1431 against a mock server. The build talks to the real
// server (`import.meta.env.DEV` is the switch).
export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: { port: 1431, strictPort: true },
  // The core's worker is an ES module (see packages/bridge/demo).
  worker: { format: "es" },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
