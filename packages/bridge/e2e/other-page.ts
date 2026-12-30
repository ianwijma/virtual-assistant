// The built web app as another version of it: a copy with a mark in two of its
// files, and a service worker that is built for that copy and version.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { cp, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { Page } from "@playwright/test";

/**
 * As `scripts/heem-version.ts` reads it. Playwright cannot load that one: it is in
 * no package that says that it has modules.
 */
function readRealVersion() {
  const cargo = join(import.meta.dirname, "../../../Cargo.toml");
  const version = /\[workspace\.package\]\s+version = "([^"]+)"/.exec(
    readFileSync(cargo, "utf8"),
  )?.[1];
  if (!version) throw new Error("Cargo.toml names no workspace version.");
  return version;
}

const WEB_APP = join(import.meta.dirname, "../../../apps/web-voice");
const MARK = "heem-test-page";

export type OtherPage = { version: string; webAppDir: string };

/** The version of the built core, which refuses an older server. */
export const REAL_VERSION = readRealVersion();
/** Older than that, and as long. */
export const OLDER_THAN_REAL = REAL_VERSION.replace(
  /^\d+\.\d+\.\d+/,
  (numbers) => numbers.replace(/\d/g, "0"),
);

/** Gives the core of this built page another version, which must be as long. */
async function changeCore(webAppDir: string, version: string) {
  const file = join(webAppDir, "heem-bridge-worker.js");
  let changes = 0;
  const script = (await readFile(file, "utf8")).replace(
    /(data:application\/wasm;base64,)([A-Za-z0-9+/=]+)/g,
    (_, start: string, encoded: string) => {
      const wasm = Buffer.from(encoded, "base64");
      for (
        let at = wasm.indexOf(REAL_VERSION);
        at >= 0;
        at = wasm.indexOf(REAL_VERSION, at + 1)
      ) {
        changes += 1;
        wasm.write(version, at);
      }
      return start + wasm.toString("base64");
    },
  );
  if (changes === 0 || version.length !== REAL_VERSION.length) {
    throw new Error(`the core cannot get the version ${version}`);
  }
  await writeFile(file, script);
}

/**
 * Makes it in this folder, which must not be there yet. `coreVersion`: the core
 * is of another version too, in place of the real one.
 */
export async function makeOtherPage(
  webAppDir: string,
  version: string,
  coreVersion?: string,
): Promise<OtherPage> {
  await cp(join(WEB_APP, "dist"), webAppDir, { recursive: true });
  if (coreVersion) await changeCore(webAppDir, coreVersion);
  const index = join(webAppDir, "index.html");
  const page = await readFile(index, "utf8");
  const marked = page.replace(
    "</head>",
    `<meta name="${MARK}" content="${version}" /></head>`,
  );
  if (marked === page) throw new Error("the built page has no </head>");
  await writeFile(index, marked);
  const icon = join(webAppDir, "favicon.svg");
  await writeFile(
    icon,
    `${await readFile(icon, "utf8")}<!-- ${MARK} ${version} -->`,
  );
  execFileSync(
    join(WEB_APP, "node_modules/.bin/vite"),
    ["build", "--config", "vite.service-worker.config.ts"],
    {
      cwd: WEB_APP,
      env: {
        ...process.env,
        HEEM_WEB_APP_BUILD_DIR: webAppDir,
        HEEM_WEB_APP_BUILD_VERSION: version,
      },
      stdio: ["ignore", "ignore", "inherit"],
    },
  );
  return { version, webAppDir };
}

/** A server of the version of this page. */
export const serverOf = ({ version, webAppDir }: OtherPage) => ({
  env: { HEEM_TEST_VERSION: version },
  webAppDir,
});

/** There once the tab has the page of this version, also after it loads anew. */
export const markOfPage = (tab: Page, version: string) =>
  tab.locator(`meta[name="${MARK}"][content="${version}"]`);

/** The version in the mark of the page, and of another file as this tab gets it. */
export const marksOf = (tab: Page) =>
  tab.evaluate(async (mark) => {
    const meta = document.querySelector<HTMLMetaElement>(
      `meta[name="${mark}"]`,
    );
    const icon = await (await fetch("/app/favicon.svg")).text();
    const inIcon = new RegExp(`<!-- ${mark} (\\S+) -->`).exec(icon)?.[1];
    return { page: meta?.content, file: inIcon };
  }, MARK);
