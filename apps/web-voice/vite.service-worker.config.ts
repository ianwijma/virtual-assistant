import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { heemVersion } from "../../scripts/heem-version";
import { readPageBuild } from "./pageBuild";

// A test makes a worker for a page of another version, in another folder.
const folder =
  process.env.HEEM_WEB_APP_BUILD_DIR ??
  fileURLToPath(new URL("dist", import.meta.url));
const version = process.env.HEEM_WEB_APP_BUILD_VERSION ?? heemVersion();

// Builds the service worker next to the page's index.html, as one classic
// script: `dist/service-worker.js`. The name has no hash, as a browser asks for
// it again by that name. Run last: it holds the list of all files of the page,
// so each other build gives another worker.
export default defineConfig({
  base: "/app/",
  publicDir: false,
  define: { __PAGE_BUILD__: JSON.stringify(readPageBuild(folder, version)) },
  build: {
    outDir: folder,
    emptyOutDir: false,
    target: "esnext",
    lib: {
      entry: fileURLToPath(
        new URL("src/serviceWorker/serviceWorker.ts", import.meta.url),
      ),
      formats: ["iife"],
      name: "heemServiceWorker",
      fileName: () => "service-worker.js",
    },
  },
});
