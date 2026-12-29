import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { versionDefine } from "../../scripts/heem-version";

// The server serves the build at `/app/`. In dev the page runs on
// http://localhost:1432/app/ against a mock server.
export default defineConfig({
  base: "/app/",
  plugins: [react(), tailwindcss()],
  define: versionDefine,
  server: { port: 1432, strictPort: true },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
