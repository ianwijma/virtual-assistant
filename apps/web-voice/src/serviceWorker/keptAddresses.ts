// Which addresses the service worker answers. The build of the worker reads this
// too, for what it leaves out of the list.

export const INDEX_FILE = "index.html";

/**
 * Files of the build that always come from home: the worker itself, the page that
 * measures the figure, and the answer to which version the server has.
 */
export const NEVER_KEPT: readonly string[] = [
  "service-worker.js",
  "measure-figure.html",
  "version.json",
];

/**
 * Whether this path under the scope is an address of a page, and not of a file.
 * The same rule as `is_page` in the server's `web_app.rs`.
 */
function isPage(path: string) {
  const [folder] = path.split("/");
  const name = path.slice(path.lastIndexOf("/") + 1);
  return folder !== "assets" && !name.includes(".");
}

/**
 * The kept file that answers this address. Nothing for all that the browser gets
 * from the network by itself.
 */
export function keptPathOf(
  address: string,
  scope: string,
  isListed: (path: string) => boolean,
): string | undefined {
  const { origin, pathname } = new URL(address);
  const home = new URL(scope);
  if (origin !== home.origin || !pathname.startsWith(home.pathname)) {
    return undefined;
  }
  const path = pathname.slice(home.pathname.length);
  if (isPage(path)) return INDEX_FILE;
  return isListed(path) ? path : undefined;
}
