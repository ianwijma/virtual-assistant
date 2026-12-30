import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { versionDefine } from "../../scripts/heem-version";

// The About page of the settings shows the generated licence list,
// `public/licences.json` (git-ignored). A production build without it stops, as
// that of the admin panel does.
function requireLicenceList(): Plugin {
  const file = fileURLToPath(new URL("public/licences.json", import.meta.url));
  return {
    name: "require-licence-list",
    apply: "build",
    buildStart() {
      if (!existsSync(file)) {
        this.error(
          "public/licences.json is missing. Run `just licences` before a production build.",
        );
      }
    },
  };
}

// The server serves the build at `/app/`. In dev the page runs on
// http://localhost:1432/app/ against a mock server.
export default defineConfig({
  base: "/app/",
  plugins: [react(), tailwindcss(), requireLicenceList()],
  define: versionDefine,
  server: { port: 1432, strictPort: true },
  build: {
    // Keep light-dark() as it is (see packages/tokens/README.md).
    cssTarget: "esnext",
    target: "esnext",
    rolldownOptions: {
      // The app, and a page of its own that measures the figure
      // (docs/reference/listening-pages.md).
      input: ["index.html", "measure-figure.html"].map((page) =>
        fileURLToPath(new URL(page, import.meta.url)),
      ),
    },
  },
});
