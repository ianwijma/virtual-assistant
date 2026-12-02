// Tauri check: runs the built demo app under a virtual display and waits for
// the REPORT line with the pong. Build the app first:
//   cd packages/bridge/demo && cargo tauri build --debug --no-bundle
// (after `just wasm-bundle` and `bun run --filter @heem/bridge demo:build`).
import { fileURLToPath } from "node:url";

const TIMEOUT_MS = 90_000;
const binary = fileURLToPath(
  new URL("./src-tauri/target/debug/heem-bridge-demo", import.meta.url),
);

if (!(await Bun.file(binary).exists())) {
  console.error(`FAIL no app at ${binary}. Build it first (see README).`);
  process.exit(1);
}

const app = Bun.spawn(["xvfb-run", "-a", binary], {
  env: {
    ...process.env,
    HEEM_DEMO_EXIT: "1",
    // Always the virtual X display, never a Wayland session of the desktop.
    GDK_BACKEND: "x11",
    WAYLAND_DISPLAY: "",
    WEBKIT_DISABLE_DMABUF_RENDERER: "1",
    WEBKIT_DISABLE_COMPOSITING_MODE: "1",
  },
  stdout: "pipe",
  stderr: "inherit",
});

const timer = setTimeout(() => {
  console.error(`FAIL tauri: no exit in ${TIMEOUT_MS} ms`);
  app.kill();
}, TIMEOUT_MS);

const output = await new Response(app.stdout).text();
const exit = await app.exited;
clearTimeout(timer);
console.log(output);

const line = output.split("\n").find((l) => l.startsWith("REPORT "));
let ok = false;
if (line) {
  const { ping, pong, reloaded } = JSON.parse(line.slice("REPORT ".length)) as {
    ping: number;
    pong: { type: string; re?: number };
    reloaded?: boolean;
  };
  // The report only comes after the page reloaded and pinged again.
  ok = pong.type === "health.pong" && pong.re === ping && reloaded === true;
}
if (ok && exit === 0) {
  console.log(
    "PASS tauri: health.pong answers the ping after a page reload, exit 0",
  );
  process.exit(0);
}
console.error(
  `FAIL tauri: report ${ok ? "ok" : "missing or wrong"}, exit ${exit}`,
);
process.exit(1);
