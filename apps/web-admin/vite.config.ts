import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { versionDefine } from "../../scripts/heem-version";

// The About page shows the generated licence list, `public/licences.json`
// (git-ignored, made by `just licences`). A production build without it
// stops, so it never ships the small fixture of the stories.
function requireLicenceList(): Plugin {
  const file = fileURLToPath(new URL("public/licences.json", import.meta.url));
  return {
    name: "require-licence-list",
    apply: "build",
    buildStart() {
      if (!existsSync(file)) {
        this.error(
          "public/licences.json is missing. Build with `just admin-panel`, which makes it first (`just licences`).",
        );
      }
    },
  };
}

// The admin panel is served by the server in production. In dev it runs on
// http://localhost:1431 against a mock server. The build talks to the real
// server (`import.meta.env.DEV` is the switch).
export default defineConfig({
  plugins: [react(), tailwindcss(), requireLicenceList()],
  define: versionDefine,
  server: { port: 1431, strictPort: true },
  // The core's worker is an ES module (see packages/bridge/demo).
  worker: { format: "es" },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
  },
});
