import { execFileSync } from "node:child_process";
import { defineConfig } from "vite";
import { SERVER_PORT } from "./page-address";

/** A key and its certificate, made for one run. The test browser takes any. */
function ownCertificate() {
  const pem = execFileSync(
    "openssl",
    [
      ...["req", "-x509", "-nodes", "-days", "2", "-subj", "/CN=127.0.0.1"],
      ...["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1"],
      ...["-keyout", "-", "-out", "-"],
    ],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] },
  );
  return { key: pem, cert: pem };
}

/** The server of a test. While none runs, these addresses do not answer. */
const server = { target: `https://127.0.0.1:${SERVER_PORT}`, secure: false };

// The test page of the saved copy. Its root is this folder, given on the
// command line. It is built first and then served, so no code of a development
// server runs in it. As in a home, one address has the page and the server: the
// connection, and the files the core gets.
export default defineConfig(({ isPreview }) => ({
  worker: { format: "es" },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "esnext",
    rolldownOptions: {
      input: ["index.html", "voice.html"].map(
        (page) => `${import.meta.dirname}/${page}`,
      ),
    },
  },
  preview: {
    host: "127.0.0.1",
    port: 5198,
    strictPort: true,
    // A page only gets memory it shares with its worker when it is isolated
    // from other sites. The test pauses the worker with it.
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    },
    https: isPreview ? ownCertificate() : undefined,
    proxy: {
      "/connection": { ...server, ws: true },
      "/app/version.json": server,
      "/people/": server,
      "/wallpapers/": server,
      "/clipboard/": server,
    },
  },
}));
