// The built web app as another version of it: a copy with a mark in two of its
// files, and a service worker that is built for that copy and version.
import { execFileSync } from "node:child_process";
import { cp, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { Page } from "@playwright/test";

const WEB_APP = join(import.meta.dirname, "../../../apps/web-voice");
const MARK = "heem-test-page";

export type OtherPage = { version: string; webAppDir: string };

/** Makes it in this folder, which must not be there yet. */
export async function makeOtherPage(
  webAppDir: string,
  version: string,
): Promise<OtherPage> {
  await cp(join(WEB_APP, "dist"), webAppDir, { recursive: true });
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
  // For a server that does not answer this itself.
  await writeFile(
    join(webAppDir, "version.json"),
    JSON.stringify({ server_version: version }),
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
