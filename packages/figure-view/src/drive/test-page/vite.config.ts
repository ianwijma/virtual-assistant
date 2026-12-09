import { defineConfig } from "vite";

// The test page's root is this folder. The public folder is the demo's, so
// the zips from `demo:prepare` and `speech.ogg` are served.
const pathOf = (relative: string): string =>
  decodeURIComponent(new URL(relative, import.meta.url).pathname);

export default defineConfig({
  root: pathOf("."),
  publicDir: pathOf("../../../demo/public"),
  base: "./",
  server: { port: 5199, strictPort: true, fs: { strict: false } },
});
