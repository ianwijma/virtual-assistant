// Browser check: serves the built demo, opens it in headless Firefox and waits
// for the page to report a `health.pong` that answers its ping.
// Needs `just wasm-bundle` and `bun run --filter @heem/bridge demo:build` first.
import { access, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const TIMEOUT_MS = 60_000;
const dist = fileURLToPath(new URL("./dist/", import.meta.url));

const types: Record<string, string> = {
  html: "text/html",
  js: "text/javascript",
  wasm: "application/wasm",
  css: "text/css",
};

if (!(await Bun.file(`${dist}index.html`).exists())) {
  console.error(
    "FAIL no demo/dist. Run: bun run --filter @heem/bridge demo:build",
  );
  process.exit(1);
}

let resolveReport: (text: string) => void = () => {};
const reported = new Promise<string>((resolve) => {
  resolveReport = resolve;
});

const server = Bun.serve({
  port: 0,
  async fetch(request) {
    const url = new URL(request.url);
    if (request.method === "POST" && url.pathname === "/__report") {
      resolveReport(await request.text());
      return new Response("ok");
    }
    const path = url.pathname === "/" ? "/index.html" : url.pathname;
    if (path.includes("..")) return new Response("bad path", { status: 400 });
    const file = Bun.file(`${dist}${path.slice(1)}`);
    if (!(await file.exists()))
      return new Response("not found", { status: 404 });
    const type =
      types[path.split(".").pop() ?? ""] ?? "application/octet-stream";
    return new Response(file, { headers: { "content-type": type } });
  },
});

// A snap Firefox cannot read /tmp, so its profile goes under its own folder.
const snapDir = `${process.env.HOME}/snap/firefox/common`;
const profileRoot = (await access(snapDir).then(
  () => true,
  () => false,
))
  ? snapDir
  : tmpdir();
const profile = await mkdtemp(`${profileRoot}/heem-demo-ff-`);
const firefox = Bun.spawn(
  [
    "firefox",
    "--headless",
    "--no-remote",
    "--profile",
    profile,
    `http://127.0.0.1:${server.port}/`,
  ],
  { stdout: "ignore", stderr: "ignore" },
);

async function cleanup() {
  try {
    firefox.kill();
  } catch {
    // A snap Firefox refuses signals from outside. Its systemd scope stops it.
    try {
      const cgroup = await Bun.file(`/proc/${firefox.pid}/cgroup`).text();
      const scope = cgroup.match(/snap\.firefox\.firefox-[\w-]+\.scope/)?.[0];
      if (scope) {
        Bun.spawn(["systemctl", "--user", "stop", scope], {
          stdout: "ignore",
          stderr: "ignore",
        });
      }
    } catch {
      // Already gone.
    }
  }
  Bun.spawn(["pkill", "-f", profile], { stdout: "ignore", stderr: "ignore" });
  server.stop(true);
  // Give Firefox a moment to let go of the profile folder.
  await new Promise((resolve) => setTimeout(resolve, 2000));
  await rm(profile, { recursive: true, force: true });
}

let code = 1;
try {
  const timeout = new Promise<string>((_, reject) =>
    setTimeout(
      () => reject(new Error(`no report in ${TIMEOUT_MS} ms`)),
      TIMEOUT_MS,
    ),
  );
  const text = await Promise.race([reported, timeout]);
  console.log("report:", text);
  const { ping, pong } = JSON.parse(text) as {
    ping: number;
    pong: { type: string; re?: number };
  };
  if (pong.type === "health.pong" && pong.re === ping) {
    console.log("PASS browser: health.pong answers ping", ping);
    code = 0;
  } else {
    console.error("FAIL browser: report is not the pong for the ping");
  }
} catch (error) {
  console.error("FAIL browser:", String(error));
} finally {
  await cleanup();
}
process.exit(code);
