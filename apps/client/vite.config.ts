import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { versionDefine } from "../../scripts/heem-version";

// A production build must ship the real licence list (`bun run licences`, run
// by `bun run build`). It stops, rather than ship the fixture the dev build
// and the tests use.
function requireLicenceList(): Plugin {
  const file = fileURLToPath(new URL("public/licences.json", import.meta.url));
  return {
    name: "require-licence-list",
    apply: "build",
    buildStart() {
      if (!existsSync(file)) {
        this.error(
          "public/licences.json is missing. Run `bun run licences` (`bun run build` does) before a production build.",
        );
      }
    },
  };
}

// Tauri loads dist/ in the app and http://localhost:1421 in dev.
export default defineConfig({
  plugins: [react(), tailwindcss(), requireLicenceList()],
  define: versionDefine,
  clearScreen: false,
  server: { port: 1421, strictPort: true },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
