import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { INDEX_FILE, NEVER_KEPT } from "./src/serviceWorker/keptAddresses";
import type { PageBuild } from "./src/serviceWorker/pageCache";

const MEASURING_PAGE = "measure-figure.html";

/** The files that these need, and what those need: each names it by its hash. */
function reachedFrom(folder: string, starts: string[], assets: string[]) {
  const reached = new Set(starts);
  // A set also gives what is added while it is read.
  for (const file of reached) {
    if (!/\.(html|js|css)$/.test(file)) continue;
    const text = readFileSync(join(folder, file), "utf8");
    for (const asset of assets) {
      if (text.includes(basename(asset))) reached.add(asset);
    }
  }
  return reached;
}

/**
 * What the service worker keeps of the built page in this folder: all but what
 * never comes from the browser, and what only the measuring page needs.
 */
export function readPageBuild(folder: string, version: string): PageBuild {
  const all = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map(({ parentPath, name }) =>
      relative(folder, join(parentPath, name)).replaceAll("\\", "/"),
    )
    .filter((file) => file === MEASURING_PAGE || !NEVER_KEPT.includes(file))
    .sort();
  if (!all.includes(INDEX_FILE)) {
    throw new Error(`${folder} has no ${INDEX_FILE}: build the page first.`);
  }
  const assets = all.filter((file) => file.startsWith("assets/"));
  const starts = all.filter(
    (file) => !assets.includes(file) && file !== MEASURING_PAGE,
  );
  const ofPage = reachedFrom(folder, starts, assets);
  const ofMeasuring = all.includes(MEASURING_PAGE)
    ? reachedFrom(folder, [MEASURING_PAGE], assets)
    : new Set<string>();
  const files = all
    .filter((file) => ofPage.has(file) || !ofMeasuring.has(file))
    .map((path) => {
      const hash = createHash("sha256").update(
        readFileSync(join(folder, path)),
      );
      return { path, hash: `sha256-${hash.digest("base64")}` };
    });
  const buildId = createHash("sha256")
    .update(JSON.stringify([version, files]))
    .digest("hex")
    .slice(0, 16);
  return { version, buildId, files };
}
