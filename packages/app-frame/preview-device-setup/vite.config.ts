// Temporary decision previews. Not part of the product.
import { fileURLToPath } from "node:url";
import tailwindcss from "../../../apps/web-admin/node_modules/@tailwindcss/vite/dist/index.mjs";
import react from "../../../apps/web-admin/node_modules/@vitejs/plugin-react/dist/index.js";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

export default {
  root: here("."),
  // The board shows the panel screenshots from here.
  publicDir: "/tmp/heem-device-setup/parts",
  plugins: [react(), tailwindcss()],
  resolve: { dedupe: ["react", "react-dom", "motion"] },
  server: { port: 5297, strictPort: true, fs: { allow: [here("../../.."), "/tmp/heem-device-setup"] } },
};
