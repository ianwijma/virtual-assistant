// Makes the still picture of every choice of a figure and packs it in the
// figure's package. See "The still pictures" in ../README.md.
//
//   bun figures/tools/stills/make.mjs [figure ...] [--sheet <sheet.png>]
//
// The pictures are drawn from the committed package, with the renderer of the
// live figure in a headless Chromium that draws in software, so the same
// package and the same Chromium give the same pictures.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repository = path.resolve(here, "../../..");
const figuresFolder = path.join(repository, "figures");

/** A module of a workspace package: this folder has no packages of its own. */
async function fromPackage(folder, name) {
  const require = createRequire(path.join(repository, folder, "package.json"));
  return import(pathToFileURL(require.resolve(name)).href);
}

const args = process.argv.slice(2);
const sheetAt = args.indexOf("--sheet");
const sheetFile = sheetAt < 0 ? undefined : args.splice(sheetAt, 2)[1];
const figures = args.length > 0 ? args : ["axolotl", "bee", "butterfly"];

if (
  !fs.existsSync(path.join(repository, "packages/figure-view/wasm/heem_figure.js"))
) {
  console.error("Run this first: bun run --filter @heem/figure-view wasm:build");
  process.exit(2);
}

const { createServer } = await fromPackage("packages/figure-view", "vite");
const { chromium } = await fromPackage("packages/bridge", "@playwright/test");

const server = await createServer({
  root: here,
  configFile: false,
  logLevel: "error",
  // One page load only: nothing is watched, and no cache is left behind.
  cacheDir: path.join(os.tmpdir(), "heem-stills-vite"),
  server: { port: 0, host: "127.0.0.1", hmr: false, watch: null, fs: { allow: [repository] } },
  optimizeDeps: { noDiscovery: true },
});
await server.listen();
const { port } = server.httpServer.address();
const browser = await chromium.launch({
  // Playwright's own Chromium, or the one named here.
  executablePath: process.env.STILLS_CHROMIUM || undefined,
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

const onSheet = [];
try {
  const page = await browser.newPage({
    viewport: { width: 640, height: 640 },
    deviceScaleFactor: 2,
  });
  page.on("pageerror", (error) => console.error(String(error)));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.ready === true);

  for (const figure of figures) {
    const folder = path.join(figuresFolder, figure);
    const manifestFile = path.join(folder, "figure.toml");
    const packageFile = path.join(folder, "package", `${figure}.zip`);
    const manifest = Bun.TOML.parse(fs.readFileSync(manifestFile, "utf8"));
    for (const option of manifest.option ?? []) {
      for (const choice of option.choice) {
        if (!choice.preview) continue;
        const url = await page.evaluate(
          ([packageUrl, id, options]) =>
            window.drawStill(packageUrl, id, options),
          [`/@fs${packageFile}`, manifest.id, { [option.name]: choice.name }],
        );
        const bytes = Buffer.from(url.split(",")[1], "base64");
        const file = path.join(folder, choice.preview);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, bytes);
        console.log(`${path.relative(repository, file)} (${bytes.length} bytes)`);
        onSheet.push({ figure, choice: choice.name, url });
      }
    }
  }
  if (sheetFile) {
    const url = await page.evaluate((all) => window.drawSheet(all), onSheet);
    fs.mkdirSync(path.dirname(path.resolve(sheetFile)), { recursive: true });
    fs.writeFileSync(sheetFile, Buffer.from(url.split(",")[1], "base64"));
  }
} finally {
  await browser.close();
  await server.close();
}

// The package again, from its own files and the new pictures: the model, the
// clips and the textures stay as they are.
for (const figure of figures) {
  const folder = path.join(figuresFolder, figure);
  const packageFile = path.join(folder, "package", `${figure}.zip`);
  const unpacked = fs.mkdtempSync(path.join(os.tmpdir(), "heem-stills-"));
  try {
    execFileSync("unzip", ["-q", packageFile, "-d", unpacked]);
    execFileSync(
      "cargo",
      ["run", "--quiet", "--release", "-p", "heem-figure", "--bin", "figure-pack", "--"].concat(
        [unpacked, path.join(folder, "figure.toml"), packageFile],
      ),
      { cwd: repository, stdio: "inherit" },
    );
  } finally {
    fs.rmSync(unpacked, { recursive: true, force: true });
  }
}
process.exit(0);
